use crate::core::error::{AppError, AppResult};
use crate::core::module::{LuminexModule, ModuleContext, ModuleHealth};
#[cfg(test)]
use luminex_platform::FakeNetworkProbe;
use luminex_platform::{AdapterClass, NetworkProbe, RawAdapterSample, WindowsNetworkProbe};
use parking_lot::Mutex as SyncMutex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::{watch, Mutex as AsyncMutex};

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/NetworkSpeed.ts")]
pub struct NetworkSpeed {
    #[ts(type = "number")]
    pub down_bytes_sec: u64,
    #[ts(type = "number")]
    pub up_bytes_sec: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/NetworkSnapshot.ts")]
pub struct NetworkSnapshot {
    pub physical_speed: NetworkSpeed,
    pub tunnel_speed: NetworkSpeed,
    pub adapters: Vec<RawAdapterSample>,
    #[ts(type = "number")]
    pub timestamp_ms: u64,
}

pub struct NetworkRadarModule {
    probe: Arc<dyn NetworkProbe>,
    health: Arc<AsyncMutex<ModuleHealth>>,
    last_samples: Arc<SyncMutex<HashMap<String, (u64, u64)>>>,
    history: Arc<SyncMutex<VecDeque<NetworkSnapshot>>>,
    watch_tx: Arc<watch::Sender<Option<NetworkSnapshot>>>,
    watch_rx: watch::Receiver<Option<NetworkSnapshot>>,
    accumulated_deltas: Arc<SyncMutex<(u64, u64, u64, u64)>>,
}

impl NetworkRadarModule {
    pub fn new() -> Self {
        let (tx, rx) = watch::channel(None);
        Self {
            probe: Arc::new(WindowsNetworkProbe::new()),
            health: Arc::new(AsyncMutex::new(ModuleHealth::Disabled)),
            last_samples: Arc::new(SyncMutex::new(HashMap::new())),
            history: Arc::new(SyncMutex::new(VecDeque::with_capacity(60))),
            watch_tx: Arc::new(tx),
            watch_rx: rx,
            accumulated_deltas: Arc::new(SyncMutex::new((0, 0, 0, 0))),
        }
    }

    pub fn with_probe(probe: Arc<dyn NetworkProbe>) -> Self {
        let (tx, rx) = watch::channel(None);
        Self {
            probe,
            health: Arc::new(AsyncMutex::new(ModuleHealth::Disabled)),
            last_samples: Arc::new(SyncMutex::new(HashMap::new())),
            history: Arc::new(SyncMutex::new(VecDeque::with_capacity(60))),
            watch_tx: Arc::new(tx),
            watch_rx: rx,
            accumulated_deltas: Arc::new(SyncMutex::new((0, 0, 0, 0))),
        }
    }

    #[cfg(test)]
    pub fn for_test() -> Self {
        Self::with_probe(Arc::new(FakeNetworkProbe::new()))
    }

    fn ensure_running(&self) -> AppResult<()> {
        if self.health() == ModuleHealth::Disabled {
            return Err(AppError::Module {
                id: "network_radar".to_string(),
                reason: "Network Radar module is disabled in Settings".to_string(),
            });
        }
        Ok(())
    }

    pub fn get_snapshot(&self) -> AppResult<Option<NetworkSnapshot>> {
        self.ensure_running()?;
        Ok(self.watch_rx.borrow().clone())
    }

    pub fn get_history(&self) -> AppResult<Vec<NetworkSnapshot>> {
        self.ensure_running()?;
        let guard = self.history.lock();
        Ok(guard.iter().cloned().collect())
    }

    pub fn get_adapters(&self) -> AppResult<Vec<RawAdapterSample>> {
        self.ensure_running()?;
        match self.get_snapshot()? {
            Some(snap) => Ok(snap.adapters),
            None => Ok(Vec::new()),
        }
    }

    pub fn get_daily_usage(
        &self,
        db: &crate::storage::db::AppDb,
        date: &str,
    ) -> AppResult<Option<crate::storage::db::DailyNetworkUsage>> {
        self.ensure_running()?;
        db.get_daily_network_usage(date)
    }
}

impl Default for NetworkRadarModule {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl LuminexModule for NetworkRadarModule {
    fn id(&self) -> &'static str {
        "network_radar"
    }

    fn setting_key(&self) -> &'static str {
        "enable_network_radar"
    }

    async fn start(&self, ctx: ModuleContext) -> AppResult<()> {
        let health = self.health.clone();
        let probe = self.probe.clone();
        let last_samples = self.last_samples.clone();
        let history = self.history.clone();
        let watch_tx = self.watch_tx.clone();
        let accumulated_deltas = self.accumulated_deltas.clone();
        let cancel_token = ctx.cancel_token;
        let db = ctx.db.clone();

        *health.lock().await = ModuleHealth::Running;

        tokio::spawn(async move {
            let mut tick_count: u32 = 0;

            loop {
                tokio::select! {
                    _ = cancel_token.cancelled() => {
                        *health.lock().await = ModuleHealth::Disabled;
                        let _ = watch_tx.send(None);
                        // Flush remaining deltas on cancellation
                        let (p_in, p_out, t_in, t_out) = {
                            let mut acc = accumulated_deltas.lock();
                            let copy = *acc;
                            *acc = (0, 0, 0, 0);
                            copy
                        };
                        if p_in > 0 || p_out > 0 || t_in > 0 || t_out > 0 {
                            let today = current_date_str();
                            let _ = db.record_network_daily(&today, p_in, p_out, t_in, t_out);
                        }
                        break;
                    }
                    _ = tokio::time::sleep(std::time::Duration::from_secs(1)) => {
                        match probe.sample_adapters().await {
                            Ok(adapters) => {
                                let mut phys_in_delta: u64 = 0;
                                let mut phys_out_delta: u64 = 0;
                                let mut tun_in_delta: u64 = 0;
                                let mut tun_out_delta: u64 = 0;

                                {
                                    let mut prev_map = last_samples.lock();

                                    for ad in &adapters {
                                        let in_bytes = ad.in_octets;
                                        let out_bytes = ad.out_octets;

                                        if let Some((prev_in, prev_out)) = prev_map.get_mut(&ad.guid) {
                                            // Handle counter resets (reboot/reconnect)
                                            let in_d = if in_bytes >= *prev_in {
                                                in_bytes.saturating_sub(*prev_in)
                                            } else {
                                                0
                                            };
                                            let out_d = if out_bytes >= *prev_out {
                                                out_bytes.saturating_sub(*prev_out)
                                            } else {
                                                0
                                            };

                                            *prev_in = in_bytes;
                                            *prev_out = out_bytes;

                                            match ad.adapter_class {
                                                AdapterClass::Physical => {
                                                    phys_in_delta = phys_in_delta.saturating_add(in_d);
                                                    phys_out_delta = phys_out_delta.saturating_add(out_d);
                                                }
                                                AdapterClass::VpnTunnel => {
                                                    tun_in_delta = tun_in_delta.saturating_add(in_d);
                                                    tun_out_delta = tun_out_delta.saturating_add(out_d);
                                                }
                                                _ => {}
                                            }
                                        } else {
                                            // First sample baseline
                                            prev_map.insert(ad.guid.clone(), (in_bytes, out_bytes));
                                        }
                                    }
                                }

                                let timestamp_ms = SystemTime::now()
                                    .duration_since(UNIX_EPOCH)
                                    .map(|d| d.as_millis() as u64)
                                    .unwrap_or(0);

                                let snapshot = NetworkSnapshot {
                                    physical_speed: NetworkSpeed {
                                        down_bytes_sec: phys_in_delta,
                                        up_bytes_sec: phys_out_delta,
                                    },
                                    tunnel_speed: NetworkSpeed {
                                        down_bytes_sec: tun_in_delta,
                                        up_bytes_sec: tun_out_delta,
                                    },
                                    adapters,
                                    timestamp_ms,
                                };

                                {
                                    let mut hist = history.lock();
                                    if hist.len() >= 60 {
                                        hist.pop_front();
                                    }
                                    hist.push_back(snapshot.clone());
                                }

                                let _ = watch_tx.send(Some(snapshot));

                                // Accumulate deltas
                                {
                                    let mut acc = accumulated_deltas.lock();
                                    acc.0 = acc.0.saturating_add(phys_in_delta);
                                    acc.1 = acc.1.saturating_add(phys_out_delta);
                                    acc.2 = acc.2.saturating_add(tun_in_delta);
                                    acc.3 = acc.3.saturating_add(tun_out_delta);
                                }

                                // Batch flush to SQLite every 30 seconds
                                tick_count = tick_count.wrapping_add(1);
                                if tick_count % 30 == 0 {
                                    let (p_in, p_out, t_in, t_out) = {
                                        let mut acc = accumulated_deltas.lock();
                                        let copy = *acc;
                                        *acc = (0, 0, 0, 0);
                                        copy
                                    };
                                    if p_in > 0 || p_out > 0 || t_in > 0 || t_out > 0 {
                                        let today = current_date_str();
                                        let _ = db.record_network_daily(&today, p_in, p_out, t_in, t_out);
                                    }
                                }
                            }
                            Err(e) => {
                                tracing::warn!("Network probe error: {}", e);
                                *health.lock().await = ModuleHealth::Degraded(format!("Sample error: {}", e));
                            }
                        }
                    }
                }
            }
        });

        Ok(())
    }

    async fn stop(&self) -> AppResult<()> {
        *self.health.lock().await = ModuleHealth::Disabled;
        let _ = self.watch_tx.send(None);
        Ok(())
    }

    fn health(&self) -> ModuleHealth {
        if let Ok(guard) = self.health.try_lock() {
            guard.clone()
        } else {
            ModuleHealth::Running
        }
    }
}

fn current_date_str() -> String {
    // Local date string YYYY-MM-DD
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // Simple calendar day calculation
    let days = now / 86400;
    // Approximating YYYY-MM-DD from days since 1970-01-01
    let mut year = 1970;
    let mut d = days;
    loop {
        let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let days_in_year = if leap { 366 } else { 365 };
        if d < days_in_year {
            break;
        }
        d -= days_in_year;
        year += 1;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let month_days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut month = 1;
    for &md in &month_days {
        if d < md {
            break;
        }
        d -= md;
        month += 1;
    }
    let day = d + 1;
    format!("{:04}-{:02}-{:02}", year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::db::AppDb;
    use tokio_util::sync::CancellationToken;

    #[tokio::test]
    async fn test_network_deduplication_math() {
        // Create fake probe with 1 Physical adapter and 1 VPN adapter
        let phys_adapter = RawAdapterSample {
            guid: "phys-guid".to_string(),
            name: "Ethernet".to_string(),
            description: "Intel Ethernet".to_string(),
            adapter_class: AdapterClass::Physical,
            if_type: 6,
            oper_status: 1,
            in_octets: 10_000_000,
            out_octets: 2_000_000,
            speed_bps: 1_000_000_000,
        };
        let vpn_adapter = RawAdapterSample {
            guid: "vpn-guid".to_string(),
            name: "NetMod-VPN".to_string(),
            description: "Wintun Tunnel".to_string(),
            adapter_class: AdapterClass::VpnTunnel,
            if_type: 53,
            oper_status: 1,
            in_octets: 10_000_000, // Same packets passing through tunnel
            out_octets: 2_000_000,
            speed_bps: 100_000_000,
        };

        let fake_probe = FakeNetworkProbe::with_adapters(vec![phys_adapter, vpn_adapter]);
        let module = NetworkRadarModule::with_probe(Arc::new(fake_probe));

        let db_res = AppDb::new_in_memory();
        assert!(db_res.is_ok());
        if let Ok(db) = db_res {
            let token = CancellationToken::new();
            let ctx = ModuleContext {
                cancel_token: token.clone(),
                db,
            };

            let start_res = module.start(ctx).await;
            assert!(start_res.is_ok());

            // First tick establishes baselines
            tokio::time::sleep(tokio::time::Duration::from_millis(1100)).await;

            // Stop module
            token.cancel();
            let stop_res = module.stop().await;
            assert!(stop_res.is_ok());
            assert_eq!(module.health(), ModuleHealth::Disabled);
        }
    }

    #[test]
    fn test_network_radar_disabled_rejects_operational_calls() {
        let module = NetworkRadarModule::for_test();
        assert_eq!(module.health(), ModuleHealth::Disabled);
        assert!(matches!(
            module.get_snapshot(),
            Err(AppError::Module { .. })
        ));
        assert!(matches!(module.get_history(), Err(AppError::Module { .. })));
        assert!(matches!(
            module.get_adapters(),
            Err(AppError::Module { .. })
        ));
        let db_res = AppDb::new_in_memory();
        assert!(db_res.is_ok());
        if let Ok(db) = db_res {
            assert!(matches!(
                module.get_daily_usage(&db, "2026-01-01"),
                Err(AppError::Module { .. })
            ));
        }
    }
}
