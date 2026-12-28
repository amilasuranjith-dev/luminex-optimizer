use crate::core::error::{AppError, AppResult};
use crate::core::module::{LuminexModule, ModuleContext, ModuleHealth};
use crate::storage::db::AppDb;
use luminex_platform::{
    compute_cleaned_path, find_shadowed_binaries, parse_hosts_file, parse_path_string,
    render_hosts_file, validate_dev_artifact, validate_hosts_profiles, validate_path_value,
    BuildThrottleStatus, CleanExecutionReport, DevArtifactCandidate, DevToolkitProbe, HostsProfile,
    PathDoctorReport, PlatformError, WindowsDevToolkitProbe,
};
use parking_lot::Mutex as SyncMutex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex as AsyncMutex;
use ts_rs::TS;

const ARTIFACT_PLAN_TTL_MS: u64 = 600_000;
const MAX_ARTIFACT_ROOTS: usize = 8;
const MAX_STALENESS_DAYS: u32 = 3650;
const PATH_BACKUP_SETTING_KEY: &str = "dev_toolkit.path_backup";

/// Preview returned to the UI. The UI refers to candidates only by `artifact_id`.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/bindings/ArtifactPreview.ts")]
pub struct ArtifactPreview {
    pub plan_id: String,
    #[ts(type = "number")]
    pub expires_at_ms: u64,
    #[ts(type = "number")]
    pub total_bytes: u64,
    pub candidates: Vec<DevArtifactCandidate>,
}

#[derive(Clone, Debug)]
struct StoredArtifactPlan {
    candidates: Vec<DevArtifactCandidate>,
    staleness_days: u32,
    expires_at_ms: u64,
}

fn now_ms() -> u64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO);
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

/// Resolves user-supplied workspace roots. Empty input falls back to safe defaults.
/// Relative paths, `..` components, and drive roots are refused.
fn resolve_artifact_roots(raw: Vec<String>) -> AppResult<Vec<std::path::PathBuf>> {
    let inputs = if raw.is_empty() {
        default_artifact_roots()
    } else {
        raw
    };
    if inputs.len() > MAX_ARTIFACT_ROOTS {
        return Err(AppError::Validation(format!(
            "At most {} workspace roots can be scanned at once",
            MAX_ARTIFACT_ROOTS
        )));
    }
    let mut roots = Vec::new();
    for input in inputs {
        let trimmed = input.trim();
        let path = std::path::PathBuf::from(trimmed);
        let has_parent = path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir));
        if trimmed.is_empty() || !path.is_absolute() || has_parent {
            return Err(AppError::Validation(
                "Workspace roots must be absolute paths without '..'".to_string(),
            ));
        }
        // A drive root such as "E:\" has 2 components (prefix + root); "E:\\Projects" has 3.
        if path.components().count() < 3 {
            return Err(AppError::Validation(
                "Refusing to scan a drive root; choose a workspace folder".to_string(),
            ));
        }
        if !path.is_dir() {
            return Err(AppError::Validation(format!(
                "Workspace root does not exist: {}",
                trimmed
            )));
        }
        roots.push(path);
    }
    if roots.is_empty() {
        return Err(AppError::Validation(
            "No workspace roots configured".to_string(),
        ));
    }
    Ok(roots)
}

fn default_artifact_roots() -> Vec<String> {
    let mut roots = Vec::new();
    let e_projects = std::path::PathBuf::from("E:\\Projects");
    if e_projects.is_dir() {
        roots.push(e_projects.to_string_lossy().to_string());
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let projects = std::path::PathBuf::from(profile).join("Projects");
        if projects.is_dir() {
            roots.push(projects.to_string_lossy().to_string());
        }
    }
    roots
}

pub struct DevToolkitModule {
    probe: Arc<dyn DevToolkitProbe>,
    health: Arc<AsyncMutex<ModuleHealth>>,
    path_backups: Arc<SyncMutex<Vec<(u64, String)>>>,
    db: Arc<AppDb>,
    artifact_plans: Arc<SyncMutex<HashMap<String, StoredArtifactPlan>>>,
}

impl DevToolkitModule {
    pub fn new(db: Arc<AppDb>) -> Self {
        Self::with_probe(Arc::new(WindowsDevToolkitProbe::new()), db)
    }

    pub fn with_probe(probe: Arc<dyn DevToolkitProbe>, db: Arc<AppDb>) -> Self {
        Self {
            probe,
            health: Arc::new(AsyncMutex::new(ModuleHealth::Disabled)),
            path_backups: Arc::new(SyncMutex::new(Vec::new())),
            db,
            artifact_plans: Arc::new(SyncMutex::new(HashMap::new())),
        }
    }

    fn ensure_running(&self) -> AppResult<()> {
        if self.health() == ModuleHealth::Disabled {
            return Err(AppError::Module {
                id: "dev_toolkit".to_string(),
                reason: "Dev Toolkit module is disabled in Settings".to_string(),
            });
        }
        Ok(())
    }

    pub async fn diagnose_path(&self) -> AppResult<PathDoctorReport> {
        self.ensure_running()?;
        let raw_path = self
            .probe
            .read_user_path()
            .await
            .map_err(AppError::Platform)?;
        let entries = parse_path_string(&raw_path);

        let total_count = entries.len();
        let missing_count = entries.iter().filter(|e| !e.exists).count();
        let duplicate_count = entries.iter().filter(|e| e.is_duplicate).count();

        // Search dirs for shadowed binaries
        let search_dirs: Vec<PathBuf> = entries
            .iter()
            .filter(|e| e.exists)
            .map(|e| PathBuf::from(&e.expanded))
            .collect();

        let target_binaries = [
            "node.exe",
            "python.exe",
            "git.exe",
            "cargo.exe",
            "rustc.exe",
            "code.cmd",
        ];
        let shadowed = find_shadowed_binaries(&search_dirs, &target_binaries);
        let proposed_path = compute_cleaned_path(&entries);
        let persisted_backup = self
            .db
            .get_setting(PATH_BACKUP_SETTING_KEY)?
            .map(|value| !value.is_empty())
            .unwrap_or(false);
        let backup_available = !self.path_backups.lock().is_empty() || persisted_backup;

        Ok(PathDoctorReport {
            entries,
            total_count,
            missing_count,
            duplicate_count,
            shadowed,
            proposed_path,
            backup_available,
        })
    }

    pub async fn apply_path_clean(&self, proposed_path: &str) -> AppResult<()> {
        self.ensure_running()?;
        validate_path_value(proposed_path).map_err(|err| AppError::Validation(err.to_string()))?;
        let current = self
            .probe
            .read_user_path()
            .await
            .map_err(AppError::Platform)?;
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_millis() as u64;

        // Persist the backup before mutation so rollback survives a restart.
        self.db.set_setting(PATH_BACKUP_SETTING_KEY, &current)?;
        {
            let mut backups = self.path_backups.lock();
            backups.push((now_ms, current));
        }

        self.probe
            .write_user_path(proposed_path)
            .await
            .map_err(AppError::Platform)?;

        tracing::info!("Applied cleaned User PATH; backup recorded");
        Ok(())
    }

    pub async fn rollback_path(&self) -> AppResult<String> {
        self.ensure_running()?;
        let from_memory = { self.path_backups.lock().pop() };
        let (restored, was_in_memory) = match from_memory {
            Some((_, value)) => (value, true),
            None => {
                let value = self
                    .db
                    .get_setting(PATH_BACKUP_SETTING_KEY)?
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| {
                        AppError::Validation(
                            "No previous PATH backup available to restore".to_string(),
                        )
                    })?;
                (value, false)
            }
        };

        if let Err(err) = self.probe.write_user_path(&restored).await {
            if was_in_memory {
                let now_ms = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or(Duration::ZERO)
                    .as_millis() as u64;
                self.path_backups.lock().push((now_ms, restored));
            }
            return Err(AppError::Platform(err));
        }

        if let Err(err) = self.db.set_setting(PATH_BACKUP_SETTING_KEY, "") {
            tracing::warn!("Failed to clear persisted PATH backup: {}", err);
        }
        tracing::info!("Rollback successful: User PATH restored to previous state");
        Ok(restored)
    }

    pub async fn get_hosts_profiles(&self) -> AppResult<Vec<HostsProfile>> {
        self.ensure_running()?;
        let content = self
            .probe
            .read_hosts_file()
            .await
            .map_err(AppError::Platform)?;
        let (profiles, _) = parse_hosts_file(&content);
        Ok(profiles)
    }

    pub async fn save_hosts_profiles(&self, profiles: Vec<HostsProfile>) -> AppResult<()> {
        self.ensure_running()?;
        validate_hosts_profiles(&profiles).map_err(|err| AppError::Validation(err.to_string()))?;
        let current_content = self
            .probe
            .read_hosts_file()
            .await
            .map_err(AppError::Platform)?;
        let (_, unmanaged_base) = parse_hosts_file(&current_content);

        let new_content = render_hosts_file(&unmanaged_base, &profiles);
        self.probe
            .write_hosts_file(&new_content)
            .await
            .map_err(AppError::Platform)?;

        tracing::info!("Hosts file managed profiles updated");
        Ok(())
    }

    /// Phase 1 (preview): scan the configured roots and store a plan with a 10 minute TTL.
    /// Candidates are returned with stable `artifact_id`s; execution accepts only those IDs.
    pub async fn preview_artifact_sweep(
        &self,
        search_roots: Vec<String>,
        staleness_days: u32,
    ) -> AppResult<ArtifactPreview> {
        self.ensure_running()?;
        if staleness_days == 0 || staleness_days > MAX_STALENESS_DAYS {
            return Err(AppError::Validation(format!(
                "Staleness threshold must be between 1 and {} days",
                MAX_STALENESS_DAYS
            )));
        }
        let roots = resolve_artifact_roots(search_roots)?;
        let now = now_ms();
        let found = self
            .probe
            .scan_dev_artifacts(&roots, staleness_days, now)
            .await
            .map_err(AppError::Platform)?;

        let expires_at_ms = now.saturating_add(ARTIFACT_PLAN_TTL_MS);
        let plan_id = format!("artifact-plan-{}-{}", now, found.len());
        let candidates: Vec<DevArtifactCandidate> = found
            .into_iter()
            .enumerate()
            .map(|(index, mut candidate)| {
                candidate.artifact_id = format!("{}-{}", plan_id, index);
                candidate
            })
            .collect();
        let total_bytes = candidates
            .iter()
            .fold(0u64, |acc, c| acc.saturating_add(c.size_bytes));

        {
            let mut plans = self.artifact_plans.lock();
            plans.retain(|_, p| p.expires_at_ms > now);
            plans.insert(
                plan_id.clone(),
                StoredArtifactPlan {
                    candidates: candidates.clone(),
                    staleness_days,
                    expires_at_ms,
                },
            );
        }

        Ok(ArtifactPreview {
            plan_id,
            expires_at_ms,
            total_bytes,
            candidates,
        })
    }

    /// Phase 2 (execute): act only on `artifact_ids` present in the stored plan. A dry run keeps
    /// the plan; a real run consumes it so it cannot be replayed. Every candidate is re-validated
    /// and each outcome is written to the `cleaner_audit` ledger.
    pub async fn execute_artifact_sweep(
        &self,
        plan_id: &str,
        artifact_ids: Vec<String>,
        dry_run: bool,
    ) -> AppResult<CleanExecutionReport> {
        self.ensure_running()?;
        let now = now_ms();
        let plan = {
            let mut plans = self.artifact_plans.lock();
            if dry_run {
                plans.get(plan_id).cloned()
            } else {
                plans.remove(plan_id)
            }
        };
        let plan = plan.ok_or_else(|| {
            AppError::Validation(format!(
                "Artifact plan '{}' not found or already executed",
                plan_id
            ))
        })?;
        if now > plan.expires_at_ms {
            return Err(AppError::Validation(
                "Artifact plan has expired. Run the preview again.".to_string(),
            ));
        }

        let selected: HashSet<String> = artifact_ids.into_iter().collect();
        let known: HashSet<&str> = plan
            .candidates
            .iter()
            .map(|c| c.artifact_id.as_str())
            .collect();
        let mut skipped = selected
            .iter()
            .filter(|id| !known.contains(id.as_str()))
            .count();
        let mut freed: u64 = 0;
        let mut deleted: usize = 0;
        let mode = if dry_run { "dry_run" } else { "permanent" };

        for cand in plan
            .candidates
            .iter()
            .filter(|c| selected.contains(&c.artifact_id))
        {
            let project = std::path::PathBuf::from(&cand.project_path);
            let artifact = std::path::PathBuf::from(&cand.artifact_path);
            let category = format!("DevArtifact:{}", cand.kind.label());

            let outcome = if dry_run {
                let (p, a, k, days) = (
                    project.clone(),
                    artifact.clone(),
                    cand.kind,
                    plan.staleness_days,
                );
                match tokio::task::spawn_blocking(move || {
                    validate_dev_artifact(&p, &a, k, days, now)
                })
                .await
                {
                    Ok(result) => result,
                    Err(e) => Err(PlatformError::Win32 {
                        code: 1,
                        message: format!("Artifact validation task failed: {}", e),
                    }),
                }
            } else {
                self.probe
                    .delete_dev_artifact(&project, &artifact, cand.kind, plan.staleness_days, now)
                    .await
            };

            match outcome {
                Ok(bytes) if bytes > 0 => {
                    freed = freed.saturating_add(bytes);
                    deleted = deleted.saturating_add(1);
                    self.record_audit(&category, &cand.artifact_path, bytes, mode, true);
                }
                Ok(_) => {
                    skipped = skipped.saturating_add(1);
                    self.record_audit(&category, &cand.artifact_path, 0, mode, false);
                }
                Err(PlatformError::PartialDeletion(detail)) => {
                    tracing::warn!("Partial artifact deletion: {}", detail);
                    skipped = skipped.saturating_add(1);
                    self.record_audit(&category, &cand.artifact_path, 0, "partial", false);
                }
                Err(e) => {
                    tracing::warn!("Artifact refused or failed: {}", e);
                    skipped = skipped.saturating_add(1);
                    self.record_audit(&category, &cand.artifact_path, 0, mode, false);
                }
            }
        }

        Ok(CleanExecutionReport {
            plan_id: plan_id.to_string(),
            freed_bytes: freed,
            deleted_count: deleted,
            skipped_count: skipped,
            dry_run,
        })
    }

    fn record_audit(&self, category: &str, path: &str, bytes: u64, mode: &str, success: bool) {
        if let Err(e) = self
            .db
            .record_cleaner_audit(category, path, bytes, mode, success)
        {
            tracing::warn!("Failed to write artifact audit entry: {}", e);
        }
    }

    pub async fn get_build_throttle_status(&self) -> AppResult<BuildThrottleStatus> {
        self.ensure_running()?;
        self.probe
            .get_build_throttle_status()
            .await
            .map_err(AppError::Platform)
    }
}

#[async_trait::async_trait]
impl LuminexModule for DevToolkitModule {
    fn id(&self) -> &'static str {
        "dev_toolkit"
    }

    fn setting_key(&self) -> &'static str {
        "enable_dev_toolkit"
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
        tracing::info!("DevToolkitModule started");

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
        self.path_backups.lock().clear();
        tracing::info!("DevToolkitModule stopped; persisted backups retained");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use luminex_platform::FakeDevToolkitProbe;
    use tokio_util::sync::CancellationToken;

    async fn start_module(module: &DevToolkitModule) -> AppResult<()> {
        let ctx = ModuleContext {
            cancel_token: CancellationToken::new(),
            db: AppDb::new_in_memory()?,
        };
        module.start(ctx).await
    }

    #[tokio::test]
    async fn test_dev_toolkit_path_diagnose_and_rollback() -> AppResult<()> {
        let probe = Arc::new(FakeDevToolkitProbe::new());
        let module = DevToolkitModule::with_probe(probe, Arc::new(AppDb::new_in_memory()?));
        start_module(&module).await?;

        let report = module.diagnose_path().await?;
        assert_eq!(report.total_count, 5);
        assert!(report.missing_count >= 1);
        assert!(report.duplicate_count >= 1);

        // Apply path clean
        let initial_raw = module
            .probe
            .read_user_path()
            .await
            .map_err(AppError::Platform)?;
        module.apply_path_clean(&report.proposed_path).await?;

        let modified_raw = module
            .probe
            .read_user_path()
            .await
            .map_err(AppError::Platform)?;
        assert_ne!(initial_raw, modified_raw);

        // Rollback
        let restored = module.rollback_path().await?;
        assert_eq!(restored, initial_raw);

        Ok(())
    }

    #[tokio::test]
    async fn test_dev_toolkit_hosts_management() -> AppResult<()> {
        let probe = Arc::new(FakeDevToolkitProbe::new());
        let module = DevToolkitModule::with_probe(probe, Arc::new(AppDb::new_in_memory()?));
        start_module(&module).await?;

        let profiles = module.get_hosts_profiles().await?;
        assert_eq!(profiles.len(), 0);

        let new_profiles = vec![HostsProfile {
            name: "TestProfile".to_string(),
            enabled: true,
            rules: vec![luminex_platform::HostsRule {
                ip: "127.0.0.1".to_string(),
                hostname: "mytest.local".to_string(),
                enabled: true,
            }],
        }];

        module.save_hosts_profiles(new_profiles).await?;

        let updated = module.get_hosts_profiles().await?;
        assert_eq!(updated.len(), 1);
        if let Some(first) = updated.first() {
            assert_eq!(first.name, "TestProfile");
            assert!(first.enabled);
        }

        Ok(())
    }

    #[tokio::test]
    async fn test_dev_toolkit_rejects_invalid_hosts_profiles() -> AppResult<()> {
        let probe = Arc::new(FakeDevToolkitProbe::new());
        let module = DevToolkitModule::with_probe(probe.clone(), Arc::new(AppDb::new_in_memory()?));
        start_module(&module).await?;

        let before = probe.read_hosts_file().await.map_err(AppError::Platform)?;
        let bad_profiles = vec![HostsProfile {
            name: "Injected".to_string(),
            enabled: true,
            rules: vec![luminex_platform::HostsRule {
                ip: "127.0.0.1".to_string(),
                hostname: "good.local\n127.0.0.1 evil.local".to_string(),
                enabled: true,
            }],
        }];
        assert!(matches!(
            module.save_hosts_profiles(bad_profiles).await,
            Err(AppError::Validation(_))
        ));
        let bad_ip = vec![HostsProfile {
            name: "BadIp".to_string(),
            enabled: true,
            rules: vec![luminex_platform::HostsRule {
                ip: "not-an-ip".to_string(),
                hostname: "api.local".to_string(),
                enabled: true,
            }],
        }];
        assert!(matches!(
            module.save_hosts_profiles(bad_ip).await,
            Err(AppError::Validation(_))
        ));
        let after = probe.read_hosts_file().await.map_err(AppError::Platform)?;
        assert_eq!(before, after);
        Ok(())
    }

    #[tokio::test]
    async fn test_dev_toolkit_rejects_invalid_path_text() -> AppResult<()> {
        let probe = Arc::new(FakeDevToolkitProbe::new());
        let module = DevToolkitModule::with_probe(probe.clone(), Arc::new(AppDb::new_in_memory()?));
        start_module(&module).await?;

        let before = probe.read_user_path().await.map_err(AppError::Platform)?;
        for invalid in [
            "",
            "C:\\Windows\nC:\\Evil",
            "C:\\Windows\r\nC:\\Evil",
            "C:\\Windows\x00;C:\\Evil",
            "C:\\Windows;C:\\bad\"quote",
            "relative\\path;C:\\Windows",
            "C:\\Windows;%UNCLOSED",
        ] {
            assert!(
                matches!(
                    module.apply_path_clean(invalid).await,
                    Err(AppError::Validation(_))
                ),
                "expected validation rejection for {:?}",
                invalid
            );
        }
        let after = probe.read_user_path().await.map_err(AppError::Platform)?;
        assert_eq!(before, after);
        Ok(())
    }

    #[tokio::test]
    async fn test_dev_toolkit_rollback_survives_fresh_module() -> AppResult<()> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("luminex_dev_toolkit_{}", nanos));
        std::fs::create_dir_all(&dir)?;
        let db = Arc::new(AppDb::new(dir.join("test.db"))?);
        let probe = Arc::new(FakeDevToolkitProbe::new());

        let first = DevToolkitModule::with_probe(probe.clone(), db.clone());
        start_module(&first).await?;
        let report = first.diagnose_path().await?;
        let initial_raw = probe.read_user_path().await.map_err(AppError::Platform)?;
        first.apply_path_clean(&report.proposed_path).await?;
        first.stop().await?;

        let second = DevToolkitModule::with_probe(probe.clone(), db);
        start_module(&second).await?;
        let report_after_restart = second.diagnose_path().await?;
        assert!(report_after_restart.backup_available);
        let restored = second.rollback_path().await?;
        assert_eq!(restored, initial_raw);
        let no_more_backup = second.diagnose_path().await?;
        assert!(!no_more_backup.backup_available);

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[tokio::test]
    async fn test_dev_toolkit_disabled_rejects_operational_calls() -> AppResult<()> {
        let module = DevToolkitModule::with_probe(
            Arc::new(FakeDevToolkitProbe::new()),
            Arc::new(AppDb::new_in_memory()?),
        );
        assert_eq!(module.health(), ModuleHealth::Disabled);

        assert!(matches!(
            module.diagnose_path().await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module.apply_path_clean("C:\\Windows").await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module.rollback_path().await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module.get_hosts_profiles().await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module.save_hosts_profiles(vec![]).await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module.preview_artifact_sweep(vec![], 14).await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module.execute_artifact_sweep("plan", vec![], true).await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module.get_build_throttle_status().await,
            Err(AppError::Module { .. })
        ));
        Ok(())
    }
}

#[cfg(test)]
mod artifact_sweep_tests {
    use super::*;
    use luminex_platform::{ArtifactKind, FakeDevToolkitProbe};

    fn temp_workspace(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("luminex_s11_{}_{}", tag, nanos));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    fn fixture(id: &str, project: &str) -> DevArtifactCandidate {
        DevArtifactCandidate {
            artifact_id: id.to_string(),
            project_path: project.to_string(),
            artifact_path: format!("{}\node_modules", project),
            kind: ArtifactKind::NodeModules,
            size_bytes: 1024,
            last_activity_ms: 1,
            days_idle: 120,
        }
    }

    fn module_with(fake: Arc<FakeDevToolkitProbe>) -> AppResult<DevToolkitModule> {
        let db = Arc::new(AppDb::new_in_memory()?);
        Ok(DevToolkitModule::with_probe(fake, db))
    }

    async fn start_module(module: &DevToolkitModule) -> AppResult<()> {
        let ctx = ModuleContext {
            cancel_token: tokio_util::sync::CancellationToken::new(),
            db: AppDb::new_in_memory()?,
        };
        module.start(ctx).await
    }

    #[tokio::test]
    async fn preview_assigns_ids_and_stores_plan() -> AppResult<()> {
        let fake = Arc::new(FakeDevToolkitProbe::new());
        fake.artifacts
            .lock()
            .push(fixture("", "E:\\Projects\\old-app"));
        let module = module_with(fake)?;
        start_module(&module).await?;
        let root = temp_workspace("preview");
        let preview = module
            .preview_artifact_sweep(vec![root.to_string_lossy().to_string()], 14)
            .await?;
        assert_eq!(preview.candidates.len(), 1);
        let id = preview
            .candidates
            .first()
            .map(|c| c.artifact_id.clone())
            .unwrap_or_default();
        assert!(!id.is_empty(), "every candidate gets a stable artifact_id");
        assert!(module.artifact_plans.lock().contains_key(&preview.plan_id));
        let _ = std::fs::remove_dir_all(&root);
        Ok(())
    }

    #[tokio::test]
    async fn preview_refuses_drive_roots_relative_paths_and_bad_thresholds() -> AppResult<()> {
        let module = module_with(Arc::new(FakeDevToolkitProbe::new()))?;
        start_module(&module).await?;
        assert!(module
            .preview_artifact_sweep(vec!["E:\\".to_string()], 14)
            .await
            .is_err());
        assert!(module
            .preview_artifact_sweep(vec!["relative\\dir".to_string()], 14)
            .await
            .is_err());
        let root = temp_workspace("traversal");
        let escaping = format!("{}\\..\\..\\Windows", root.to_string_lossy());
        assert!(module
            .preview_artifact_sweep(vec![escaping], 14)
            .await
            .is_err());
        assert!(module
            .preview_artifact_sweep(vec![root.to_string_lossy().to_string()], 0)
            .await
            .is_err());
        let _ = std::fs::remove_dir_all(&root);
        Ok(())
    }

    #[tokio::test]
    async fn execute_acts_only_on_plan_ids_and_consumes_real_runs() -> AppResult<()> {
        let fake = Arc::new(FakeDevToolkitProbe::new());
        fake.artifacts
            .lock()
            .push(fixture("", "E:\\Projects\\old-app"));
        let module = module_with(fake)?;
        start_module(&module).await?;
        let root = temp_workspace("execute");
        let preview = module
            .preview_artifact_sweep(vec![root.to_string_lossy().to_string()], 14)
            .await?;
        let id = preview
            .candidates
            .first()
            .map(|c| c.artifact_id.clone())
            .unwrap_or_default();

        // An ID that is not in the plan is skipped; the frontend cannot inject paths.
        let report = module
            .execute_artifact_sweep(&preview.plan_id, vec!["forged-id".to_string()], true)
            .await?;
        assert_eq!(report.skipped_count, 1);
        assert_eq!(report.deleted_count, 0);

        // Dry run keeps the plan alive.
        let _ = module
            .execute_artifact_sweep(&preview.plan_id, vec![id.clone()], true)
            .await?;
        assert!(module.artifact_plans.lock().contains_key(&preview.plan_id));

        // Real run consumes the plan: replay is refused.
        let _ = module
            .execute_artifact_sweep(&preview.plan_id, vec![id.clone()], false)
            .await?;
        assert!(!module.artifact_plans.lock().contains_key(&preview.plan_id));
        let replay = module
            .execute_artifact_sweep(&preview.plan_id, vec![id], false)
            .await;
        assert!(replay.is_err());
        let _ = std::fs::remove_dir_all(&root);
        Ok(())
    }

    #[tokio::test]
    async fn expired_plan_is_refused() -> AppResult<()> {
        let module = module_with(Arc::new(FakeDevToolkitProbe::new()))?;
        start_module(&module).await?;
        module.artifact_plans.lock().insert(
            "expired-plan".to_string(),
            StoredArtifactPlan {
                candidates: vec![fixture("c1", "E:\\Projects\\x")],
                staleness_days: 14,
                expires_at_ms: 1,
            },
        );
        assert!(module
            .execute_artifact_sweep("expired-plan", vec!["c1".to_string()], false)
            .await
            .is_err());
        Ok(())
    }
}
