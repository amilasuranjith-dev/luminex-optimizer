use crate::core::error::{AppError, AppResult};
use crate::core::module::{LuminexModule, ModuleContext, ModuleHealth};
use crate::modules::telemetry::TelemetryModule;
use crate::storage::db::AppDb;
use luminex_platform::{
    AnalyticsSummary, CleanerTrendPoint, NetworkTrendPoint, PruneResult, SystemTrendPoint,
};
use std::sync::Arc;
use tokio::sync::Mutex as AsyncMutex;

const AUTO_PRUNE_INTERVAL_TICKS: u32 = 1440; // 24 hours at 60s sampling cadence
const AUTO_PRUNE_NETWORK_DAYS: u32 = 90;
const AUTO_PRUNE_CLEANER_DAYS: u32 = 180;
const AUTO_PRUNE_TELEMETRY_DAYS: u32 = 30;

pub struct AnalyticsModule {
    db: Arc<AppDb>,
    telemetry: Arc<TelemetryModule>,
    health: Arc<AsyncMutex<ModuleHealth>>,
}

impl AnalyticsModule {
    pub fn new(db: Arc<AppDb>, telemetry: Arc<TelemetryModule>) -> Self {
        Self {
            db,
            telemetry,
            health: Arc::new(AsyncMutex::new(ModuleHealth::Disabled)),
        }
    }

    fn ensure_running(&self) -> AppResult<()> {
        if self.health() == ModuleHealth::Disabled {
            return Err(AppError::Module {
                id: "analytics".to_string(),
                reason: "Analytics module is disabled in Settings".to_string(),
            });
        }
        Ok(())
    }

    pub async fn get_summary(&self) -> AppResult<AnalyticsSummary> {
        self.ensure_running()?;
        self.db.get_analytics_summary()
    }

    pub async fn get_network_trends(&self, days: u32) -> AppResult<Vec<NetworkTrendPoint>> {
        self.ensure_running()?;
        self.db.get_network_trends(days)
    }

    pub async fn get_cleaner_trends(&self, days: u32) -> AppResult<Vec<CleanerTrendPoint>> {
        self.ensure_running()?;
        self.db.get_cleaner_trends(days)
    }

    pub async fn get_system_trends(&self, limit: u32) -> AppResult<Vec<SystemTrendPoint>> {
        self.ensure_running()?;
        self.db.get_system_trends(limit)
    }

    pub async fn prune(
        &self,
        net_days: u32,
        clean_days: u32,
        telem_days: u32,
    ) -> AppResult<PruneResult> {
        self.ensure_running()?;
        if net_days < 1 || clean_days < 1 || telem_days < 1 {
            return Err(AppError::Validation(
                "Retention period must be at least 1 day for all categories".to_string(),
            ));
        }
        self.db.prune_analytics(net_days, clean_days, telem_days)
    }

    pub async fn export(&self, format: &str) -> AppResult<String> {
        self.ensure_running()?;
        if format != "csv" && format != "json" {
            return Err(AppError::Validation(format!(
                "Invalid export format '{}'. Only 'json' and 'csv' are supported.",
                format
            )));
        }
        self.db.export_analytics_data(format)
    }
}

#[async_trait::async_trait]
impl LuminexModule for AnalyticsModule {
    fn id(&self) -> &'static str {
        "analytics"
    }

    fn setting_key(&self) -> &'static str {
        "enable_analytics"
    }

    async fn start(&self, ctx: ModuleContext) -> AppResult<()> {
        let health = self.health.clone();
        let db = self.db.clone();
        let telemetry = self.telemetry.clone();
        let cancel_token = ctx.cancel_token;

        *health.lock().await = ModuleHealth::Running;

        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(60));
            // First tick finishes immediately, wait for next tick
            interval.tick().await;
            let mut ticks_since_prune: u32 = 0;

            loop {
                tokio::select! {
                    _ = cancel_token.cancelled() => {
                        *health.lock().await = ModuleHealth::Disabled;
                        tracing::info!("Analytics module sampling loop cancelled");
                        break;
                    }
                    _ = interval.tick() => {
                        if let Ok(Some(snap)) = telemetry.get_snapshot() {
                            let cpu_pct = snap.cpu_memory.cpu_usage_pct;
                            let ram_pct = snap.cpu_memory.ram_usage_pct;
                            let gpu_pct = snap.gpu.engine_usage_pct;

                            if let Err(e) = db.record_telemetry_sample(cpu_pct, ram_pct, gpu_pct) {
                                tracing::warn!("Failed to record periodic telemetry sample: {}", e);
                            }
                        }

                        // Automatic daily retention pruning so rollups and audit logs remain bounded (A-29).
                        ticks_since_prune = ticks_since_prune.saturating_add(1);
                        if ticks_since_prune >= AUTO_PRUNE_INTERVAL_TICKS {
                            ticks_since_prune = 0;
                            match db.prune_analytics(
                                AUTO_PRUNE_NETWORK_DAYS,
                                AUTO_PRUNE_CLEANER_DAYS,
                                AUTO_PRUNE_TELEMETRY_DAYS,
                            ) {
                                Ok(res) => {
                                    tracing::info!(
                                        "Automatic analytics retention prune removed {} net, {} cleaner, {} telemetry rows",
                                        res.network_rows_deleted,
                                        res.cleaner_rows_deleted,
                                        res.telemetry_rows_deleted
                                    );
                                }
                                Err(e) => {
                                    tracing::warn!("Automatic analytics retention prune failed: {}", e);
                                }
                            }
                        }
                    }
                }
            }
        });

        tracing::info!("Analytics module started");
        Ok(())
    }

    async fn stop(&self) -> AppResult<()> {
        let mut h = self.health.lock().await;
        *h = ModuleHealth::Disabled;
        tracing::info!("Analytics module stopped");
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
    use std::time::UNIX_EPOCH;
    use tokio_util::sync::CancellationToken;

    #[tokio::test]
    async fn test_analytics_module_lifecycle() -> AppResult<()> {
        let db_path = std::env::temp_dir().join(format!(
            "test_analytics_module_{}.db",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let db = Arc::new(AppDb::new(&db_path)?);
        let telemetry = Arc::new(TelemetryModule::for_test());
        let module = AnalyticsModule::new(db.clone(), telemetry);

        let token = CancellationToken::new();
        let ctx = ModuleContext {
            cancel_token: token.clone(),
            db: (*db).clone(),
        };

        module.start(ctx).await?;
        assert_eq!(*module.health.lock().await, ModuleHealth::Running);
        assert_eq!(module.health(), ModuleHealth::Running);

        // Test export format validation
        assert!(module.export("yaml").await.is_err());
        let export_json = module.export("json").await?;
        assert!(!export_json.is_empty());

        // Minimum retention enforcement (A-29): 0 days must be rejected
        assert!(matches!(
            module.prune(0, 7, 7).await,
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            module.prune(7, 0, 7).await,
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            module.prune(7, 7, 0).await,
            Err(AppError::Validation(_))
        ));
        assert!(module.prune(1, 1, 1).await.is_ok());

        // Stop module
        token.cancel();
        module.stop().await?;
        assert_eq!(*module.health.lock().await, ModuleHealth::Disabled);
        assert_eq!(module.health(), ModuleHealth::Disabled);

        let _ = std::fs::remove_file(&db_path);
        Ok(())
    }

    #[tokio::test]
    async fn test_analytics_disabled_rejects_operational_calls() -> AppResult<()> {
        let db = Arc::new(AppDb::new_in_memory()?);
        let telemetry = Arc::new(TelemetryModule::for_test());
        let module = AnalyticsModule::new(db, telemetry);
        assert_eq!(module.health(), ModuleHealth::Disabled);

        assert!(matches!(
            module.get_summary().await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module.get_network_trends(7).await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module.get_cleaner_trends(7).await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module.get_system_trends(10).await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module.prune(7, 7, 7).await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module.export("json").await,
            Err(AppError::Module { .. })
        ));
        Ok(())
    }
}
