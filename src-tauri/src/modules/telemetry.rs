use crate::core::error::{AppError, AppResult};
use crate::core::module::{LuminexModule, ModuleContext, ModuleHealth};
#[cfg(test)]
use luminex_platform::FakeTelemetryProbe;
use luminex_platform::{TelemetryProbe, TelemetrySnapshot, WindowsTelemetryProbe};
use parking_lot::Mutex as SyncMutex;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::{watch, Mutex as AsyncMutex};

pub struct TelemetryModule {
    probe: Arc<dyn TelemetryProbe>,
    health: Arc<AsyncMutex<ModuleHealth>>,
    history: Arc<SyncMutex<VecDeque<TelemetrySnapshot>>>,
    watch_tx: Arc<watch::Sender<Option<TelemetrySnapshot>>>,
    watch_rx: watch::Receiver<Option<TelemetrySnapshot>>,
    is_visible: Arc<AtomicBool>,
}

impl TelemetryModule {
    pub fn new() -> Self {
        let (tx, rx) = watch::channel(None);
        Self {
            probe: Arc::new(WindowsTelemetryProbe::new()),
            health: Arc::new(AsyncMutex::new(ModuleHealth::Disabled)),
            history: Arc::new(SyncMutex::new(VecDeque::with_capacity(60))),
            watch_tx: Arc::new(tx),
            watch_rx: rx,
            is_visible: Arc::new(AtomicBool::new(true)),
        }
    }

    pub fn with_probe(probe: Arc<dyn TelemetryProbe>) -> Self {
        let (tx, rx) = watch::channel(None);
        Self {
            probe,
            health: Arc::new(AsyncMutex::new(ModuleHealth::Disabled)),
            history: Arc::new(SyncMutex::new(VecDeque::with_capacity(60))),
            watch_tx: Arc::new(tx),
            watch_rx: rx,
            is_visible: Arc::new(AtomicBool::new(true)),
        }
    }

    #[cfg(test)]
    pub fn for_test() -> Self {
        Self::with_probe(Arc::new(FakeTelemetryProbe::new()))
    }

    fn ensure_running(&self) -> AppResult<()> {
        if self.health() == ModuleHealth::Disabled {
            return Err(AppError::Module {
                id: "telemetry".to_string(),
                reason: "Telemetry module is disabled in Settings".to_string(),
            });
        }
        Ok(())
    }

    pub fn get_snapshot(&self) -> AppResult<Option<TelemetrySnapshot>> {
        self.ensure_running()?;
        Ok(self.watch_rx.borrow().clone())
    }

    pub fn get_history(&self) -> AppResult<Vec<TelemetrySnapshot>> {
        self.ensure_running()?;
        let guard = self.history.lock();
        Ok(guard.iter().cloned().collect())
    }

    pub fn set_visibility(&self, visible: bool) -> AppResult<()> {
        self.ensure_running()?;
        self.is_visible.store(visible, Ordering::Relaxed);
        Ok(())
    }
}

impl Default for TelemetryModule {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl LuminexModule for TelemetryModule {
    fn id(&self) -> &'static str {
        "telemetry"
    }

    fn setting_key(&self) -> &'static str {
        "enable_telemetry"
    }

    async fn start(&self, ctx: ModuleContext) -> AppResult<()> {
        let health = self.health.clone();
        let probe = self.probe.clone();
        let history = self.history.clone();
        let watch_tx = self.watch_tx.clone();
        let is_visible = self.is_visible.clone();
        let cancel_token = ctx.cancel_token;

        *health.lock().await = ModuleHealth::Running;

        tokio::spawn(async move {
            loop {
                let sleep_dur = if is_visible.load(Ordering::Relaxed) {
                    std::time::Duration::from_secs(1)
                } else {
                    std::time::Duration::from_secs(5)
                };

                tokio::select! {
                    _ = cancel_token.cancelled() => {
                        *health.lock().await = ModuleHealth::Disabled;
                        let _ = watch_tx.send(None);
                        break;
                    }
                    _ = tokio::time::sleep(sleep_dur) => {
                        match probe.sample_full().await {
                            Ok(snap) => {
                                {
                                    let mut h = health.lock().await;
                                    if matches!(*h, ModuleHealth::Degraded(_)) {
                                        *h = ModuleHealth::Running;
                                    }
                                }
                                {
                                    let mut hist = history.lock();
                                    if hist.len() >= 60 {
                                        hist.pop_front();
                                    }
                                    hist.push_back(snap.clone());
                                }
                                let _ = watch_tx.send(Some(snap));
                            }
                            Err(e) => {
                                tracing::warn!("Telemetry error: {}", e);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::db::AppDb;
    use tokio_util::sync::CancellationToken;

    #[tokio::test]
    async fn test_telemetry_module_lifecycle() {
        let module = TelemetryModule::for_test();
        assert_eq!(module.health(), ModuleHealth::Disabled);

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

            // Give it enough time to sample once (or simulate wait)
            tokio::time::sleep(tokio::time::Duration::from_millis(1100)).await;
            assert_eq!(module.health(), ModuleHealth::Running);

            let snap = module.get_snapshot();
            assert!(matches!(snap, Ok(Some(_))));
            let hist = module.get_history();
            assert!(hist.map(|h| !h.is_empty()).unwrap_or(false));

            // Test stop
            token.cancel();
            let stop_res = module.stop().await;
            assert!(stop_res.is_ok());
            assert_eq!(module.health(), ModuleHealth::Disabled);
        }
    }

    #[test]
    fn test_telemetry_disabled_rejects_operational_calls() {
        let module = TelemetryModule::for_test();
        assert_eq!(module.health(), ModuleHealth::Disabled);
        assert!(matches!(
            module.get_snapshot(),
            Err(AppError::Module { .. })
        ));
        assert!(matches!(module.get_history(), Err(AppError::Module { .. })));
        assert!(matches!(
            module.set_visibility(false),
            Err(AppError::Module { .. })
        ));
    }
}
