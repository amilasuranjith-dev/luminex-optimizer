use crate::core::error::AppResult;
use crate::core::module::{LuminexModule, ModuleContext, ModuleHealth};
use crate::core::settings::AppSettings;
use crate::storage::db::AppDb;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

pub struct ModuleEntry {
    pub module: Box<dyn LuminexModule>,
    pub cancel_token: Option<CancellationToken>,
}

#[derive(Clone)]
pub struct ModuleSupervisor {
    modules: Arc<Mutex<HashMap<String, ModuleEntry>>>,
    db: AppDb,
}

impl ModuleSupervisor {
    pub fn new(db: AppDb) -> Self {
        Self {
            modules: Arc::new(Mutex::new(HashMap::new())),
            db,
        }
    }

    pub async fn register(&self, module: Box<dyn LuminexModule>) {
        let mut mods = self.modules.lock().await;
        let id = module.id().to_string();
        mods.insert(
            id,
            ModuleEntry {
                module,
                cancel_token: None,
            },
        );
    }

    pub async fn sync_with_settings(&self, settings: &AppSettings) -> AppResult<()> {
        let mut mods = self.modules.lock().await;

        for entry in mods.values_mut() {
            let is_enabled = match entry.module.setting_key() {
                "enable_telemetry" => settings.enable_telemetry,
                "enable_network_radar" => settings.enable_network_radar,
                "enable_port_hunter" => settings.enable_port_hunter,
                "enable_cleaner" => settings.enable_cleaner,
                "enable_dev_toolkit" => settings.enable_dev_toolkit,
                "enable_analytics" => settings.enable_analytics,
                "enable_partitioner" => settings.enable_partitioner,
                "enable_ai_hub" => settings.enable_ai_hub,
                "enable_ai_studio" => settings.enable_ai_studio,
                "enable_daily_hub" => settings.enable_daily_hub,
                "enable_dummy_test" => settings.enable_dummy_test,
                _ => true,
            };

            let current_health = entry.module.health();

            if is_enabled
                && matches!(
                    current_health,
                    ModuleHealth::Disabled | ModuleHealth::Starting | ModuleHealth::Failed(_)
                )
            {
                if let Some(old_token) = entry.cancel_token.take() {
                    old_token.cancel();
                    let _ = entry.module.stop().await;
                }
                let cancel_token = CancellationToken::new();
                let ctx = ModuleContext {
                    cancel_token: cancel_token.clone(),
                    db: self.db.clone(),
                };
                if let Err(e) = entry.module.start(ctx).await {
                    tracing::error!("Failed to start module {}: {}", entry.module.id(), e);
                } else {
                    entry.cancel_token = Some(cancel_token);
                }
            } else if !is_enabled && current_health != ModuleHealth::Disabled {
                if let Some(token) = entry.cancel_token.take() {
                    token.cancel();
                }
                if let Err(e) = entry.module.stop().await {
                    tracing::error!("Failed to stop module {}: {}", entry.module.id(), e);
                }
            }
        }

        Ok(())
    }

    pub async fn get_all_health(&self) -> Vec<(String, ModuleHealth)> {
        let mods = self.modules.lock().await;
        mods.iter()
            .map(|(id, entry)| (id.clone(), entry.module.health()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parking_lot::RwLock;

    struct RestartableTestModule {
        health: Arc<RwLock<ModuleHealth>>,
    }

    #[async_trait::async_trait]
    impl LuminexModule for RestartableTestModule {
        fn id(&self) -> &'static str {
            "telemetry"
        }
        fn setting_key(&self) -> &'static str {
            "enable_telemetry"
        }
        async fn start(&self, _ctx: ModuleContext) -> AppResult<()> {
            *self.health.write() = ModuleHealth::Running;
            Ok(())
        }
        async fn stop(&self) -> AppResult<()> {
            *self.health.write() = ModuleHealth::Disabled;
            Ok(())
        }
        fn health(&self) -> ModuleHealth {
            self.health.read().clone()
        }
    }

    #[tokio::test]
    async fn supervisor_restarts_failed_module_when_enabled() -> AppResult<()> {
        let db = AppDb::new_in_memory()?;
        let supervisor = ModuleSupervisor::new(db);
        let health = Arc::new(RwLock::new(ModuleHealth::Failed("crash".into())));
        supervisor
            .register(Box::new(RestartableTestModule {
                health: health.clone(),
            }))
            .await;

        let mut settings = AppSettings {
            enable_telemetry: true,
            ..Default::default()
        };
        supervisor.sync_with_settings(&settings).await?;
        assert_eq!(*health.read(), ModuleHealth::Running);

        settings.enable_telemetry = false;
        supervisor.sync_with_settings(&settings).await?;
        assert_eq!(*health.read(), ModuleHealth::Disabled);
        Ok(())
    }
}
