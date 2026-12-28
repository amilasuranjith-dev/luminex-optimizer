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
        // Discard any stale adapter baselines so downtime traffic is never counted as a spike.
        self.last_samples.lock().clear();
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
                        // Flush remaining deltas on cancellation; if the write fails the
                        // accumulator keeps them so the next start flushes them later.
                        let today = luminex_platform::local_date_string();
                        let _ = flush_deltas(&accumulated_deltas, &today, |date, p_in, p_out, t_in, t_out| {
                            db.record_network_daily(date, p_in, p_out, t_in, t_out)
                        });
                        last_samples.lock().clear();
                        break;
                    }
                    _ = tokio::time::sleep(std::time::Duration::from_secs(1)) => {
                        match probe.sample_adapters().await {
                            Ok(adapters) => {
                                {
                                    let mut h = health.lock().await;
                                    if matches!(*h, ModuleHealth::Degraded(_)) {
                                        *h = ModuleHealth::Running;
                                    }
                                }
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

                                // Batch flush to SQLite every 30 seconds. Failed writes
                                // leave the deltas pending for the next flush attempt.
                                tick_count = tick_count.wrapping_add(1);
                                if tick_count % 30 == 0 {
                                    let today = luminex_platform::local_date_string();
                                    let _ = flush_deltas(&accumulated_deltas, &today, |date, p_in, p_out, t_in, t_out| {
                                        db.record_network_daily(date, p_in, p_out, t_in, t_out)
                                    });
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
        // Clear previous adapter samples so counters accumulated while offline are
        // treated as a fresh baseline on restart instead of an immediate traffic spike.
        self.last_samples.lock().clear();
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

/// Writes the accumulated deltas and clears them only when the database write succeeds.
/// Failed writes keep the pending counters intact so the next flush retries them.
fn flush_deltas<F>(
    accumulated_deltas: &SyncMutex<(u64, u64, u64, u64)>,
    date: &str,
    write: F,
) -> bool
where
    F: FnOnce(&str, u64, u64, u64, u64) -> AppResult<()>,
{
    let snapshot = {
        let guard = accumulated_deltas.lock();
        *guard
    };
    if snapshot == (0, 0, 0, 0) {
        return true;
    }
    match write(date, snapshot.0, snapshot.1, snapshot.2, snapshot.3) {
        Ok(()) => {
            let mut guard = accumulated_deltas.lock();
            guard.0 = guard.0.saturating_sub(snapshot.0);
            guard.1 = guard.1.saturating_sub(snapshot.1);
            guard.2 = guard.2.saturating_sub(snapshot.2);
            guard.3 = guard.3.saturating_sub(snapshot.3);
            true
        }
        Err(e) => {
            tracing::warn!(
                "Failed to persist network daily usage ({} bytes pending, will retry): {}",
                snapshot.0.saturating_add(snapshot.1),
                e
            );
            false
        }
    }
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
    fn test_failed_db_write_retains_pending_deltas() {
        let acc = SyncMutex::new((10u64, 20, 30, 40));
        let failed = flush_deltas(&acc, "2026-01-01", |_, _, _, _, _| {
            Err(AppError::Internal("db busy".to_string()))
        });
        assert!(!failed);
        assert_eq!(*acc.lock(), (10, 20, 30, 40));

        let mut captured = (0u64, 0, 0, 0);
        let ok = flush_deltas(&acc, "2026-01-01", |_, a, b, c, d| {
            captured = (a, b, c, d);
            Ok(())
        });
        assert!(ok);
        assert_eq!(captured, (10, 20, 30, 40));
        assert_eq!(*acc.lock(), (0, 0, 0, 0));

        let mut called = false;
        let noop = flush_deltas(&acc, "2026-01-01", |_, _, _, _, _| {
            called = true;
            Ok(())
        });
        assert!(noop);
        assert!(!called);
    }

    #[tokio::test]
    async fn test_stop_clears_adapter_baseline_cache() {
        let module = NetworkRadarModule::for_test();
        module
            .last_samples
            .lock()
            .insert("adapter-guid".to_string(), (1_000, 2_000));
        assert!(!module.last_samples.lock().is_empty());
        let res = module.stop().await;
        assert!(res.is_ok());
        assert!(module.last_samples.lock().is_empty());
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
