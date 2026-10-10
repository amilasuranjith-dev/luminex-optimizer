use crate::core::error::{AppError, AppResult};
use crate::core::module::{LuminexModule, ModuleContext, ModuleHealth};
use luminex_platform::{
    compute_cleaned_path, find_shadowed_binaries, parse_hosts_file, parse_path_string,
    render_hosts_file, BuildThrottleStatus, CleanExecutionReport, DevToolkitProbe, HostsProfile,
    NodeModulesCandidate, PathDoctorReport, WindowsDevToolkitProbe,
};
use parking_lot::Mutex as SyncMutex;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex as AsyncMutex;

pub struct DevToolkitModule {
    probe: Arc<dyn DevToolkitProbe>,
    health: Arc<AsyncMutex<ModuleHealth>>,
    path_backups: Arc<SyncMutex<Vec<(u64, String)>>>,
}

impl DevToolkitModule {
    pub fn new() -> Self {
        Self::with_probe(Arc::new(WindowsDevToolkitProbe::new()))
    }

    pub fn with_probe(probe: Arc<dyn DevToolkitProbe>) -> Self {
        Self {
            probe,
            health: Arc::new(AsyncMutex::new(ModuleHealth::Disabled)),
            path_backups: Arc::new(SyncMutex::new(Vec::new())),
        }
    }

    pub async fn diagnose_path(&self) -> AppResult<PathDoctorReport> {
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
        let backup_available = !self.path_backups.lock().is_empty();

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
        let current = self
            .probe
            .read_user_path()
            .await
            .map_err(AppError::Platform)?;
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_millis() as u64;

        // Store backup before mutation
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
        let previous = {
            let mut backups = self.path_backups.lock();
            backups.pop()
        };

        match previous {
            Some((_, restored)) => {
                self.probe
                    .write_user_path(&restored)
                    .await
                    .map_err(AppError::Platform)?;
                tracing::info!("Rollback successful: User PATH restored to previous state");
                Ok(restored)
            }
            None => Err(AppError::Validation(
                "No previous PATH backup available to restore".to_string(),
            )),
        }
    }

    pub async fn get_hosts_profiles(&self) -> AppResult<Vec<HostsProfile>> {
        let content = self
            .probe
            .read_hosts_file()
            .await
            .map_err(AppError::Platform)?;
        let (profiles, _) = parse_hosts_file(&content);
        Ok(profiles)
    }

    pub async fn save_hosts_profiles(&self, profiles: Vec<HostsProfile>) -> AppResult<()> {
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

    pub async fn scan_node_modules(
        &self,
        search_roots: Vec<String>,
        staleness_days: u32,
    ) -> AppResult<Vec<NodeModulesCandidate>> {
        let roots: Vec<PathBuf> = if search_roots.is_empty() {
            let mut default_roots = Vec::new();
            if let Some(userprofile) = std::env::var_os("USERPROFILE") {
                let up = PathBuf::from(userprofile);
                default_roots.push(up.join("Projects"));
                default_roots.push(up.join("source"));
                default_roots.push(up.join("workspace"));
                default_roots.push(up.join("dev"));
            }
            // Check drive roots e.g. E:\Projects
            let e_proj = PathBuf::from("E:\\Projects");
            if e_proj.exists() {
                default_roots.push(e_proj);
            }
            default_roots
        } else {
            search_roots.into_iter().map(PathBuf::from).collect()
        };

        self.probe
            .scan_node_modules(&roots, staleness_days)
            .await
            .map_err(AppError::Platform)
    }

    pub async fn clean_node_modules(
        &self,
        paths: Vec<String>,
        dry_run: bool,
    ) -> AppResult<CleanExecutionReport> {
        let mut freed_bytes: u64 = 0;
        let mut deleted_count: usize = 0;
        let mut skipped_count: usize = 0;

        for p_str in paths {
            let path = PathBuf::from(&p_str);

            // Mandatory security validation: target must be named node_modules
            let is_node_modules = path
                .file_name()
                .map(|n| n.to_string_lossy().eq_ignore_ascii_case("node_modules"))
                .unwrap_or(false);

            if !is_node_modules {
                tracing::warn!(
                    "Blocked deletion: target {:?} is not a node_modules folder",
                    p_str
                );
                skipped_count = skipped_count.saturating_add(1);
                continue;
            }

            // Target's parent must contain package.json
            if let Some(parent) = path.parent() {
                if !parent.join("package.json").is_file() {
                    tracing::warn!("Blocked deletion: parent {:?} lacks package.json", parent);
                    skipped_count = skipped_count.saturating_add(1);
                    continue;
                }
            } else {
                skipped_count = skipped_count.saturating_add(1);
                continue;
            }

            if dry_run {
                let size = luminex_platform::cleaner::get_dir_size_bounded(&path, 4);
                freed_bytes = freed_bytes.saturating_add(size);
                deleted_count = deleted_count.saturating_add(1);
            } else {
                match self.probe.delete_node_modules(&path).await {
                    Ok(freed) => {
                        freed_bytes = freed_bytes.saturating_add(freed);
                        deleted_count = deleted_count.saturating_add(1);
                    }
                    Err(e) => {
                        tracing::warn!("Failed to delete {:?}: {}", p_str, e);
                        skipped_count = skipped_count.saturating_add(1);
                    }
                }
            }
        }

        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_millis() as u64;

        Ok(CleanExecutionReport {
            plan_id: format!("node-modules-sweep-{}", now_ms),
            freed_bytes,
            deleted_count,
            skipped_count,
            dry_run,
        })
    }

    pub async fn get_build_throttle_status(&self) -> AppResult<BuildThrottleStatus> {
        self.probe
            .get_build_throttle_status()
            .await
            .map_err(AppError::Platform)
    }
}

impl Default for DevToolkitModule {
    fn default() -> Self {
        Self::new()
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
        tracing::info!("DevToolkitModule stopped, backups flushed");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use luminex_platform::FakeDevToolkitProbe;

    #[tokio::test]
    async fn test_dev_toolkit_path_diagnose_and_rollback() -> AppResult<()> {
        let probe = Arc::new(FakeDevToolkitProbe::new());
        let module = DevToolkitModule::with_probe(probe);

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
        let module = DevToolkitModule::with_probe(probe);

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
}
