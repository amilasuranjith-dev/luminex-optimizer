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
                && (current_health == ModuleHealth::Disabled
                    || current_health == ModuleHealth::Starting)
            {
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
