use crate::core::error::{AppError, AppResult};
use crate::core::module::{LuminexModule, ModuleContext, ModuleHealth};
use luminex_platform::{
    DiskLayout, FeasibilityDryRunResult, PartitionPreflightReport, PartitionProvider,
    WindowsPartitionProvider,
};
use std::sync::Arc;
use tokio::sync::Mutex as AsyncMutex;

pub struct PartitionModule {
    provider: Arc<dyn PartitionProvider>,
    health: Arc<AsyncMutex<ModuleHealth>>,
}

impl PartitionModule {
    pub fn new() -> Self {
        Self {
            provider: Arc::new(WindowsPartitionProvider::new()),
            health: Arc::new(AsyncMutex::new(ModuleHealth::Disabled)),
        }
    }

    pub fn with_provider(provider: Arc<dyn PartitionProvider>) -> Self {
        Self {
            provider,
            health: Arc::new(AsyncMutex::new(ModuleHealth::Disabled)),
        }
    }

    fn ensure_running(&self) -> AppResult<()> {
        if self.health() == ModuleHealth::Disabled {
            return Err(AppError::Module {
                id: "partitioner".to_string(),
                reason: "Partitioner module is disabled in Settings".to_string(),
            });
        }
        Ok(())
    }

    pub async fn get_disk_layouts(&self) -> AppResult<Vec<DiskLayout>> {
        self.ensure_running()?;
        self.provider.get_disk_layouts().map_err(AppError::Platform)
    }

    pub async fn get_preflight_report(&self) -> AppResult<PartitionPreflightReport> {
        self.ensure_running()?;
        self.provider
            .get_preflight_report()
            .map_err(AppError::Platform)
    }

    pub async fn simulate_transfer(
        &self,
        disk_index: u32,
        source_partition: Option<String>,
        target_partition: String,
        requested_bytes: u64,
    ) -> AppResult<FeasibilityDryRunResult> {
        self.ensure_running()?;
        self.provider
            .simulate_transfer(
                disk_index,
                source_partition.as_deref(),
                &target_partition,
                requested_bytes,
            )
            .map_err(AppError::Platform)
    }
}

impl Default for PartitionModule {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl LuminexModule for PartitionModule {
    fn id(&self) -> &'static str {
        "partitioner"
    }

    fn setting_key(&self) -> &'static str {
        "enable_partitioner"
    }

    async fn start(&self, ctx: ModuleContext) -> AppResult<()> {
        let health = self.health.clone();
        let cancel_token = ctx.cancel_token;

        *health.lock().await = ModuleHealth::Running;

        tokio::spawn(async move {
            cancel_token.cancelled().await;
            *health.lock().await = ModuleHealth::Disabled;
            tracing::info!("Partition module stopped via cancellation token");
        });

        tracing::info!("Partition module started (Tier 0 read-only analysis)");
        Ok(())
    }

    async fn stop(&self) -> AppResult<()> {
        let mut h = self.health.lock().await;
        *h = ModuleHealth::Disabled;
        tracing::info!("Partition module stopped");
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
    use luminex_platform::FakePartitionProvider;
    use tokio_util::sync::CancellationToken;

    #[tokio::test]
    async fn test_partition_module_lifecycle_and_simulation() -> AppResult<()> {
        let fake = Arc::new(FakePartitionProvider::new());
        let module = PartitionModule::with_provider(fake);

        assert_eq!(module.health(), ModuleHealth::Disabled);

        let db = crate::storage::db::AppDb::new_in_memory()?;
        let token = CancellationToken::new();
        let ctx = ModuleContext {
            cancel_token: token.clone(),
            db,
        };

        module.start(ctx).await?;
        assert_eq!(module.health(), ModuleHealth::Running);

        let layouts = module.get_disk_layouts().await?;
        assert!(!layouts.is_empty());

        let preflight = module.get_preflight_report().await?;
        assert!(preflight.safe_for_analysis);

        let sim = module
            .simulate_transfer(
                0,
                Some("D:".to_string()),
                "C:".to_string(),
                10 * 1024 * 1024 * 1024,
            )
            .await?;

        assert!(!sim.directly_adjacent);
        assert!(!sim.transfer_possible_without_relocation);

        module.stop().await?;
        assert_eq!(module.health(), ModuleHealth::Disabled);
        Ok(())
    }

    #[tokio::test]
    async fn test_partition_disabled_rejects_operational_calls() -> AppResult<()> {
        let fake = Arc::new(FakePartitionProvider::new());
        let module = PartitionModule::with_provider(fake);
        assert_eq!(module.health(), ModuleHealth::Disabled);

        assert!(matches!(
            module.get_disk_layouts().await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module.get_preflight_report().await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module
                .simulate_transfer(
                    0,
                    Some("D:".to_string()),
                    "C:".to_string(),
                    10 * 1024 * 1024 * 1024,
                )
                .await,
            Err(AppError::Module { .. })
        ));
        Ok(())
    }
}
