use crate::core::error::{AppError, AppResult};
use crate::core::module::{LuminexModule, ModuleContext, ModuleHealth};
use crate::storage::db::AppDb;
use luminex_platform::{
    is_path_protected, CleanCandidate, CleanCategory, CleanExecutionReport, CleanPreviewResponse,
    CleanerAuditEntry, CleanerProbe, WindowsCleanerProbe,
};
use parking_lot::Mutex as SyncMutex;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex as AsyncMutex;

#[derive(Clone, Debug)]
struct StoredCleanPlan {
    candidates: Vec<CleanCandidate>,
    expires_at_ms: u64,
}

pub struct CleanerModule {
    probe: Arc<dyn CleanerProbe>,
    health: Arc<AsyncMutex<ModuleHealth>>,
    db: Arc<AppDb>,
    plans: Arc<SyncMutex<HashMap<String, StoredCleanPlan>>>,
}

impl CleanerModule {
    pub fn new(db: Arc<AppDb>) -> Self {
        Self::with_probe(Arc::new(WindowsCleanerProbe::new()), db)
    }

    pub fn with_probe(probe: Arc<dyn CleanerProbe>, db: Arc<AppDb>) -> Self {
        Self {
            probe,
            health: Arc::new(AsyncMutex::new(ModuleHealth::Disabled)),
            db,
            plans: Arc::new(SyncMutex::new(HashMap::new())),
        }
    }

    fn ensure_running(&self) -> AppResult<()> {
        if self.health() == ModuleHealth::Disabled {
            return Err(AppError::Module {
                id: "cleaner".to_string(),
                reason: "Cleaner module is disabled in Settings".to_string(),
            });
        }
        Ok(())
    }

    pub async fn preview_clean_plan(
        &self,
        categories: Vec<CleanCategory>,
    ) -> AppResult<CleanPreviewResponse> {
        self.ensure_running()?;
        let mut all_candidates = Vec::new();
        let mut total_bytes: u64 = 0;

        for cat in categories {
            let candidates = self
                .probe
                .scan_category(cat)
                .await
                .map_err(AppError::Platform)?;
            for cand in candidates {
                total_bytes = total_bytes.saturating_add(cand.size_bytes);
                all_candidates.push(cand);
            }
        }

        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_millis() as u64;

        // 10 minute TTL for cleaning plan
        let expires_at_ms = now_ms.saturating_add(600_000);
        let plan_id = format!("clean-{}-{}", now_ms, all_candidates.len());
        let item_count = all_candidates.len();

        {
            let mut plans = self.plans.lock();
            // Prune expired plans
            plans.retain(|_, p| p.expires_at_ms > now_ms);
            plans.insert(
                plan_id.clone(),
                StoredCleanPlan {
                    candidates: all_candidates.clone(),
                    expires_at_ms,
                },
            );
        }

        Ok(CleanPreviewResponse {
            plan_id,
            candidates: all_candidates,
            total_bytes,
            item_count,
            expires_at_ms,
        })
    }

    pub async fn execute_clean_plan(
        &self,
        plan_id: &str,
        selected_paths: Vec<String>,
        dry_run: bool,
    ) -> AppResult<CleanExecutionReport> {
        self.ensure_running()?;
        if selected_paths.is_empty() {
            return Err(AppError::Validation(
                "At least one candidate path must be selected before executing a clean plan"
                    .to_string(),
            ));
        }
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_millis() as u64;

        // One-time retrieval (remove immediately to prevent plan replay)
        let stored_plan = {
            let mut plans = self.plans.lock();
            plans.remove(plan_id)
        };

        let plan = match stored_plan {
            Some(p) => p,
            None => {
                return Err(AppError::Validation(format!(
                    "Clean plan '{}' not found or already executed",
                    plan_id
                )));
            }
        };

        if now_ms > plan.expires_at_ms {
            return Err(AppError::Validation(format!(
                "Clean plan '{}' has expired. Run scan again to generate a fresh preview.",
                plan_id
            )));
        }

        let mut freed_bytes: u64 = 0;
        let mut deleted_count: usize = 0;
        let mut skipped_count: usize = 0;

        for cand in &plan.candidates {
            if !selected_paths.contains(&cand.path) {
                continue;
            }

            let path = Path::new(&cand.path);

            // Mandatory runtime developer shield check: re-verify against deny-list!
            let (is_prot, reason) = is_path_protected(path);
            if is_prot {
                tracing::warn!(
                    "Clean execution halted on protected path {:?}: {}",
                    cand.path,
                    reason
                );
                skipped_count = skipped_count.saturating_add(1);
                let _ = self.db.record_cleaner_audit(
                    &format!("{:?}", cand.category),
                    &cand.path,
                    0,
                    if dry_run { "dry_run" } else { "permanent" },
                    false,
                );
                continue;
            }

            if dry_run {
                freed_bytes = freed_bytes.saturating_add(cand.size_bytes);
                deleted_count = deleted_count.saturating_add(1);
                let _ = self.db.record_cleaner_audit(
                    &format!("{:?}", cand.category),
                    &cand.path,
                    cand.size_bytes,
                    "dry_run",
                    true,
                );
            } else {
                match self.probe.delete_item(path).await {
                    Ok(freed) => {
                        if freed > 0 {
                            freed_bytes = freed_bytes.saturating_add(freed);
                            deleted_count = deleted_count.saturating_add(1);
                            let _ = self.db.record_cleaner_audit(
                                &format!("{:?}", cand.category),
                                &cand.path,
                                freed,
                                "permanent",
                                true,
                            );
                        } else {
                            skipped_count = skipped_count.saturating_add(1);
                            let _ = self.db.record_cleaner_audit(
                                &format!("{:?}", cand.category),
                                &cand.path,
                                0,
                                "permanent",
                                false,
                            );
                        }
                    }
                    Err(luminex_platform::PlatformError::PartialDeletion(detail)) => {
                        // Some content was removed before the failure: record it as "partial",
                        // never as a clean skip (F-12).
                        tracing::warn!("Partial deletion of {:?}: {}", cand.path, detail);
                        skipped_count = skipped_count.saturating_add(1);
                        let _ = self.db.record_cleaner_audit(
                            &format!("{:?}", cand.category),
                            &cand.path,
                            0,
                            "partial",
                            false,
                        );
                    }
                    Err(e) => {
                        tracing::warn!("Failed to delete path {:?}: {}", cand.path, e);
                        skipped_count = skipped_count.saturating_add(1);
                        let _ = self.db.record_cleaner_audit(
                            &format!("{:?}", cand.category),
                            &cand.path,
                            0,
                            "permanent",
                            false,
                        );
                    }
                }
            }
        }

        Ok(CleanExecutionReport {
            plan_id: plan_id.to_string(),
            freed_bytes,
            deleted_count,
            skipped_count,
            dry_run,
        })
    }

    pub fn get_audit_history(&self, limit: usize) -> AppResult<Vec<CleanerAuditEntry>> {
        self.ensure_running()?;
        self.db.get_cleaner_audit_history(limit)
    }
}

#[async_trait::async_trait]
impl LuminexModule for CleanerModule {
    fn id(&self) -> &'static str {
        "cleaner"
    }

    fn setting_key(&self) -> &'static str {
        "enable_cleaner"
    }

    fn health(&self) -> ModuleHealth {
        match self.health.try_lock() {
            Ok(guard) => guard.clone(),
            Err(_) => ModuleHealth::Degraded("Health lock contention".to_string()),
        }
    }

    async fn start(&self, ctx: ModuleContext) -> AppResult<()> {
        let mut h = self.health.lock().await;
        *h = ModuleHealth::Running;
        tracing::info!("Cleaner module started");

        let health = self.health.clone();
        tokio::spawn(async move {
            ctx.cancel_token.cancelled().await;
            let mut h = health.lock().await;
            *h = ModuleHealth::Disabled;
        });

        Ok(())
    }

    async fn stop(&self) -> AppResult<()> {
        let mut h = self.health.lock().await;
        *h = ModuleHealth::Disabled;
        self.plans.lock().clear();
        tracing::info!("Cleaner module stopped, plans purged");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use luminex_platform::{FakeCleanerProbe, RiskLevel};
    use tokio_util::sync::CancellationToken;

    #[tokio::test]
    async fn test_cleaner_preview_and_dry_run() -> AppResult<()> {
        let db_path = std::env::temp_dir().join(format!(
            "test_cleaner_module_{}.db",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let db = Arc::new(AppDb::new(&db_path)?);
        let probe = Arc::new(FakeCleanerProbe::new());
        let module = CleanerModule::with_probe(probe, db.clone());
        let ctx = ModuleContext {
            cancel_token: CancellationToken::new(),
            db: (*db).clone(),
        };
        module.start(ctx).await?;

        let preview = module
            .preview_clean_plan(vec![
                CleanCategory::SystemJunk,
                CleanCategory::BrowserCaches,
            ])
            .await?;

        assert!(!preview.plan_id.is_empty());
        assert_eq!(preview.candidates.len(), 2);
        assert!(preview.total_bytes > 0);

        // Empty selection must be rejected without consuming the plan (A-30)
        let empty_res = module
            .execute_clean_plan(&preview.plan_id, vec![], true)
            .await;
        assert!(matches!(empty_res, Err(AppError::Validation(_))));

        // Execute in dry run with explicit selected paths
        let selected: Vec<String> = preview.candidates.iter().map(|c| c.path.clone()).collect();
        let report = module
            .execute_clean_plan(&preview.plan_id, selected.clone(), true)
            .await?;

        assert!(report.dry_run);
        assert_eq!(report.deleted_count, 2);
        assert_eq!(report.freed_bytes, preview.total_bytes);

        // Plan replay should fail
        let replay_res = module
            .execute_clean_plan(&preview.plan_id, selected, true)
            .await;
        assert!(replay_res.is_err());

        // Audit history should contain 2 entries
        let audit = module.get_audit_history(10)?;
        assert_eq!(audit.len(), 2);

        let _ = std::fs::remove_file(&db_path);
        Ok(())
    }

    #[tokio::test]
    async fn test_cleaner_revalidation_protects_sensitive_files() -> AppResult<()> {
        let db_path = std::env::temp_dir().join(format!(
            "test_cleaner_shield_{}.db",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let db = Arc::new(AppDb::new(&db_path)?);
        let fake_probe = FakeCleanerProbe::new();
        // Inject a sensitive candidate into the fake probe
        {
            let mut list = fake_probe.candidates.lock();
            list.push(CleanCandidate {
                path: "C:\\Users\\dev\\.git\\config".to_string(),
                category: CleanCategory::DevCaches,
                size_bytes: 512,
                risk: RiskLevel::Moderate,
                description: "Sensitive git config".to_string(),
                is_dir: false,
            });
        }
        let probe = Arc::new(fake_probe);
        let module = CleanerModule::with_probe(probe, db.clone());
        let ctx = ModuleContext {
            cancel_token: CancellationToken::new(),
            db: (*db).clone(),
        };
        module.start(ctx).await?;

        let preview = module
            .preview_clean_plan(vec![CleanCategory::DevCaches])
            .await?;

        let selected: Vec<String> = preview.candidates.iter().map(|c| c.path.clone()).collect();
        let report = module
            .execute_clean_plan(&preview.plan_id, selected, false)
            .await?;

        // The .git/config candidate must be skipped!
        assert!(report.skipped_count >= 1);

        let _ = std::fs::remove_file(&db_path);
        Ok(())
    }

    #[tokio::test]
    async fn test_cleaner_disabled_rejects_operational_calls() -> AppResult<()> {
        let db = Arc::new(AppDb::new_in_memory()?);
        let module = CleanerModule::with_probe(Arc::new(FakeCleanerProbe::new()), db);
        assert_eq!(module.health(), ModuleHealth::Disabled);

        assert!(matches!(
            module
                .preview_clean_plan(vec![CleanCategory::SystemJunk])
                .await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module.execute_clean_plan("plan", vec![], true).await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module.get_audit_history(10),
            Err(AppError::Module { .. })
        ));
        Ok(())
    }
}
