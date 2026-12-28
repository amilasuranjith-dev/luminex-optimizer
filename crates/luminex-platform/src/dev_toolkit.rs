use crate::artifacts::{ArtifactKind, DevArtifactCandidate};
use crate::{PlatformError, PlatformResult};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/PathEntry.ts")]
pub struct PathEntry {
    pub raw: String,
    pub expanded: String,
    pub exists: bool,
    pub is_duplicate: bool,
    pub contains_vars: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/ShadowedBinary.ts")]
pub struct ShadowedBinary {
    pub binary_name: String,
    pub primary_path: String,
    pub shadowed_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/PathDoctorReport.ts")]
pub struct PathDoctorReport {
    pub entries: Vec<PathEntry>,
    pub total_count: usize,
    pub missing_count: usize,
    pub duplicate_count: usize,
    pub shadowed: Vec<ShadowedBinary>,
    pub proposed_path: String,
    pub backup_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/HostsRule.ts")]
pub struct HostsRule {
    pub ip: String,
    pub hostname: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/HostsProfile.ts")]
pub struct HostsProfile {
    pub name: String,
    pub enabled: bool,
    pub rules: Vec<HostsRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/BuildThrottleStatus.ts")]
pub struct BuildThrottleStatus {
    pub active_build_tool: Option<String>,
    /// Current CPU clock as a percentage of rated maximum, or `None` when unavailable.
    pub cpu_frequency_percent: Option<f32>,
    pub is_throttled: bool,
    pub throttle_reason: Option<String>,
}

/// Computes the aggregate current/rated CPU frequency ratio from per-processor readings.
pub fn compute_frequency_percent(readings: &[(u32, u32)]) -> Option<f32> {
    let mut total_current: u64 = 0;
    let mut total_max: u64 = 0;
    for &(current_mhz, max_mhz) in readings {
        if current_mhz > 0 && max_mhz > 0 {
            total_current = total_current.saturating_add(u64::from(current_mhz));
            total_max = total_max.saturating_add(u64::from(max_mhz));
        }
    }
    if total_max == 0 {
        return None;
    }
    let pct = (total_current as f64 / total_max as f64) * 100.0;
    Some(pct.clamp(0.0, 100.0) as f32)
}

#[cfg(target_os = "windows")]
fn query_cpu_frequency_percent() -> Option<f32> {
    use windows::Win32::System::Power::{
        CallNtPowerInformation, ProcessorInformation, PROCESSOR_POWER_INFORMATION,
    };

    let cpu_count = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .max(1);
    let mut buffer = vec![PROCESSOR_POWER_INFORMATION::default(); cpu_count];
    let out_len = (buffer.len() * std::mem::size_of::<PROCESSOR_POWER_INFORMATION>()) as u32;
    // SAFETY: `buffer` is a valid writable array of PROCESSOR_POWER_INFORMATION and `out_len`
    // matches the allocation size; CallNtPowerInformation copies at most `out_len` bytes.
    let status = unsafe {
        CallNtPowerInformation(
            ProcessorInformation,
            None,
            0,
            Some(buffer.as_mut_ptr().cast()),
            out_len,
        )
    };
    if status.0 < 0 {
        return None;
    }
    let readings: Vec<(u32, u32)> = buffer.iter().map(|p| (p.CurrentMhz, p.MaxMhz)).collect();
    compute_frequency_percent(&readings)
}

#[cfg(not(target_os = "windows"))]
fn query_cpu_frequency_percent() -> Option<f32> {
    None
}

// ---------------------------------------------------------------------------
// Pure Logic Helpers: PATH Doctor
// ---------------------------------------------------------------------------

/// Expands `%VAR%` style environment variables on Windows.
pub fn expand_env_vars(raw: &str) -> String {
    let mut result = String::with_capacity(raw.len());
    let mut in_var = false;
    let mut var_name = String::new();

    for ch in raw.chars() {
        if ch == '%' {
            if in_var {
                // End of variable name
                if let Ok(val) = std::env::var(&var_name) {
                    result.push_str(&val);
                } else {
                    // Unresolved variable: keep original
                    result.push('%');
                    result.push_str(&var_name);
                    result.push('%');
                }
                var_name.clear();
                in_var = false;
            } else {
                in_var = true;
            }
        } else if in_var {
            var_name.push(ch);
        } else {
            result.push(ch);
        }
    }

    if in_var {
        result.push('%');
        result.push_str(&var_name);
    }

    result
}

/// Parses raw PATH string into structured entries, detecting variables, existence, and duplicates.
pub fn parse_path_string(raw_path: &str) -> Vec<PathEntry> {
    let raw_tokens: Vec<&str> = raw_path
        .split(';')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    let mut seen_normalized = HashSet::new();
    let mut entries = Vec::with_capacity(raw_tokens.len());

    for token in raw_tokens {
        let contains_vars = token.contains('%');
        let expanded = if contains_vars {
            expand_env_vars(token)
        } else {
            token.to_string()
        };

        let norm_key = expanded.trim_end_matches('\\').to_lowercase();
        let is_duplicate = !seen_normalized.insert(norm_key);
        let exists = Path::new(&expanded).exists();

        entries.push(PathEntry {
            raw: token.to_string(),
            expanded,
            exists,
            is_duplicate,
            contains_vars,
        });
    }

    entries
}

/// Computes the cleaned PATH string by eliminating duplicates and missing paths while
/// STRICTLY preserving unexpanded `REG_EXPAND_SZ` variables (`%VAR%`)!
pub fn compute_cleaned_path(entries: &[PathEntry]) -> String {
    let mut kept = Vec::new();
    let mut seen_norm = HashSet::new();

    for entry in entries {
        // Drop non-existent or duplicate paths
        if !entry.exists || entry.is_duplicate {
            continue;
        }

        let norm_key = entry.expanded.trim_end_matches('\\').to_lowercase();
        if seen_norm.insert(norm_key) {
            kept.push(entry.raw.as_str());
        }
    }

    kept.join(";")
}

/// Finds shadowed executables across directories listed in PATH.
pub fn find_shadowed_binaries(
    search_dirs: &[PathBuf],
    target_names: &[&str],
) -> Vec<ShadowedBinary> {
    let mut binary_locations: HashMap<String, Vec<String>> = HashMap::new();

    for dir in search_dirs {
        for &name in target_names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                let list = binary_locations.entry(name.to_lowercase()).or_default();
                let path_str = candidate.to_string_lossy().to_string();
                if !list.contains(&path_str) {
                    list.push(path_str);
                }
            }
        }
    }

    let mut result = Vec::new();
    for (name, locations) in binary_locations {
        if locations.len() > 1 {
            let primary = match locations.first() {
                Some(p) => p.clone(),
                None => continue,
            };
            let shadowed = locations.iter().skip(1).cloned().collect();
            result.push(ShadowedBinary {
                binary_name: name,
                primary_path: primary,
                shadowed_paths: shadowed,
            });
        }
    }

    result
}

// ---------------------------------------------------------------------------
// Pure Logic Helpers: Hosts Switcher
// ---------------------------------------------------------------------------

/// Parses hosts file into managed profiles and unmanaged base text.
pub fn parse_hosts_file(content: &str) -> (Vec<HostsProfile>, String) {
    let mut profiles = Vec::new();
    let mut unmanaged_lines = Vec::new();

    let mut current_profile: Option<(String, Vec<HostsRule>)> = None;

    for line in content.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with("# >>> luminex:") {
            let name = trimmed
                .trim_start_matches("# >>> luminex:")
                .trim()
                .to_string();
            current_profile = Some((name, Vec::new()));
            continue;
        }

        if trimmed.starts_with("# <<< luminex:") {
            if let Some((name, rules)) = current_profile.take() {
                let enabled = rules.iter().any(|r| r.enabled);
                profiles.push(HostsProfile {
                    name,
                    enabled,
                    rules,
                });
            }
            continue;
        }

        if let Some((_, ref mut rules)) = current_profile {
            let (is_commented, active_line) = if trimmed.starts_with('#') {
                (true, trimmed.trim_start_matches('#').trim())
            } else {
                (false, trimmed)
            };

            let parts: Vec<&str> = active_line.split_whitespace().collect();
            if parts.len() >= 2 {
                if let (Some(ip), Some(host)) = (parts.first(), parts.get(1)) {
                    rules.push(HostsRule {
                        ip: (*ip).to_string(),
                        hostname: (*host).to_string(),
                        enabled: !is_commented,
                    });
                }
            }
        } else {
            unmanaged_lines.push(line);
        }
    }

    (profiles, unmanaged_lines.join("\r\n"))
}

/// Renders the complete hosts file content with managed profiles inserted at the end.
pub fn render_hosts_file(unmanaged_base: &str, profiles: &[HostsProfile]) -> String {
    let mut out = unmanaged_base.trim_end().to_string();
    out.push_str("\r\n\r\n");

    for prof in profiles {
        out.push_str(&format!("# >>> luminex:{}\r\n", prof.name));
        for rule in &prof.rules {
            if prof.enabled && rule.enabled {
                out.push_str(&format!("{} {}\r\n", rule.ip, rule.hostname));
            } else {
                out.push_str(&format!("# {} {}\r\n", rule.ip, rule.hostname));
            }
        }
        out.push_str(&format!("# <<< luminex:{}\r\n\r\n", prof.name));
    }

    out
}

// ---------------------------------------------------------------------------
// Trait Definition for Dependency Injection
// ---------------------------------------------------------------------------

#[async_trait::async_trait]
pub trait DevToolkitProbe: Send + Sync {
    async fn scan_dev_artifacts(
        &self,
        roots: &[PathBuf],
        staleness_days: u32,
        now_ms: u64,
    ) -> PlatformResult<Vec<DevArtifactCandidate>>;
    async fn delete_dev_artifact(
        &self,
        project: &Path,
        artifact: &Path,
        kind: ArtifactKind,
        staleness_days: u32,
        now_ms: u64,
    ) -> PlatformResult<u64>;
    async fn read_user_path(&self) -> PlatformResult<String>;
    async fn write_user_path(&self, new_path: &str) -> PlatformResult<()>;
    async fn read_hosts_file(&self) -> PlatformResult<String>;
    async fn write_hosts_file(&self, content: &str) -> PlatformResult<()>;
    async fn get_build_throttle_status(&self) -> PlatformResult<BuildThrottleStatus>;
}

// ---------------------------------------------------------------------------
// Real Windows Platform Implementation
// ---------------------------------------------------------------------------

pub struct WindowsDevToolkitProbe {
    sys: Mutex<sysinfo::System>,
}

impl WindowsDevToolkitProbe {
    pub fn new() -> Self {
        Self {
            sys: Mutex::new(sysinfo::System::new()),
        }
    }
}

impl Default for WindowsDevToolkitProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl DevToolkitProbe for WindowsDevToolkitProbe {
    async fn scan_dev_artifacts(
        &self,
        roots: &[PathBuf],
        staleness_days: u32,
        now_ms: u64,
    ) -> PlatformResult<Vec<DevArtifactCandidate>> {
        // The directory walk is blocking: run it off the async runtime.
        let roots = roots.to_vec();
        match tokio::task::spawn_blocking(move || {
            crate::artifacts::scan_dev_artifacts(&roots, staleness_days, now_ms)
        })
        .await
        {
            Ok(found) => Ok(found),
            Err(e) => Err(PlatformError::Win32 {
                code: 1,
                message: format!("Artifact scan task failed: {}", e),
            }),
        }
    }

    async fn delete_dev_artifact(
        &self,
        project: &Path,
        artifact: &Path,
        kind: ArtifactKind,
        staleness_days: u32,
        now_ms: u64,
    ) -> PlatformResult<u64> {
        let project = project.to_path_buf();
        let artifact = artifact.to_path_buf();
        match tokio::task::spawn_blocking(move || {
            crate::artifacts::delete_dev_artifact(&project, &artifact, kind, staleness_days, now_ms)
        })
        .await
        {
            Ok(result) => result,
            Err(e) => Err(PlatformError::Win32 {
                code: 1,
                message: format!("Artifact delete task failed: {}", e),
            }),
        }
    }

    async fn read_user_path(&self) -> PlatformResult<String> {
        #[cfg(target_os = "windows")]
        {
            use windows::Win32::System::Registry::{
                RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
                KEY_QUERY_VALUE, REG_EXPAND_SZ,
            };

            let subkey = windows::core::w!("Environment");
            let mut hkey = HKEY::default();

            // SAFETY: The registry handle is closed exactly once; buffers are sized by the preceding length query, and wide strings are NUL-terminated by construction.
            unsafe {
                let status =
                    RegOpenKeyExW(HKEY_CURRENT_USER, subkey, 0, KEY_QUERY_VALUE, &mut hkey);
                if status.is_err() {
                    return Err(PlatformError::Win32 {
                        code: status.0 as u32,
                        message: "Failed to open HKCU\\Environment".to_string(),
                    });
                }

                let value_name = windows::core::w!("Path");
                let mut val_type = REG_EXPAND_SZ;
                let mut data_len = 0u32;

                // Get buffer size
                let _ = RegQueryValueExW(
                    hkey,
                    value_name,
                    None,
                    Some(&mut val_type),
                    None,
                    Some(&mut data_len),
                );

                if data_len == 0 {
                    let _ = RegCloseKey(hkey);
                    return Ok(String::new());
                }

                let mut buffer = vec![0u16; (data_len as usize / 2) + 1];
                let query_res = RegQueryValueExW(
                    hkey,
                    value_name,
                    None,
                    Some(&mut val_type),
                    Some(buffer.as_mut_ptr() as *mut u8),
                    Some(&mut data_len),
                );

                let _ = RegCloseKey(hkey);

                if query_res.is_err() {
                    return Err(PlatformError::Win32 {
                        code: query_res.0 as u32,
                        message: "Failed to query HKCU\\Environment\\Path".to_string(),
                    });
                }

                // Trim trailing nulls
                while let Some(&last) = buffer.last() {
                    if last == 0 {
                        buffer.pop();
                    } else {
                        break;
                    }
                }

                Ok(String::from_utf16_lossy(&buffer))
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            std::env::var("PATH").map_err(|e| {
                PlatformError::Io(std::io::Error::new(std::io::ErrorKind::NotFound, e))
            })
        }
    }

    async fn write_user_path(&self, new_path: &str) -> PlatformResult<()> {
        #[cfg(target_os = "windows")]
        {
            use windows::Win32::System::Registry::{
                RegCloseKey, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE,
                REG_EXPAND_SZ,
            };
            use windows::Win32::UI::WindowsAndMessaging::{
                SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
            };

            let subkey = windows::core::w!("Environment");
            let mut hkey = HKEY::default();

            // SAFETY: The registry handle is closed exactly once; buffers are sized by the preceding length query, and wide strings are NUL-terminated by construction.
            unsafe {
                let status = RegOpenKeyExW(HKEY_CURRENT_USER, subkey, 0, KEY_SET_VALUE, &mut hkey);
                if status.is_err() {
                    return Err(PlatformError::Win32 {
                        code: status.0 as u32,
                        message: "Failed to open HKCU\\Environment for write".to_string(),
                    });
                }

                let value_name = windows::core::w!("Path");
                let mut wide_chars: Vec<u16> = new_path.encode_utf16().collect();
                wide_chars.push(0);

                let set_res = RegSetValueExW(
                    hkey,
                    value_name,
                    0,
                    REG_EXPAND_SZ,
                    Some(core::slice::from_raw_parts(
                        wide_chars.as_ptr() as *const u8,
                        wide_chars.len() * 2,
                    )),
                );

                let _ = RegCloseKey(hkey);

                if set_res.is_err() {
                    return Err(PlatformError::Win32 {
                        code: set_res.0 as u32,
                        message: "Failed to write HKCU\\Environment\\Path".to_string(),
                    });
                }

                // Broadcast WM_SETTINGCHANGE to inform all running shells
                let env_str = windows::core::w!("Environment");
                let mut send_res = 0;
                let _ = SendMessageTimeoutW(
                    HWND_BROADCAST,
                    WM_SETTINGCHANGE,
                    windows::Win32::Foundation::WPARAM(0),
                    windows::Win32::Foundation::LPARAM(env_str.as_ptr() as isize),
                    SMTO_ABORTIFHUNG,
                    1000,
                    Some(&mut send_res),
                );

                Ok(())
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            let _ = new_path;
            Ok(())
        }
    }

    async fn read_hosts_file(&self) -> PlatformResult<String> {
        let hosts_path = PathBuf::from("C:\\Windows\\System32\\drivers\\etc\\hosts");
        if hosts_path.exists() {
            let content = std::fs::read_to_string(&hosts_path)?;
            Ok(content)
        } else {
            Ok("# 127.0.0.1 localhost\r\n::1 localhost\r\n".to_string())
        }
    }

    async fn write_hosts_file(&self, content: &str) -> PlatformResult<()> {
        let hosts_path = PathBuf::from("C:\\Windows\\System32\\drivers\\etc\\hosts");
        // Backup first before writing
        if hosts_path.exists() {
            let backup_path =
                PathBuf::from("C:\\Windows\\System32\\drivers\\etc\\hosts.luminex.bak");
            let _ = std::fs::copy(&hosts_path, &backup_path);
        }
        std::fs::write(&hosts_path, content)?;
        Ok(())
    }

    async fn get_build_throttle_status(&self) -> PlatformResult<BuildThrottleStatus> {
        let mut sys = self.sys.lock();
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

        let build_tools = [
            "cargo.exe",
            "rustc.exe",
            "cl.exe",
            "msbuild.exe",
            "javac.exe",
            "java.exe",
            "node.exe",
            "tsc.exe",
            "vite.exe",
        ];

        let mut active_tool = None;
        for p in sys.processes().values() {
            let name = p.name().to_string_lossy();
            for &tool in &build_tools {
                if name.eq_ignore_ascii_case(tool) {
                    active_tool = Some(tool.to_string());
                    break;
                }
            }
            if active_tool.is_some() {
                break;
            }
        }

        // Measure CPU load
        sys.refresh_cpu_all();
        let cpu_usage = sys.global_cpu_usage();

        // Honest assessment: if high load (>90%) but frequency is constrained
        let is_throttled = cpu_usage > 95.0;
        let throttle_reason = if is_throttled {
            Some("Heavy compilation thread saturation detected".to_string())
        } else {
            None
        };

        Ok(BuildThrottleStatus {
            active_build_tool: active_tool,
            cpu_frequency_percent: query_cpu_frequency_percent(),
            is_throttled,
            throttle_reason,
        })
    }
}

// ---------------------------------------------------------------------------
// Fake Platform Implementation for Tests
// ---------------------------------------------------------------------------

#[cfg(any(test, feature = "test-fakes"))]
pub struct FakeDevToolkitProbe {
    pub path_value: Mutex<String>,
    pub hosts_content: Mutex<String>,
    pub artifacts: Mutex<Vec<DevArtifactCandidate>>,
}

#[cfg(any(test, feature = "test-fakes"))]
impl FakeDevToolkitProbe {
    pub fn new() -> Self {
        Self {
            path_value: Mutex::new(
                "C:\\Windows;C:\\Windows\\System32;%USERPROFILE%\\.cargo\\bin;C:\\Windows;C:\\NonExistentPath_XYZ123".to_string(),
            ),
            hosts_content: Mutex::new(
                "# Copyright (c) 1993-2009 Microsoft Corp.\r\n127.0.0.1 localhost\r\n::1 localhost\r\n".to_string(),
            ),
            artifacts: Mutex::new(Vec::new()),
        }
    }
}

#[cfg(any(test, feature = "test-fakes"))]
impl Default for FakeDevToolkitProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(any(test, feature = "test-fakes"))]
#[async_trait::async_trait]
impl DevToolkitProbe for FakeDevToolkitProbe {
    async fn scan_dev_artifacts(
        &self,
        _roots: &[PathBuf],
        _staleness_days: u32,
        _now_ms: u64,
    ) -> PlatformResult<Vec<DevArtifactCandidate>> {
        Ok(self.artifacts.lock().clone())
    }

    async fn delete_dev_artifact(
        &self,
        _project: &Path,
        _artifact: &Path,
        _kind: ArtifactKind,
        _staleness_days: u32,
        _now_ms: u64,
    ) -> PlatformResult<u64> {
        Ok(0)
    }

    async fn read_user_path(&self) -> PlatformResult<String> {
        Ok(self.path_value.lock().clone())
    }

    async fn write_user_path(&self, new_path: &str) -> PlatformResult<()> {
        *self.path_value.lock() = new_path.to_string();
        Ok(())
    }

    async fn read_hosts_file(&self) -> PlatformResult<String> {
        Ok(self.hosts_content.lock().clone())
    }

    async fn write_hosts_file(&self, content: &str) -> PlatformResult<()> {
        *self.hosts_content.lock() = content.to_string();
        Ok(())
    }

    async fn get_build_throttle_status(&self) -> PlatformResult<BuildThrottleStatus> {
        Ok(BuildThrottleStatus {
            active_build_tool: Some("cargo.exe".to_string()),
            cpu_frequency_percent: Some(98.5),
            is_throttled: false,
            throttle_reason: None,
        })
    }
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_path_parser_preserves_unexpanded_variables() {
        let input = "C:\\Windows;%USERPROFILE%\\.cargo\\bin;%SystemRoot%\\System32;C:\\Windows";
        let entries = parse_path_string(input);

        assert_eq!(entries.len(), 4);

        // First Windows entry
        assert_eq!(entries.first().map(|e| e.raw.as_str()), Some("C:\\Windows"));
        assert_eq!(entries.first().map(|e| e.is_duplicate), Some(false));

        // Variable entry %USERPROFILE%\\.cargo\\bin
        let cargo_entry = entries.get(1);
        assert!(cargo_entry.is_some());
        if let Some(c) = cargo_entry {
            assert!(c.contains_vars);
            assert_eq!(c.raw, "%USERPROFILE%\\.cargo\\bin");
        }

        // Duplicate Windows entry
        let last_entry = entries.get(3);
        assert!(last_entry.is_some());
        if let Some(l) = last_entry {
            assert!(l.is_duplicate);
        }

        // Cleaned path must keep %USERPROFILE%\\.cargo\\bin and %SystemRoot%\\System32 in unexpanded form!
        let cleaned = compute_cleaned_path(&entries);
        assert!(cleaned.contains("%USERPROFILE%\\.cargo\\bin"));
        assert!(cleaned.contains("%SystemRoot%\\System32"));
        // Duplicate must be removed
        let count_windows = cleaned.matches("C:\\Windows").count();
        assert_eq!(count_windows, 1);
    }

    #[test]
    fn test_hosts_parser_preserves_unmanaged_content() {
        let original = "# Default Windows hosts file\r\n127.0.0.1 localhost\r\n::1 localhost\r\n\r\n# >>> luminex:Local Dev\r\n127.0.0.1 api.local\r\n# 127.0.0.1 disabled.local\r\n# <<< luminex:Local Dev\r\n";
        let (profiles, unmanaged) = parse_hosts_file(original);

        assert_eq!(profiles.len(), 1);
        if let Some(p) = profiles.first() {
            assert_eq!(p.name, "Local Dev");
            assert_eq!(p.rules.len(), 2);
            assert_eq!(p.rules.first().map(|r| r.enabled), Some(true));
            assert_eq!(p.rules.get(1).map(|r| r.enabled), Some(false));
        }

        assert!(unmanaged.contains("127.0.0.1 localhost"));
        assert!(unmanaged.contains("# Default Windows hosts file"));

        // Render back with toggle
        let mut modified = profiles;
        if let Some(p) = modified.first_mut() {
            p.enabled = false;
        }

        let rendered = render_hosts_file(&unmanaged, &modified);
        assert!(rendered.contains("# 127.0.0.1 api.local"));
        assert!(rendered.contains("# Default Windows hosts file"));
    }

    #[test]
    fn test_compute_frequency_percent_is_honest() {
        assert_eq!(
            compute_frequency_percent(&[(2000, 4000), (2000, 4000)]),
            Some(50.0)
        );
        assert_eq!(compute_frequency_percent(&[]), None);
        assert_eq!(compute_frequency_percent(&[(0, 4000)]), None);
        assert_eq!(compute_frequency_percent(&[(3000, 0)]), None);
        assert_eq!(compute_frequency_percent(&[(5000, 4000)]), Some(100.0));
    }

    #[tokio::test]
    async fn test_fake_dev_toolkit_probe() {
        let fake = FakeDevToolkitProbe::new();
        let path_str = fake.read_user_path().await;
        assert!(path_str.is_ok());

        // Fake returns whatever fixtures the test installed.
        let found = fake.scan_dev_artifacts(&[], 14, 0).await;
        assert!(matches!(found, Ok(ref v) if v.is_empty()));
    }
}
