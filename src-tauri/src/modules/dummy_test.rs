use crate::core::error::AppResult;
use crate::core::module::{LuminexModule, ModuleContext, ModuleHealth};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::Mutex;

pub struct DummyTestModule {
    health: Arc<Mutex<ModuleHealth>>,
    trigger_panic: Arc<AtomicBool>,
}

impl DummyTestModule {
    pub fn new() -> Self {
        Self {
            health: Arc::new(Mutex::new(ModuleHealth::Disabled)),
            trigger_panic: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn trigger_fault(&self) {
        self.trigger_panic.store(true, Ordering::SeqCst);
    }
}

impl Default for DummyTestModule {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl LuminexModule for DummyTestModule {
    fn id(&self) -> &'static str {
        "dummy_test"
    }

    fn setting_key(&self) -> &'static str {
        "enable_dummy_test"
    }

    async fn start(&self, ctx: ModuleContext) -> AppResult<()> {
        let health = self.health.clone();
        let trigger = self.trigger_panic.clone();
        *health.lock().await = ModuleHealth::Running;

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = ctx.cancel_token.cancelled() => {
                        *health.lock().await = ModuleHealth::Disabled;
                        break;
                    }
                    _ = tokio::time::sleep(tokio::time::Duration::from_millis(100)) => {
                        if trigger.swap(false, Ordering::SeqCst) {
                            *health.lock().await = ModuleHealth::Degraded("Fault injected in dummy module".to_string());
                            tracing::warn!("Injected simulated fault in dummy module");
                        }
                    }
                }
            }
        });

        Ok(())
    }

    async fn stop(&self) -> AppResult<()> {
        *self.health.lock().await = ModuleHealth::Disabled;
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
    async fn test_dummy_module_lifecycle() {
        let module = DummyTestModule::new();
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

            tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
            assert_eq!(module.health(), ModuleHealth::Running);

            module.trigger_fault();
            tokio::time::sleep(tokio::time::Duration::from_millis(150)).await;
            assert!(matches!(module.health(), ModuleHealth::Degraded(_)));

            token.cancel();
            let stop_res = module.stop().await;
            assert!(stop_res.is_ok());
            assert_eq!(module.health(), ModuleHealth::Disabled);
        }
    }
}
