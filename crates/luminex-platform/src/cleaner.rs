use crate::{PlatformError, PlatformResult};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
#[cfg(any(test, feature = "test-fakes"))]
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/CleanCategory.ts")]
pub enum CleanCategory {
    SystemJunk,
    BrowserCaches,
    DevCaches,
    OemLeftovers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/RiskLevel.ts")]
pub enum RiskLevel {
    Safe,
    Moderate,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/CleanCandidate.ts")]
pub struct CleanCandidate {
    pub path: String,
    pub category: CleanCategory,
    #[ts(type = "number")]
    pub size_bytes: u64,
    pub risk: RiskLevel,
    pub description: String,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/CleanPreviewResponse.ts")]
pub struct CleanPreviewResponse {
    pub plan_id: String,
    pub candidates: Vec<CleanCandidate>,
    #[ts(type = "number")]
    pub total_bytes: u64,
    pub item_count: usize,
    #[ts(type = "number")]
    pub expires_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/CleanExecutionReport.ts")]
pub struct CleanExecutionReport {
    pub plan_id: String,
    #[ts(type = "number")]
    pub freed_bytes: u64,
    pub deleted_count: usize,
    pub skipped_count: usize,
    pub dry_run: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/CleanerAuditEntry.ts")]
pub struct CleanerAuditEntry {
    #[ts(type = "number")]
    pub id: i64,
    #[ts(type = "number")]
    pub timestamp_ms: u64,
    pub category: CleanCategory,
    pub path: String,
    #[ts(type = "number")]
    pub bytes_freed: u64,
    pub mode: String,
    pub success: bool,
}

/// Evaluates whether a filesystem path is shielded by the Developer Shield deny-list.
pub fn is_path_protected(path: &Path) -> (bool, &'static str) {
    let path_str = path.to_string_lossy();
    let path_lower = path_str.to_lowercase();

    // Check sensitive file extensions
    if path_lower.ends_with(".vhdx")
        || path_lower.ends_with(".vmdk")
        || path_lower.ends_with(".qcow2")
    {
        return (true, "Protected virtual machine disk image");
    }

    if (path_lower.contains("android") && path_lower.contains("sdk"))
        || path_lower.contains(".android")
    {
        return (true, "Android SDK installation or AVD directory");
    }

    // Check component-wise
    for component in path.components() {
        let comp_str = component.as_os_str().to_string_lossy();
        let comp_lower = comp_str.to_lowercase();

        if comp_lower == ".git" {
            return (true, "Active Git version control repository");
        }
        if comp_lower == ".ssh" {
            return (true, "SSH keys and configurations");
        }
        if comp_lower == ".aws" || comp_lower == ".azure" || comp_lower == ".kube" {
            return (true, "Cloud provider authentication credentials");
        }
        if comp_lower == ".gnupg" {
            return (true, "GPG encryption keys and keyrings");
        }
        if comp_lower == ".claude" {
            return (
                true,
                "Claude Code configuration (holds ANTHROPIC_AUTH_TOKEN)",
            );
        }
        if comp_lower.starts_with(".env") {
            return (true, "Environment secrets file (.env)");
        }
        if comp_lower == "gradle.properties" || comp_lower == "settings.xml" {
            return (true, "Build tool credential configuration");
        }
        if comp_lower == ".npmrc" {
            return (true, "NPM authentication token configuration");
        }
        if comp_lower == "avd" || comp_lower.starts_with(".android") {
            return (true, "Android virtual device or keystore");
        }
        if comp_lower.contains("android") && comp_lower.contains("sdk") {
            return (true, "Android SDK installation");
        }
    }

    // Protect system root directories themselves
    if path_str == "C:\\"
        || path_str == "C:\\Windows"
        || path_str == "C:\\Program Files"
        || path_str == "C:\\Program Files (x86)"
        || path_str == "C:\\Users"
    {
        return (true, "Critical OS operating system root");
    }

    (false, "")
}

/// Checks if a file or directory is a Windows reparse point (junction or symlink).
#[cfg(target_os = "windows")]
pub fn is_reparse_point(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        // FILE_ATTRIBUTE_REPARSE_POINT = 0x400
        (meta.file_attributes() & 0x400) != 0
    } else {
        false
    }
}

#[cfg(not(target_os = "windows"))]
pub fn is_reparse_point(path: &Path) -> bool {
    path.is_symlink()
}

/// Calculates directory size without traversing reparse points.
pub fn get_dir_size_bounded(dir: &Path, max_depth: usize) -> u64 {
    if max_depth == 0 || is_reparse_point(dir) {
        return 0;
    }
    let mut total = 0u64;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if is_path_protected(&path).0 {
                continue;
            }
            if let Ok(meta) = std::fs::symlink_metadata(&path) {
                if meta.is_file() {
                    total = total.saturating_add(meta.len());
                } else if meta.is_dir() && !is_reparse_point(&path) {
                    total = total.saturating_add(get_dir_size_bounded(&path, max_depth - 1));
                }
            }
        }
    }
    total
}

#[async_trait::async_trait]
pub trait CleanerProbe: Send + Sync {
    async fn scan_category(&self, category: CleanCategory) -> PlatformResult<Vec<CleanCandidate>>;
    async fn delete_item(&self, path: &Path) -> PlatformResult<u64>;
    async fn is_process_running(&self, exe_name: &str) -> PlatformResult<bool>;
}

// ---------------------------------------------------------------------------
// Real Windows Cleaner Implementation
// ---------------------------------------------------------------------------

pub struct WindowsCleanerProbe {
    sys: Mutex<sysinfo::System>,
}

impl WindowsCleanerProbe {
    pub fn new() -> Self {
        Self {
            sys: Mutex::new(sysinfo::System::new()),
        }
    }

    fn get_allowlisted_roots(
        &self,
        category: CleanCategory,
    ) -> Vec<(PathBuf, &'static str, RiskLevel)> {
        let mut roots = Vec::new();

        match category {
            CleanCategory::SystemJunk => {
                // User temp
                if let Some(temp) = std::env::var_os("TEMP") {
                    roots.push((PathBuf::from(temp), "User Temporary Files", RiskLevel::Safe));
                }
                // Windows temp
                if let Some(windir) = std::env::var_os("WINDIR") {
                    let win_temp = PathBuf::from(windir).join("Temp");
                    roots.push((win_temp, "Windows System Temp", RiskLevel::Safe));
                }
                // WER Crash Dumps
                if let Some(localappdata) = std::env::var_os("LOCALAPPDATA") {
                    let wer = PathBuf::from(&localappdata).join("CrashDumps");
                    roots.push((wer, "Application Crash Dumps", RiskLevel::Safe));
                }
            }
            CleanCategory::BrowserCaches => {
                if let Some(localappdata) = std::env::var_os("LOCALAPPDATA") {
                    let local = PathBuf::from(localappdata);
                    // Google Chrome Cache
                    let chrome = local
                        .join("Google")
                        .join("Chrome")
                        .join("User Data")
                        .join("Default")
                        .join("Cache");
                    roots.push((chrome, "Google Chrome Disk Cache", RiskLevel::Safe));

                    // Microsoft Edge Cache
                    let edge = local
                        .join("Microsoft")
                        .join("Edge")
                        .join("User Data")
                        .join("Default")
                        .join("Cache");
                    roots.push((edge, "Microsoft Edge Disk Cache", RiskLevel::Safe));

                    // Brave Browser Cache
                    let brave = local
                        .join("BraveSoftware")
                        .join("Brave-Browser")
                        .join("User Data")
                        .join("Default")
                        .join("Cache");
                    roots.push((brave, "Brave Browser Disk Cache", RiskLevel::Safe));
                }
            }
            CleanCategory::DevCaches => {
                // NPM Cache
                if let Some(appdata) = std::env::var_os("APPDATA") {
                    let npm = PathBuf::from(appdata).join("npm-cache");
                    roots.push((npm, "Node Package Manager (NPM) Cache", RiskLevel::Moderate));
                }
                // Gradle Caches (transforms only, never properties)
                if let Some(userprofile) = std::env::var_os("USERPROFILE") {
                    let gradle_transforms = PathBuf::from(&userprofile)
                        .join(".gradle")
                        .join("caches")
                        .join("transforms-3");
                    roots.push((
                        gradle_transforms,
                        "Gradle Dependency Transform Cache",
                        RiskLevel::Moderate,
                    ));

                    // Pip Cache
                    if let Some(localappdata) = std::env::var_os("LOCALAPPDATA") {
                        let pip = PathBuf::from(localappdata).join("pip").join("cache");
                        roots.push((pip, "Python PIP Cache", RiskLevel::Moderate));
                    }
                }
            }
            CleanCategory::OemLeftovers => {
                let swsetup = PathBuf::from("C:\\SWSetup");
                if swsetup.exists() {
                    roots.push((
                        swsetup,
                        "HP OEM Driver Setup Leftovers",
                        RiskLevel::Moderate,
                    ));
                }
            }
        }

        roots
    }
}

impl Default for WindowsCleanerProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl CleanerProbe for WindowsCleanerProbe {
    async fn scan_category(&self, category: CleanCategory) -> PlatformResult<Vec<CleanCandidate>> {
        // If scanning browser caches, check if browser processes are running to avoid locked files
        if category == CleanCategory::BrowserCaches {
            let mut sys = self.sys.lock();
            sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
            let has_chrome = sys
                .processes()
                .values()
                .any(|p| p.name().eq_ignore_ascii_case("chrome.exe"));
            let has_edge = sys
                .processes()
                .values()
                .any(|p| p.name().eq_ignore_ascii_case("msedge.exe"));
            let has_brave = sys
                .processes()
                .values()
                .any(|p| p.name().eq_ignore_ascii_case("brave.exe"));

            if has_chrome || has_edge || has_brave {
                tracing::info!(
                    "Browsers active: locked cache files will be safely skipped during scan"
                );
            }
        }

        let roots = self.get_allowlisted_roots(category);
        let mut candidates = Vec::new();

        for (root, desc, risk) in roots {
            if !root.exists() {
                continue;
            }

            // We never delete the root itself—only top-level child files/folders inside the root
            if let Ok(entries) = std::fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let path = entry.path();

                    // Apply Developer Shield deny-list check
                    let (is_prot, _) = is_path_protected(&path);
                    if is_prot {
                        continue;
                    }

                    // Check reparse point: symlinks and junctions are never traversed
                    let is_reparse = is_reparse_point(&path);
                    if is_reparse {
                        continue;
                    }

                    if let Ok(meta) = std::fs::symlink_metadata(&path) {
                        let is_dir = meta.is_dir();
                        let size = if is_dir {
                            get_dir_size_bounded(&path, 4)
                        } else {
                            meta.len()
                        };

                        if size > 0 {
                            candidates.push(CleanCandidate {
                                path: path.to_string_lossy().to_string(),
                                category,
                                size_bytes: size,
                                risk,
                                description: desc.to_string(),
                                is_dir,
                            });
                        }
                    }
                }
            }
        }

        Ok(candidates)
    }

    async fn delete_item(&self, path: &Path) -> PlatformResult<u64> {
        // Mandatory runtime defense: re-check deny list!
        let (is_prot, reason) = is_path_protected(path);
        if is_prot {
            return Err(PlatformError::ProtectedProcess(format!(
                "Developer Shield prevented deletion of protected path {:?}: {}",
                path, reason
            )));
        }

        if is_reparse_point(path) {
            return Err(PlatformError::AccessDenied);
        }

        if !path.exists() {
            return Ok(0);
        }

        let meta = match std::fs::symlink_metadata(path) {
            Ok(m) => m,
            Err(_) => return Ok(0),
        };

        let size = if meta.is_dir() {
            get_dir_size_bounded(path, 4)
        } else {
            meta.len()
        };

        // Attempt deletion
        let res = if meta.is_dir() {
            std::fs::remove_dir_all(path)
        } else {
            std::fs::remove_file(path)
        };

        match res {
            Ok(_) => Ok(size),
            Err(e) => {
                // A directory removal that fails after part of its tree was deleted must not be
                // reported as "nothing removed": surface it so the audit records it accurately.
                if meta.is_dir() && path.exists() {
                    tracing::warn!("Partial deletion of {:?}: {}", path, e);
                    return Err(PlatformError::PartialDeletion(format!(
                        "{}: {}",
                        path.display(),
                        e
                    )));
                }
                // Nothing was removed (in-use or locked file): skip gracefully
                tracing::warn!("Skipping in-use or locked path {:?}: {}", path, e);
                Ok(0)
            }
        }
    }

    async fn is_process_running(&self, exe_name: &str) -> PlatformResult<bool> {
        let mut sys = self.sys.lock();
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let running = sys
            .processes()
            .values()
            .any(|p| p.name().eq_ignore_ascii_case(exe_name));
        Ok(running)
    }
}

// ---------------------------------------------------------------------------
// Fake Implementation for Unit & Integration Testing
// ---------------------------------------------------------------------------

#[cfg(any(test, feature = "test-fakes"))]
pub struct FakeCleanerProbe {
    pub candidates: Mutex<Vec<CleanCandidate>>,
    pub deleted_paths: Mutex<Vec<PathBuf>>,
    pub inject_error: AtomicBool,
}

#[cfg(any(test, feature = "test-fakes"))]
impl FakeCleanerProbe {
    pub fn new() -> Self {
        let mock_candidates = vec![
            CleanCandidate {
                path: "C:\\Users\\dev\\AppData\\Local\\Temp\\luminex_test_dump.tmp".to_string(),
                category: CleanCategory::SystemJunk,
                size_bytes: 42 * 1024 * 1024,
                risk: RiskLevel::Safe,
                description: "Temporary crash dump".to_string(),
                is_dir: false,
            },
            CleanCandidate {
                path: "C:\\Users\\dev\\AppData\\Local\\Google\\Chrome\\User Data\\Default\\Cache\\data_0".to_string(),
                category: CleanCategory::BrowserCaches,
                size_bytes: 128 * 1024 * 1024,
                risk: RiskLevel::Safe,
                description: "Chrome cache".to_string(),
                is_dir: false,
            },
            CleanCandidate {
                path: "C:\\Users\\dev\\AppData\\Roaming\\npm-cache\\_cacache".to_string(),
                category: CleanCategory::DevCaches,
                size_bytes: 256 * 1024 * 1024,
                risk: RiskLevel::Moderate,
                description: "NPM tarball cache".to_string(),
                is_dir: true,
            },
        ];

        Self {
            candidates: Mutex::new(mock_candidates),
            deleted_paths: Mutex::new(Vec::new()),
            inject_error: AtomicBool::new(false),
        }
    }
}

#[cfg(any(test, feature = "test-fakes"))]
impl Default for FakeCleanerProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(any(test, feature = "test-fakes"))]
#[async_trait::async_trait]
impl CleanerProbe for FakeCleanerProbe {
    async fn scan_category(&self, category: CleanCategory) -> PlatformResult<Vec<CleanCandidate>> {
        if self.inject_error.load(Ordering::SeqCst) {
            return Err(PlatformError::AccessDenied);
        }
        let list = self.candidates.lock();
        Ok(list
            .iter()
            .filter(|c| c.category == category)
            .cloned()
            .collect())
    }

    async fn delete_item(&self, path: &Path) -> PlatformResult<u64> {
        if self.inject_error.load(Ordering::SeqCst) {
            return Err(PlatformError::AccessDenied);
        }

        // Test deny-list protection
        let (is_prot, reason) = is_path_protected(path);
        if is_prot {
            return Err(PlatformError::ProtectedProcess(format!(
                "Protected path: {}",
                reason
            )));
        }

        let mut list = self.candidates.lock();
        let path_str = path.to_string_lossy();
        let size = list
            .iter()
            .find(|c| c.path == path_str)
            .map(|c| c.size_bytes)
            .unwrap_or(1024);

        list.retain(|c| c.path != path_str);
        self.deleted_paths.lock().push(path.to_path_buf());
        Ok(size)
    }

    async fn is_process_running(&self, _exe_name: &str) -> PlatformResult<bool> {
        Ok(false)
    }
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_developer_shield_deny_list() {
        // Critical dev assets must be protected
        assert!(is_path_protected(Path::new("C:\\Projects\\repo\\.git\\HEAD")).0);
        assert!(is_path_protected(Path::new("C:\\Users\\hp\\.ssh\\id_rsa")).0);
        assert!(is_path_protected(Path::new("C:\\Users\\hp\\.aws\\credentials")).0);
        assert!(is_path_protected(Path::new("C:\\Users\\hp\\.azure\\tokens")).0);
        assert!(is_path_protected(Path::new("C:\\Projects\\app\\.env")).0);
        assert!(is_path_protected(Path::new("C:\\Projects\\app\\.env.production")).0);
        assert!(is_path_protected(Path::new("C:\\Android\\Sdk\\platforms")).0);
        assert!(is_path_protected(Path::new("C:\\Users\\hp\\.android\\avd\\Pixel.avd")).0);
        assert!(is_path_protected(Path::new("C:\\WSL\\ext4.vhdx")).0);
        assert!(is_path_protected(Path::new("C:\\Android\\gradle.properties")).0);
        assert!(is_path_protected(Path::new("C:\\Users\\hp\\.npmrc")).0);

        // Regular junk paths must NOT be protected
        assert!(!is_path_protected(Path::new("C:\\Users\\hp\\AppData\\Local\\Temp\\foo.tmp")).0);
        assert!(!is_path_protected(Path::new("C:\\Windows\\Temp\\bar.log")).0);
        assert!(!is_path_protected(Path::new("C:\\SWSetup\\SP12345")).0);
    }

    #[tokio::test]
    async fn test_fake_cleaner_probe_nominal() {
        let fake = FakeCleanerProbe::new();
        let junk = fake.scan_category(CleanCategory::SystemJunk).await;
        assert!(junk.is_ok());
        let items = junk.unwrap_or_default();
        assert_eq!(items.len(), 1);

        if let Some(first) = items.first() {
            let del_res = fake.delete_item(Path::new(&first.path)).await;
            assert!(del_res.is_ok());
            assert_eq!(fake.deleted_paths.lock().len(), 1);
        }
    }

    #[tokio::test]
    async fn test_cleaner_deny_list_rejection_at_runtime() {
        let fake = FakeCleanerProbe::new();
        let protected_path = Path::new("C:\\Projects\\MyAwesomeApp\\.env");

        let del_res = fake.delete_item(protected_path).await;
        assert!(matches!(del_res, Err(PlatformError::ProtectedProcess(_))));
        assert!(fake.deleted_paths.lock().is_empty());
    }

    #[test]
    fn export_bindings_cleancategory() {
        let _ = <CleanCategory as ts_rs::TS>::export_all();
    }

    #[test]
    fn export_bindings_risklevel() {
        let _ = <RiskLevel as ts_rs::TS>::export_all();
    }

    #[test]
    fn export_bindings_cleancandidate() {
        let _ = <CleanCandidate as ts_rs::TS>::export_all();
    }

    #[test]
    fn export_bindings_cleanpreviewresponse() {
        let _ = <CleanPreviewResponse as ts_rs::TS>::export_all();
    }

    #[test]
    fn export_bindings_cleanexecutionreport() {
        let _ = <CleanExecutionReport as ts_rs::TS>::export_all();
    }

    #[test]
    fn export_bindings_cleanerauditentry() {
        let _ = <CleanerAuditEntry as ts_rs::TS>::export_all();
    }
}

#[cfg(test)]
mod shield_regression_tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn claude_config_directory_is_shielded() {
        let (prot, reason) = is_path_protected(Path::new(r"C:\Users\dev\.claude\settings.json"));
        assert!(prot, "expected .claude to be protected");
        assert!(reason.contains("Claude"));
    }

    #[test]
    fn ordinary_cache_directory_is_not_shielded() {
        let (prot, _) = is_path_protected(Path::new(r"C:\Users\dev\AppData\Local\Temp\cache"));
        assert!(!prot);
    }
}
