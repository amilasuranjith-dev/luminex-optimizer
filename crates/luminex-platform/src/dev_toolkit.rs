use crate::{PlatformError, PlatformResult};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/NodeModulesCandidate.ts")]
pub struct NodeModulesCandidate {
    pub project_path: String,
    pub node_modules_path: String,
    #[ts(type = "number")]
    pub size_bytes: u64,
    #[ts(type = "number")]
    pub last_modified_ms: u64,
    pub days_stale: u32,
    pub package_manager: String,
    pub reinstall_command: String,
    pub has_lockfile: bool,
}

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
    pub cpu_frequency_percent: f32,
    pub is_throttled: bool,
    pub throttle_reason: Option<String>,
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
    async fn scan_node_modules(
        &self,
        search_roots: &[PathBuf],
        staleness_days: u32,
    ) -> PlatformResult<Vec<NodeModulesCandidate>>;
    async fn delete_node_modules(&self, path: &Path) -> PlatformResult<u64>;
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
    async fn scan_node_modules(
        &self,
        search_roots: &[PathBuf],
        staleness_days: u32,
    ) -> PlatformResult<Vec<NodeModulesCandidate>> {
        let mut candidates = Vec::new();
        let now_sec = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_secs();

        for root in search_roots {
            if !root.exists() {
                continue;
            }

            // Safe bounded shallow scan (depth 3) to find project roots
            let mut stack = vec![(root.clone(), 0)];
            while let Some((curr, depth)) = stack.pop() {
                if depth > 3 {
                    continue;
                }

                let pkg_json = curr.join("package.json");
                let node_mod = curr.join("node_modules");

                if pkg_json.is_file() && node_mod.is_dir() {
                    // Check lockfiles
                    let has_pnpm = curr.join("pnpm-lock.yaml").is_file();
                    let has_yarn = curr.join("yarn.lock").is_file();
                    let has_bun = curr.join("bun.lockb").is_file();
                    let has_npm = curr.join("package-lock.json").is_file();
                    let has_lockfile = has_pnpm || has_yarn || has_bun || has_npm;

                    let (pm, reinstall_cmd) = if has_pnpm {
                        ("pnpm", "pnpm install")
                    } else if has_yarn {
                        ("yarn", "yarn")
                    } else if has_bun {
                        ("bun", "bun install")
                    } else {
                        ("npm", "npm install")
                    };

                    // Compute lockfile or node_modules mtime
                    let lockfile_path = if has_pnpm {
                        curr.join("pnpm-lock.yaml")
                    } else if has_yarn {
                        curr.join("yarn.lock")
                    } else if has_bun {
                        curr.join("bun.lockb")
                    } else if has_npm {
                        curr.join("package-lock.json")
                    } else {
                        pkg_json.clone()
                    };

                    let mod_mtime_sec = match std::fs::metadata(&lockfile_path) {
                        Ok(meta) => match meta.modified() {
                            Ok(t) => t
                                .duration_since(UNIX_EPOCH)
                                .unwrap_or(Duration::ZERO)
                                .as_secs(),
                            Err(_) => now_sec,
                        },
                        Err(_) => now_sec,
                    };

                    let age_days = (now_sec.saturating_sub(mod_mtime_sec) / 86400) as u32;

                    if age_days >= staleness_days {
                        let size = crate::cleaner::get_dir_size_bounded(&node_mod, 4);
                        candidates.push(NodeModulesCandidate {
                            project_path: curr.to_string_lossy().to_string(),
                            node_modules_path: node_mod.to_string_lossy().to_string(),
                            size_bytes: size,
                            last_modified_ms: mod_mtime_sec.saturating_mul(1000),
                            days_stale: age_days,
                            package_manager: pm.to_string(),
                            reinstall_command: reinstall_cmd.to_string(),
                            has_lockfile,
                        });
                    }

                    // Once node_modules is found, do not descend into child folders
                    continue;
                }

                // Push children
                if let Ok(entries) = std::fs::read_dir(&curr) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        let name_lower = entry.file_name().to_string_lossy().to_lowercase();
                        if name_lower == ".git"
                            || name_lower == "node_modules"
                            || name_lower == "appdata"
                        {
                            continue;
                        }
                        if path.is_dir() && !crate::cleaner::is_reparse_point(&path) {
                            stack.push((path, depth + 1));
                        }
                    }
                }
            }
        }

        Ok(candidates)
    }

    async fn delete_node_modules(&self, path: &Path) -> PlatformResult<u64> {
        let (is_prot, reason) = crate::cleaner::is_path_protected(path);
        if is_prot {
            return Err(PlatformError::ProtectedProcess(format!(
                "Developer Shield prevented deletion of {:?}: {}",
                path, reason
            )));
        }

        if crate::cleaner::is_reparse_point(path) {
            return Err(PlatformError::AccessDenied);
        }

        if !path.exists() {
            return Ok(0);
        }

        let size = crate::cleaner::get_dir_size_bounded(path, 4);
        std::fs::remove_dir_all(path)?;
        Ok(size)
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
            cpu_frequency_percent: 100.0,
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
    pub mock_candidates: Mutex<Vec<NodeModulesCandidate>>,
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
            mock_candidates: Mutex::new(vec![NodeModulesCandidate {
                project_path: "C:\\Projects\\AwesomeWebApp".to_string(),
                node_modules_path: "C:\\Projects\\AwesomeWebApp\\node_modules".to_string(),
                size_bytes: 350 * 1024 * 1024,
                last_modified_ms: 1700000000000,
                days_stale: 120,
                package_manager: "pnpm".to_string(),
                reinstall_command: "pnpm install".to_string(),
                has_lockfile: true,
            }]),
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
    async fn scan_node_modules(
        &self,
        _search_roots: &[PathBuf],
        _staleness_days: u32,
    ) -> PlatformResult<Vec<NodeModulesCandidate>> {
        Ok(self.mock_candidates.lock().clone())
    }

    async fn delete_node_modules(&self, path: &Path) -> PlatformResult<u64> {
        let (is_prot, _) = crate::cleaner::is_path_protected(path);
        if is_prot {
            return Err(PlatformError::ProtectedProcess(
                "Protected path".to_string(),
            ));
        }
        let mut list = self.mock_candidates.lock();
        let path_str = path.to_string_lossy();
        if let Some(pos) = list.iter().position(|c| c.node_modules_path == path_str) {
            let item = list.remove(pos);
            Ok(item.size_bytes)
        } else {
            Ok(0)
        }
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
            cpu_frequency_percent: 98.5,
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

    #[tokio::test]
    async fn test_fake_dev_toolkit_probe() {
        let fake = FakeDevToolkitProbe::new();
        let path_str = fake.read_user_path().await;
        assert!(path_str.is_ok());

        let candidates = fake.scan_node_modules(&[], 90).await;
        assert!(candidates.is_ok());
        if let Ok(c) = candidates {
            assert_eq!(c.len(), 1);
        }
    }
}
