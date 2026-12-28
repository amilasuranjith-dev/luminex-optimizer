use crate::{PlatformError, PlatformResult};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
#[cfg(any(test, feature = "test-fakes"))]
use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr};
#[cfg(any(test, feature = "test-fakes"))]
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/SocketProtocol.ts")]
pub enum SocketProtocol {
    Tcp,
    Udp,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/SocketEntry.ts")]
pub struct SocketEntry {
    pub protocol: SocketProtocol,
    pub local_addr: String,
    pub local_port: u16,
    pub remote_addr: String,
    pub remote_port: u16,
    pub state: String,
    pub pid: u32,
    pub process_name: String,
    #[ts(type = "number")]
    pub memory_bytes: u64,
    pub is_system: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/ProcessDetails.ts")]
pub struct ProcessDetails {
    pub pid: u32,
    pub name: String,
    pub path: String,
    pub command_line: String,
    #[ts(type = "number")]
    pub memory_bytes: u64,
    #[ts(type = "number")]
    pub create_time_ms: u64,
    pub is_system: bool,
    pub is_protected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/KillPreviewResponse.ts")]
pub struct KillPreviewResponse {
    pub plan_id: String,
    pub pid: u32,
    pub name: String,
    pub path: String,
    pub command_line: String,
    #[ts(type = "number")]
    pub memory_bytes: u64,
    pub ports: Vec<u16>,
    pub is_system: bool,
    pub is_protected: bool,
    pub warning: Option<String>,
    #[ts(type = "number")]
    pub expires_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/KillExecutionResult.ts")]
pub struct KillExecutionResult {
    pub success: bool,
    pub pid: u32,
    pub message: String,
}

const SENSITIVE_FLAGS: &[&str] = &[
    "--auth-token",
    "--token",
    "--api-key",
    "--apikey",
    "--secret",
    "--password",
    "--passwd",
    "--pass",
    "--access-token",
    "--refresh-token",
    "--private-key",
    "--auth",
    "-p",
];

const SENSITIVE_KEY_FRAGMENTS: &[&str] = &[
    "TOKEN",
    "SECRET",
    "PASSWORD",
    "PASSWD",
    "API_KEY",
    "APIKEY",
    "AUTH",
    "CREDENTIAL",
    "PRIVATE_KEY",
];

const WELL_KNOWN_SECRET_PREFIXES: &[&str] = &["sk-", "AIza", "ghp_", "gho_", "xoxb-", "AKIA"];

fn split_wrapping_quotes(token: &str) -> (&str, &str, &str) {
    let bytes = token.as_bytes();
    let starts_quote = matches!(bytes.first(), Some(&b'"') | Some(&b'\''));
    let ends_quote = matches!(bytes.last(), Some(&b'"') | Some(&b'\''));
    let start = if starts_quote { 1usize } else { 0usize };
    let end = if ends_quote {
        token.len().saturating_sub(1)
    } else {
        token.len()
    };
    if start > end {
        return ("", token, "");
    }
    (
        token.get(..start).unwrap_or(""),
        token.get(start..end).unwrap_or(token),
        token.get(end..).unwrap_or(""),
    )
}

fn mask_token(token: &str) -> String {
    let (prefix, _, suffix) = split_wrapping_quotes(token);
    format!("{}[REDACTED]{}", prefix, suffix)
}

fn is_sensitive_flag(core_lower: &str) -> bool {
    SENSITIVE_FLAGS.contains(&core_lower)
}

fn is_sensitive_key(key: &str) -> bool {
    let lower = key.to_lowercase();
    if is_sensitive_flag(&lower) {
        return true;
    }
    if key.starts_with('-') {
        return [
            "-token",
            "-secret",
            "-password",
            "-passwd",
            "-api-key",
            "-apikey",
            "-auth-token",
            "-access-token",
            "-refresh-token",
            "-private-key",
        ]
        .iter()
        .any(|suffix| lower.ends_with(suffix));
    }
    let upper = key.to_uppercase();
    SENSITIVE_KEY_FRAGMENTS
        .iter()
        .any(|fragment| upper.contains(fragment))
}

fn is_well_known_secret(core: &str) -> bool {
    WELL_KNOWN_SECRET_PREFIXES
        .iter()
        .any(|prefix| core.starts_with(prefix))
}

fn redact_url_credentials(token: &str) -> String {
    let Some(scheme_sep) = token.find("://") else {
        return token.to_string();
    };
    let after_scheme = scheme_sep + 3;
    let rest = token.get(after_scheme..).unwrap_or("");
    let Some(at_pos) = rest.find('@') else {
        return token.to_string();
    };
    let credentials = rest.get(..at_pos).unwrap_or("");
    // Credentials cannot contain a path separator; an '@' later in a path is not userinfo.
    if credentials.is_empty() || credentials.contains('/') {
        return token.to_string();
    }
    let prefix = token.get(..after_scheme).unwrap_or("");
    let suffix = rest.get(at_pos..).unwrap_or("");
    format!("{}[REDACTED]{}", prefix, suffix)
}

fn redact_value(value: &str) -> String {
    let url_redacted = redact_url_credentials(value);
    if url_redacted != value {
        return url_redacted;
    }
    let (prefix, core, suffix) = split_wrapping_quotes(value);
    if is_well_known_secret(core) {
        return format!("{}[REDACTED]{}", prefix, suffix);
    }
    value.to_string()
}

/// Redacts sensitive arguments (passwords, tokens, keys, URL credentials) from a command line.
pub fn redact_command_line(cmd: &str) -> String {
    let parts: Vec<&str> = cmd.split_whitespace().collect();
    let mut sanitized = Vec::with_capacity(parts.len());
    let mut mask_next = false;
    let mut expect_auth_value = false;

    for part in parts {
        if mask_next {
            sanitized.push(mask_token(part));
            mask_next = false;
            continue;
        }

        let (prefix, core, suffix) = split_wrapping_quotes(part);
        let core_lower = core.to_lowercase();

        if expect_auth_value {
            expect_auth_value = false;
            if core_lower == "bearer" || core_lower == "basic" {
                sanitized.push(part.to_string());
                mask_next = true;
            } else {
                sanitized.push(mask_token(part));
            }
            continue;
        }

        // Standalone `Bearer <tok>` / `Basic <tok>`.
        if core_lower == "bearer" || core_lower == "basic" {
            sanitized.push(part.to_string());
            mask_next = true;
            continue;
        }

        // `Authorization:` / `Authorization: Bearer` / `Authorization: Basic` / inline value.
        if core_lower == "authorization" || core_lower == "authorization:" {
            sanitized.push(part.to_string());
            expect_auth_value = true;
            continue;
        }
        if core_lower.starts_with("authorization:") {
            let after_colon = core.get("authorization:".len()..).unwrap_or("");
            if after_colon.is_empty() {
                sanitized.push(part.to_string());
                expect_auth_value = true;
            } else if after_colon.eq_ignore_ascii_case("bearer")
                || after_colon.eq_ignore_ascii_case("basic")
            {
                sanitized.push(part.to_string());
                mask_next = true;
            } else {
                sanitized.push(format!("{}authorization:[REDACTED]{}", prefix, suffix));
            }
            continue;
        }

        // `key=value` style flags and environment variables.
        if let Some((key, value)) = core.split_once('=') {
            if is_sensitive_key(key) {
                sanitized.push(format!("{}{}=[REDACTED]{}", prefix, key, suffix));
            } else {
                let redacted = redact_value(value);
                if redacted != value {
                    sanitized.push(format!("{}{}={}{}", prefix, key, redacted, suffix));
                } else {
                    sanitized.push(part.to_string());
                }
            }
            continue;
        }

        // Flag followed by a space-separated value.
        if core.starts_with('-') && is_sensitive_key(&core_lower) {
            sanitized.push(part.to_string());
            mask_next = true;
            continue;
        }

        // URL embedded credentials (`scheme://user:pass@host`).
        let url_redacted = redact_url_credentials(part);
        if url_redacted != part {
            sanitized.push(url_redacted);
            continue;
        }

        // Well-known API key prefixes (`sk-...`, `AIza...`, `ghp_...`, ...).
        if is_well_known_secret(core) {
            sanitized.push(mask_token(part));
            continue;
        }

        sanitized.push(part.to_string());
    }

    sanitized.join(" ")
}

/// Verifies that the live creation time of a PID matches the creation time captured at preview.
///
/// Fails closed: if either value is unknown (`0`), the identity cannot be proven and the action
/// is refused, so a PID that was reused or unreadable is never acted upon (F-04).
pub fn verify_pid_identity(
    expected_create_time_ms: u64,
    actual_create_time_ms: u64,
) -> Result<(), PlatformError> {
    if expected_create_time_ms == 0 || actual_create_time_ms == 0 {
        return Err(PlatformError::IdentityUnverified);
    }
    if actual_create_time_ms.abs_diff(expected_create_time_ms) > 100 {
        return Err(PlatformError::PidReused);
    }
    Ok(())
}

/// A direct child captured for tree termination, with its identity snapshot.
#[cfg(target_os = "windows")]
struct ChildTarget {
    pid: u32,
    create_time_ms: u64,
}

/// Collects direct children of `parent_pid` that are not protected and whose identity is known.
/// Returns true only when `child_create_time_ms` is known (`> 0`) and not older than the parent,
/// preventing a reused parent PID from matching an unrelated older process (A-12).
pub fn is_valid_child_process(parent_create_time_ms: u64, child_create_time_ms: u64) -> bool {
    parent_create_time_ms > 0
        && child_create_time_ms > 0
        && child_create_time_ms >= parent_create_time_ms
}

#[cfg(target_os = "windows")]
fn collect_child_targets(
    parent_pid: u32,
    parent_create_time_ms: u64,
) -> PlatformResult<Vec<ChildTarget>> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    // SAFETY: CreateToolhelp32Snapshot takes plain flag values and returns an owned snapshot
    // handle or an error. The handle is closed exactly once below.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }.map_err(|e| {
        PlatformError::Win32 {
            code: e.code().0 as u32,
            message: format!("Failed to create toolhelp snapshot: {}", e),
        }
    })?;

    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut candidates: Vec<(u32, String)> = Vec::new();
    // SAFETY: snapshot is a valid handle and dwSize is set to size_of::<PROCESSENTRY32W>() as the
    // API requires; entry is a valid &mut for each call.
    if unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok() {
        loop {
            if entry.th32ParentProcessID == parent_pid {
                // szExeFile is NUL-terminated UTF-16; iterate without indexing.
                let wide: Vec<u16> = entry
                    .szExeFile
                    .iter()
                    .take_while(|c| **c != 0)
                    .copied()
                    .collect();
                candidates.push((entry.th32ProcessID, String::from_utf16_lossy(&wide)));
            }
            // SAFETY: same invariants as Process32FirstW above.
            if unsafe { Process32NextW(snapshot, &mut entry) }.is_err() {
                break;
            }
        }
    }
    // SAFETY: snapshot is open and this is its only close.
    let _ = unsafe { CloseHandle(snapshot) };

    let mut targets = Vec::new();
    for (pid, name) in candidates {
        if check_protected_process(pid, &name).is_err() {
            continue;
        }
        let (create_time_ms, _, _) = WindowsProcessProbe::get_process_create_time_and_memory(pid);
        if !is_valid_child_process(parent_create_time_ms, create_time_ms) {
            // Identity unknown or older than parent: never terminate an unrelated process (A-12).
            continue;
        }
        targets.push(ChildTarget {
            pid,
            create_time_ms,
        });
    }
    Ok(targets)
}

/// Checks whether a target process is on the protected system deny-list.
pub fn check_protected_process(pid: u32, name: &str) -> Result<(), PlatformError> {
    if pid == 0 {
        return Err(PlatformError::ProtectedProcess(
            "PID 0 is System Idle Process and cannot be terminated".to_string(),
        ));
    }
    if pid == 4 {
        return Err(PlatformError::ProtectedProcess(
            "PID 4 is Windows System Kernel (HTTP.sys). Cannot terminate system kernel."
                .to_string(),
        ));
    }
    if pid == std::process::id() {
        return Err(PlatformError::ProtectedProcess(
            "Luminex Optimizer cannot terminate its own process".to_string(),
        ));
    }

    let name_lower = name.to_lowercase();
    let protected_names = [
        "csrss.exe",
        "smss.exe",
        "wininit.exe",
        "winlogon.exe",
        "services.exe",
        "lsass.exe",
        "system",
        "registry",
        "msmpeng.exe",
        "luminex.exe",
        "luminex-helper.exe",
    ];

    for &prot in &protected_names {
        if name_lower == prot {
            return Err(PlatformError::ProtectedProcess(format!(
                "Protected system security process '{}' cannot be terminated",
                name
            )));
        }
    }

    Ok(())
}

/// Helper converting TCP state codes to human-readable strings.
pub fn format_tcp_state(state: u32) -> &'static str {
    match state {
        1 => "CLOSED",
        2 => "LISTEN",
        3 => "SYN_SENT",
        4 => "SYN_RCVD",
        5 => "ESTABLISHED",
        6 => "FIN_WAIT1",
        7 => "FIN_WAIT2",
        8 => "CLOSE_WAIT",
        9 => "CLOSING",
        10 => "LAST_ACK",
        11 => "TIME_WAIT",
        12 => "DELETE_TCB",
        _ => "UNKNOWN",
    }
}

#[async_trait::async_trait]
pub trait ProcessProbe: Send + Sync {
    async fn get_sockets(&self) -> PlatformResult<Vec<SocketEntry>>;
    async fn get_process_details(&self, pid: u32) -> PlatformResult<ProcessDetails>;
    async fn terminate_process(
        &self,
        pid: u32,
        expected_create_time_ms: u64,
        force: bool,
        tree: bool,
    ) -> PlatformResult<()>;
}

// ---------------------------------------------------------------------------
// Windows Native Implementation
// ---------------------------------------------------------------------------

pub struct WindowsProcessProbe {
    sys: Mutex<sysinfo::System>,
}

impl WindowsProcessProbe {
    pub fn new() -> Self {
        Self {
            sys: Mutex::new(sysinfo::System::new()),
        }
    }

    #[cfg(target_os = "windows")]
    fn creation_time_ms_from_handle(handle: windows::Win32::Foundation::HANDLE) -> u64 {
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::Threading::GetProcessTimes;

        let mut create_time = FILETIME::default();
        let mut exit_time = FILETIME::default();
        let mut kernel_time = FILETIME::default();
        let mut user_time = FILETIME::default();

        // SAFETY: `handle` is an open process handle with PROCESS_QUERY_LIMITED_INFORMATION
        // owned by the caller; all four FILETIME out-parameters are initialized stack locals
        // valid for the duration of this call.
        if unsafe {
            GetProcessTimes(
                handle,
                &mut create_time,
                &mut exit_time,
                &mut kernel_time,
                &mut user_time,
            )
        }
        .is_ok()
        {
            let ft_intervals =
                ((create_time.dwHighDateTime as u64) << 32) | (create_time.dwLowDateTime as u64);
            // 116,444,736,000,000,000 100ns intervals between 1601 and 1970
            let unix_100ns = ft_intervals.saturating_sub(116_444_736_000_000_000);
            unix_100ns / 10_000
        } else {
            0
        }
    }

    #[cfg(target_os = "windows")]
    fn get_process_create_time_and_memory(pid: u32) -> (u64, u64, String) {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::ProcessStatus::{
            GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
        };
        use windows::Win32::System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
            PROCESS_QUERY_LIMITED_INFORMATION,
        };

        if pid == 0 {
            return (0, 0, "System Idle Process".to_string());
        }
        if pid == 4 {
            return (0, 0, "System".to_string());
        }

        // SAFETY: OpenProcess takes plain integer arguments and returns an owned handle or an error; every success path closes that handle exactly once.
        let handle = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
            Ok(h) => h,
            Err(_) => return (0, 0, String::new()),
        };

        let create_time_ms = Self::creation_time_ms_from_handle(handle);

        let mut mem_counters = PROCESS_MEMORY_COUNTERS::default();
        let mem_size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let mem_bytes =
            // SAFETY: handle is a live process handle opened above and not yet closed; out-parameters are initialised locals valid for the duration of the call.
            if unsafe { GetProcessMemoryInfo(handle, &mut mem_counters, mem_size) }.is_ok() {
                mem_counters.WorkingSetSize as u64
            } else {
                0
            };

        let mut path_buf = [0u16; 1024];
        let mut path_len = path_buf.len() as u32;
        // SAFETY: path_buf holds 1024 UTF-16 units and path_len is initialised to that capacity; the API writes at most that many, and only path_len units are read.
        let image_path = if unsafe {
            QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_FORMAT(0),
                windows::core::PWSTR(path_buf.as_mut_ptr()),
                &mut path_len,
            )
        }
        .is_ok()
        {
            let slice: &[u16] = path_buf.get(..path_len as usize).unwrap_or(&[]);
            String::from_utf16_lossy(slice)
        } else {
            String::new()
        };

        // SAFETY: The handle is owned by this scope and is closed exactly once; it is not used after this call.
        let _ = unsafe { CloseHandle(handle) };

        (create_time_ms, mem_bytes, image_path)
    }
}

impl Default for WindowsProcessProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl ProcessProbe for WindowsProcessProbe {
    async fn get_sockets(&self) -> PlatformResult<Vec<SocketEntry>> {
        #[cfg(target_os = "windows")]
        {
            use windows::Win32::Foundation::BOOL;
            use windows::Win32::NetworkManagement::IpHelper::{
                GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP6ROW_OWNER_PID,
                MIB_TCPROW_OWNER_PID, MIB_UDP6ROW_OWNER_PID, MIB_UDPROW_OWNER_PID,
                TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
            };
            use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6};

            // Refresh sysinfo process list
            {
                let mut sys = self.sys.lock();
                sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
            }

            let mut sockets = Vec::new();

            // 1. IPv4 TCP
            {
                let mut size = 0u32;
                // SAFETY: Two-call sizing: the API writes size, and buf is allocated to exactly that size. Row reads are bounded by an entry count derived from buf.len(), and use read_unaligned.
                let _ = unsafe {
                    GetExtendedTcpTable(
                        None,
                        &mut size,
                        BOOL(0),
                        AF_INET.0 as u32,
                        TCP_TABLE_OWNER_PID_ALL,
                        0,
                    )
                };

                let mut retries = 0;
                while retries < 5 {
                    let mut buf = vec![0u8; size as usize];
                    // SAFETY: Two-call sizing: the API writes size, and buf is allocated to exactly that size. Row reads are bounded by an entry count derived from buf.len(), and use read_unaligned.
                    let ret = unsafe {
                        GetExtendedTcpTable(
                            Some(buf.as_mut_ptr() as *mut _),
                            &mut size,
                            BOOL(0),
                            AF_INET.0 as u32,
                            TCP_TABLE_OWNER_PID_ALL,
                            0,
                        )
                    };

                    if ret == 0 {
                        let header_size = std::mem::size_of::<u32>();
                        let row_size = std::mem::size_of::<MIB_TCPROW_OWNER_PID>();
                        if buf.len() >= header_size {
                            let num_bytes: [u8; 4] = match buf.get(0..4) {
                                Some(s) => s.try_into().unwrap_or_default(),
                                None => [0, 0, 0, 0],
                            };
                            let num_entries = u32::from_ne_bytes(num_bytes) as usize;
                            let max_safe = (buf.len().saturating_sub(header_size)) / row_size;
                            let safe_entries = num_entries.min(max_safe);

                            for i in 0..safe_entries {
                                let offset = header_size + i * row_size;
                                if offset + row_size <= buf.len() {
                                    // SAFETY: The pointer is in bounds: offset + size_of::<Row>() <= buf.len() is checked immediately above, and read_unaligned tolerates the u8 buffer's 1-byte alignment.
                                    let row: MIB_TCPROW_OWNER_PID = unsafe {
                                        std::ptr::read_unaligned(
                                            buf.as_ptr().add(offset) as *const _
                                        )
                                    };
                                    let pid = row.dwOwningPid;
                                    let (name, mem, is_sys) = self.resolve_cached_process(pid);

                                    let local_ip =
                                        Ipv4Addr::from(u32::from_be(row.dwLocalAddr)).to_string();
                                    let local_port =
                                        u16::from_be((row.dwLocalPort & 0xFFFF) as u16);
                                    let remote_ip =
                                        Ipv4Addr::from(u32::from_be(row.dwRemoteAddr)).to_string();
                                    let remote_port =
                                        u16::from_be((row.dwRemotePort & 0xFFFF) as u16);

                                    sockets.push(SocketEntry {
                                        protocol: SocketProtocol::Tcp,
                                        local_addr: local_ip,
                                        local_port,
                                        remote_addr: remote_ip,
                                        remote_port,
                                        state: format_tcp_state(row.dwState).to_string(),
                                        pid,
                                        process_name: name,
                                        memory_bytes: mem,
                                        is_system: is_sys,
                                    });
                                }
                            }
                        }
                        break;
                    } else if ret == 122 {
                        retries += 1;
                    } else {
                        break;
                    }
                }
            }

            // 2. IPv4 UDP
            {
                let mut size = 0u32;
                // SAFETY: Two-call sizing: the API writes size, and buf is allocated to exactly that size. Row reads are bounded by an entry count derived from buf.len(), and use read_unaligned.
                let _ = unsafe {
                    GetExtendedUdpTable(
                        None,
                        &mut size,
                        BOOL(0),
                        AF_INET.0 as u32,
                        UDP_TABLE_OWNER_PID,
                        0,
                    )
                };

                let mut retries = 0;
                while retries < 5 {
                    let mut buf = vec![0u8; size as usize];
                    // SAFETY: Two-call sizing: the API writes size, and buf is allocated to exactly that size. Row reads are bounded by an entry count derived from buf.len(), and use read_unaligned.
                    let ret = unsafe {
                        GetExtendedUdpTable(
                            Some(buf.as_mut_ptr() as *mut _),
                            &mut size,
                            BOOL(0),
                            AF_INET.0 as u32,
                            UDP_TABLE_OWNER_PID,
                            0,
                        )
                    };

                    if ret == 0 {
                        let header_size = std::mem::size_of::<u32>();
                        let row_size = std::mem::size_of::<MIB_UDPROW_OWNER_PID>();
                        if buf.len() >= header_size {
                            let num_bytes: [u8; 4] = match buf.get(0..4) {
                                Some(s) => s.try_into().unwrap_or_default(),
                                None => [0, 0, 0, 0],
                            };
                            let num_entries = u32::from_ne_bytes(num_bytes) as usize;
                            let max_safe = (buf.len().saturating_sub(header_size)) / row_size;
                            let safe_entries = num_entries.min(max_safe);

                            for i in 0..safe_entries {
                                let offset = header_size + i * row_size;
                                if offset + row_size <= buf.len() {
                                    // SAFETY: The pointer is in bounds: offset + size_of::<Row>() <= buf.len() is checked immediately above, and read_unaligned tolerates the u8 buffer's 1-byte alignment.
                                    let row: MIB_UDPROW_OWNER_PID = unsafe {
                                        std::ptr::read_unaligned(
                                            buf.as_ptr().add(offset) as *const _
                                        )
                                    };
                                    let pid = row.dwOwningPid;
                                    let (name, mem, is_sys) = self.resolve_cached_process(pid);

                                    let local_ip =
                                        Ipv4Addr::from(u32::from_be(row.dwLocalAddr)).to_string();
                                    let local_port =
                                        u16::from_be((row.dwLocalPort & 0xFFFF) as u16);

                                    sockets.push(SocketEntry {
                                        protocol: SocketProtocol::Udp,
                                        local_addr: local_ip,
                                        local_port,
                                        remote_addr: "*".to_string(),
                                        remote_port: 0,
                                        state: "UDP".to_string(),
                                        pid,
                                        process_name: name,
                                        memory_bytes: mem,
                                        is_system: is_sys,
                                    });
                                }
                            }
                        }
                        break;
                    } else if ret == 122 {
                        retries += 1;
                    } else {
                        break;
                    }
                }
            }

            // 3. IPv6 TCP
            {
                let mut size = 0u32;
                // SAFETY: Two-call sizing: the API writes size, and buf is allocated to exactly that size. Row reads are bounded by an entry count derived from buf.len(), and use read_unaligned.
                let _ = unsafe {
                    GetExtendedTcpTable(
                        None,
                        &mut size,
                        BOOL(0),
                        AF_INET6.0 as u32,
                        TCP_TABLE_OWNER_PID_ALL,
                        0,
                    )
                };

                let mut retries = 0;
                while retries < 5 {
                    let mut buf = vec![0u8; size as usize];
                    // SAFETY: Two-call sizing: the API writes size, and buf is allocated to exactly that size. Row reads are bounded by an entry count derived from buf.len(), and use read_unaligned.
                    let ret = unsafe {
                        GetExtendedTcpTable(
                            Some(buf.as_mut_ptr() as *mut _),
                            &mut size,
                            BOOL(0),
                            AF_INET6.0 as u32,
                            TCP_TABLE_OWNER_PID_ALL,
                            0,
                        )
                    };

                    if ret == 0 {
                        let header_size = std::mem::size_of::<u32>();
                        let row_size = std::mem::size_of::<MIB_TCP6ROW_OWNER_PID>();
                        if buf.len() >= header_size {
                            let num_bytes: [u8; 4] = match buf.get(0..4) {
                                Some(s) => s.try_into().unwrap_or_default(),
                                None => [0, 0, 0, 0],
                            };
                            let num_entries = u32::from_ne_bytes(num_bytes) as usize;
                            let max_safe = (buf.len().saturating_sub(header_size)) / row_size;
                            let safe_entries = num_entries.min(max_safe);

                            for i in 0..safe_entries {
                                let offset = header_size + i * row_size;
                                if offset + row_size <= buf.len() {
                                    // SAFETY: The pointer is in bounds: offset + size_of::<Row>() <= buf.len() is checked immediately above, and read_unaligned tolerates the u8 buffer's 1-byte alignment.
                                    let row: MIB_TCP6ROW_OWNER_PID = unsafe {
                                        std::ptr::read_unaligned(
                                            buf.as_ptr().add(offset) as *const _
                                        )
                                    };
                                    let pid = row.dwOwningPid;
                                    let (name, mem, is_sys) = self.resolve_cached_process(pid);

                                    let local_ip = Ipv6Addr::from(row.ucLocalAddr).to_string();
                                    let local_port =
                                        u16::from_be((row.dwLocalPort & 0xFFFF) as u16);
                                    let remote_ip = Ipv6Addr::from(row.ucRemoteAddr).to_string();
                                    let remote_port =
                                        u16::from_be((row.dwRemotePort & 0xFFFF) as u16);

                                    sockets.push(SocketEntry {
                                        protocol: SocketProtocol::Tcp,
                                        local_addr: local_ip,
                                        local_port,
                                        remote_addr: remote_ip,
                                        remote_port,
                                        state: format_tcp_state(row.dwState).to_string(),
                                        pid,
                                        process_name: name,
                                        memory_bytes: mem,
                                        is_system: is_sys,
                                    });
                                }
                            }
                        }
                        break;
                    } else if ret == 122 {
                        retries += 1;
                    } else {
                        break;
                    }
                }
            }

            // 4. IPv6 UDP
            {
                let mut size = 0u32;
                // SAFETY: Two-call sizing: the API writes size, and buf is allocated to exactly that size. Row reads are bounded by an entry count derived from buf.len(), and use read_unaligned.
                let _ = unsafe {
                    GetExtendedUdpTable(
                        None,
                        &mut size,
                        BOOL(0),
                        AF_INET6.0 as u32,
                        UDP_TABLE_OWNER_PID,
                        0,
                    )
                };

                let mut retries = 0;
                while retries < 5 {
                    let mut buf = vec![0u8; size as usize];
                    // SAFETY: Two-call sizing: the API writes size, and buf is allocated to exactly that size. Row reads are bounded by an entry count derived from buf.len(), and use read_unaligned.
                    let ret = unsafe {
                        GetExtendedUdpTable(
                            Some(buf.as_mut_ptr() as *mut _),
                            &mut size,
                            BOOL(0),
                            AF_INET6.0 as u32,
                            UDP_TABLE_OWNER_PID,
                            0,
                        )
                    };

                    if ret == 0 {
                        let header_size = std::mem::size_of::<u32>();
                        let row_size = std::mem::size_of::<MIB_UDP6ROW_OWNER_PID>();
                        if buf.len() >= header_size {
                            let num_bytes: [u8; 4] = match buf.get(0..4) {
                                Some(s) => s.try_into().unwrap_or_default(),
                                None => [0, 0, 0, 0],
                            };
                            let num_entries = u32::from_ne_bytes(num_bytes) as usize;
                            let max_safe = (buf.len().saturating_sub(header_size)) / row_size;
                            let safe_entries = num_entries.min(max_safe);

                            for i in 0..safe_entries {
                                let offset = header_size + i * row_size;
                                if offset + row_size <= buf.len() {
                                    // SAFETY: The pointer is in bounds: offset + size_of::<Row>() <= buf.len() is checked immediately above, and read_unaligned tolerates the u8 buffer's 1-byte alignment.
                                    let row: MIB_UDP6ROW_OWNER_PID = unsafe {
                                        std::ptr::read_unaligned(
                                            buf.as_ptr().add(offset) as *const _
                                        )
                                    };
                                    let pid = row.dwOwningPid;
                                    let (name, mem, is_sys) = self.resolve_cached_process(pid);

                                    let local_ip = Ipv6Addr::from(row.ucLocalAddr).to_string();
                                    let local_port =
                                        u16::from_be((row.dwLocalPort & 0xFFFF) as u16);

                                    sockets.push(SocketEntry {
                                        protocol: SocketProtocol::Udp,
                                        local_addr: local_ip,
                                        local_port,
                                        remote_addr: "*".to_string(),
                                        remote_port: 0,
                                        state: "UDP".to_string(),
                                        pid,
                                        process_name: name,
                                        memory_bytes: mem,
                                        is_system: is_sys,
                                    });
                                }
                            }
                        }
                        break;
                    } else if ret == 122 {
                        retries += 1;
                    } else {
                        break;
                    }
                }
            }

            Ok(sockets)
        }

        #[cfg(not(target_os = "windows"))]
        {
            Ok(vec![])
        }
    }

    async fn get_process_details(&self, pid: u32) -> PlatformResult<ProcessDetails> {
        let (name, mem, is_sys, path, cmd) = {
            let mut sys = self.sys.lock();
            sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

            if let Some(proc) = sys.process(sysinfo::Pid::from(pid as usize)) {
                let name = proc.name().to_string_lossy().to_string();
                let mem = proc.memory();
                let path = proc
                    .exe()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();
                let cmd_raw = proc
                    .cmd()
                    .iter()
                    .map(|s| s.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join(" ");
                let cmd_redacted = redact_command_line(&cmd_raw);
                let is_sys = name.eq_ignore_ascii_case("svchost.exe") || pid <= 4;
                (name, mem, is_sys, path, cmd_redacted)
            } else if pid == 0 {
                (
                    "System Idle Process".to_string(),
                    0,
                    true,
                    "".to_string(),
                    "".to_string(),
                )
            } else if pid == 4 {
                (
                    "System (HTTP.sys)".to_string(),
                    0,
                    true,
                    "".to_string(),
                    "".to_string(),
                )
            } else {
                return Err(PlatformError::ProcessNotFound);
            }
        };

        #[cfg(target_os = "windows")]
        let (create_time_ms, real_mem, real_path) = Self::get_process_create_time_and_memory(pid);

        #[cfg(not(target_os = "windows"))]
        let (create_time_ms, real_mem, real_path) = (0, mem, path.clone());

        let final_mem = if real_mem > 0 { real_mem } else { mem };
        let final_path = if !real_path.is_empty() {
            real_path
        } else {
            path
        };
        let is_prot = check_protected_process(pid, &name).is_err();

        Ok(ProcessDetails {
            pid,
            name,
            path: final_path,
            command_line: cmd,
            memory_bytes: final_mem,
            create_time_ms,
            is_system: is_sys,
            is_protected: is_prot,
        })
    }

    async fn terminate_process(
        &self,
        pid: u32,
        expected_create_time_ms: u64,
        force: bool,
        tree: bool,
    ) -> PlatformResult<()> {
        #[cfg(target_os = "windows")]
        {
            use std::time::Duration;
            use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, WPARAM};
            use windows::Win32::System::Threading::{
                GetExitCodeProcess, OpenProcess, TerminateProcess,
                PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
            };
            use windows::Win32::UI::WindowsAndMessaging::{
                EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
            };

            // 1. Verify target is not on protected deny-list
            let proc_info = self.get_process_details(pid).await?;
            check_protected_process(pid, &proc_info.name)?;

            // 2. PID-reuse check: fail closed when either creation time is unknown (F-04)
            verify_pid_identity(expected_create_time_ms, proc_info.create_time_ms)?;

            let parent_create_time_ms = proc_info.create_time_ms;

            tokio::task::spawn_blocking(move || {
                // Snapshot direct children before the parent can exit, keeping their creation
                // times so each can be identity-checked again before it is terminated.
                let children = if tree {
                    collect_child_targets(pid, parent_create_time_ms)?
                } else {
                    Vec::new()
                };

                // 3. Termination ladder on target.
                // SAFETY: OpenProcess only reads plain integer arguments and returns an owned
                // handle or an error. The handle is closed exactly once on every path below.
                let handle = match unsafe {
                    OpenProcess(
                        PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
                        false,
                        pid,
                    )
                } {
                    Ok(h) => h,
                    Err(e) => {
                        return Err(PlatformError::Win32 {
                            code: e.code().0 as u32,
                            message: format!("Access denied or process not openable: {}", e),
                        })
                    }
                };

                // Re-verify process creation time directly on the opened handle before acting
                // to eliminate any TOCTOU window between get_process_details and OpenProcess (A-30).
                let handle_ct = WindowsProcessProbe::creation_time_ms_from_handle(handle);
                if let Err(err) = verify_pid_identity(expected_create_time_ms, handle_ct) {
                    // SAFETY: handle is open, owned by this closure, and closed once here.
                    let _ = unsafe { CloseHandle(handle) };
                    return Err(err);
                }

                // Graceful stage: post WM_CLOSE if not force
                let mut exited_gracefully = false;
                if !force {
                    // SAFETY: enum_windows_proc is a valid `extern "system"` callback with the
                    // exact signature EnumWindows requires. The pid is passed by value in LPARAM,
                    // so no pointer outlives this call.
                    // SAFETY: The callback signature matches EnumWindows; the pid is a plain integer passed by value through LPARAM, and hwnd is supplied by the OS.
                    unsafe extern "system" fn enum_windows_proc(
                        hwnd: HWND,
                        lparam: LPARAM,
                    ) -> BOOL {
                        let target_pid = lparam.0 as u32;
                        let mut process_id = 0u32;
                        // SAFETY: hwnd is supplied by EnumWindows; process_id is a valid &mut u32
                        // for the duration of the call.
                        let _ = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut process_id)) };
                        if process_id == target_pid {
                            // SAFETY: PostMessageW only queues a message to a live window handle.
                            let _ = unsafe { PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0)) };
                        }
                        BOOL(1)
                    }

                    // SAFETY: the callback above is 'static and the LPARAM holds a plain u32.
                    let _ = unsafe { EnumWindows(Some(enum_windows_proc), LPARAM(pid as isize)) };

                    // Wait up to 1.5 seconds checking if process exits
                    for _ in 0..15 {
                        std::thread::sleep(Duration::from_millis(100));
                        let mut exit_code = 0u32;
                        // SAFETY: `handle` is open (closed only after this loop); exit_code is a
                        // valid &mut u32 for the duration of the call.
                        if unsafe { GetExitCodeProcess(handle, &mut exit_code) }.is_ok()
                            && exit_code != 259
                        {
                            // STILL_ACTIVE = 259
                            exited_gracefully = true;
                            break;
                        }
                    }
                }

                // Graceful mode never silently escalates to TerminateProcess (A-12): if the
                // process did not exit after WM_CLOSE, ask the user before forcing so unsaved
                // work cannot be lost.
                if !force && !exited_gracefully {
                    // SAFETY: handle is open, owned by this closure, and closed once here.
                    let _ = unsafe { CloseHandle(handle) };
                    return Err(PlatformError::Win32 {
                        code: 1460,
                        message: "Process did not exit gracefully within 1.5s; retry with Force Stop to terminate immediately".to_string(),
                    });
                }

                // Forced stage: TerminateProcess (explicit force=true only)
                if force && !exited_gracefully {
                    // SAFETY: `handle` was opened with PROCESS_TERMINATE and is still open.
                    let term_result = unsafe { TerminateProcess(handle, 1) };
                    if term_result.is_err() {
                        // SAFETY: handle is open and owned by this closure; closed once here.
                        let _ = unsafe { CloseHandle(handle) };
                        return Err(PlatformError::Win32 {
                            code: 1,
                            message: "Failed to terminate process".to_string(),
                        });
                    }
                }

                // SAFETY: handle is open, owned by this closure, and this is its only close.
                let _ = unsafe { CloseHandle(handle) };

                // Children are terminated on BOTH the graceful and forced paths (F-03).
                // Each child handle is opened with query+terminate rights and identity-checked
                // directly on the opened handle before TerminateProcess (F-04, A-30).
                if tree {
                    for child in children {
                        // SAFETY: OpenProcess takes plain integer arguments and returns an owned
                        // handle or an error; every success path closes that handle exactly once.
                        if let Ok(child_handle) = unsafe {
                            OpenProcess(
                                PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
                                false,
                                child.pid,
                            )
                        } {
                            let live_ct =
                                WindowsProcessProbe::creation_time_ms_from_handle(child_handle);
                            if verify_pid_identity(child.create_time_ms, live_ct).is_ok() {
                                // SAFETY: child_handle was opened with PROCESS_TERMINATE just above
                                // and its creation time matched the captured child identity.
                                let _ = unsafe { TerminateProcess(child_handle, 1) };
                            }
                            // SAFETY: child_handle is open and closed exactly once here.
                            let _ = unsafe { CloseHandle(child_handle) };
                        }
                    }
                }

                Ok(())
            })
            .await
            .map_err(|e| PlatformError::Win32 {
                code: 1,
                message: format!("Thread join error: {}", e),
            })?
        }

        #[cfg(not(target_os = "windows"))]
        {
            let _ = (pid, expected_create_time_ms, force, tree);
            Ok(())
        }
    }
}

impl WindowsProcessProbe {
    fn resolve_cached_process(&self, pid: u32) -> (String, u64, bool) {
        if pid == 0 {
            return ("System Idle Process".to_string(), 0, true);
        }
        if pid == 4 {
            return ("System (HTTP.sys)".to_string(), 0, true);
        }

        let sys = self.sys.lock();
        if let Some(proc) = sys.process(sysinfo::Pid::from(pid as usize)) {
            let name = proc.name().to_string_lossy().to_string();
            let mem = proc.memory();
            let is_sys = name.eq_ignore_ascii_case("svchost.exe") || pid <= 4;
            (name, mem, is_sys)
        } else {
            ("Unknown".to_string(), 0, false)
        }
    }
}

// ---------------------------------------------------------------------------
// Fake Implementation for Unit & Integration Testing
// ---------------------------------------------------------------------------

#[cfg(any(test, feature = "test-fakes"))]
pub struct FakeProcessProbe {
    pub sockets: Mutex<Vec<SocketEntry>>,
    pub processes: Mutex<HashMap<u32, ProcessDetails>>,
    pub inject_error: AtomicBool,
    pub killed_pids: Mutex<Vec<u32>>,
}

#[cfg(any(test, feature = "test-fakes"))]
impl FakeProcessProbe {
    pub fn new() -> Self {
        let mut processes = HashMap::new();
        // Dev server process (Node/Vite)
        processes.insert(
            31415,
            ProcessDetails {
                pid: 31415,
                name: "node.exe".to_string(),
                path: "C:\\Program Files\\nodejs\\node.exe".to_string(),
                command_line: "node index.js --port 3000 --secret [REDACTED]".to_string(),
                memory_bytes: 145 * 1024 * 1024,
                create_time_ms: 1_700_000_000_000,
                is_system: false,
                is_protected: false,
            },
        );
        // System protected process
        processes.insert(
            4,
            ProcessDetails {
                pid: 4,
                name: "System".to_string(),
                path: "".to_string(),
                command_line: "".to_string(),
                memory_bytes: 0,
                create_time_ms: 1_600_000_000_000,
                is_system: true,
                is_protected: true,
            },
        );

        let sockets = vec![
            SocketEntry {
                protocol: SocketProtocol::Tcp,
                local_addr: "127.0.0.1".to_string(),
                local_port: 3000,
                remote_addr: "0.0.0.0".to_string(),
                remote_port: 0,
                state: "LISTEN".to_string(),
                pid: 31415,
                process_name: "node.exe".to_string(),
                memory_bytes: 145 * 1024 * 1024,
                is_system: false,
            },
            SocketEntry {
                protocol: SocketProtocol::Tcp,
                local_addr: "0.0.0.0".to_string(),
                local_port: 80,
                remote_addr: "0.0.0.0".to_string(),
                remote_port: 0,
                state: "LISTEN".to_string(),
                pid: 4,
                process_name: "System (HTTP.sys)".to_string(),
                memory_bytes: 0,
                is_system: true,
            },
        ];

        Self {
            sockets: Mutex::new(sockets),
            processes: Mutex::new(processes),
            inject_error: AtomicBool::new(false),
            killed_pids: Mutex::new(Vec::new()),
        }
    }

    pub fn set_pid_creation_time(&self, pid: u32, time_ms: u64) {
        let mut map = self.processes.lock();
        if let Some(p) = map.get_mut(&pid) {
            p.create_time_ms = time_ms;
        }
    }
}

#[cfg(any(test, feature = "test-fakes"))]
impl Default for FakeProcessProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(any(test, feature = "test-fakes"))]
#[async_trait::async_trait]
impl ProcessProbe for FakeProcessProbe {
    async fn get_sockets(&self) -> PlatformResult<Vec<SocketEntry>> {
        if self.inject_error.load(Ordering::SeqCst) {
            return Err(PlatformError::AccessDenied);
        }
        Ok(self.sockets.lock().clone())
    }

    async fn get_process_details(&self, pid: u32) -> PlatformResult<ProcessDetails> {
        if self.inject_error.load(Ordering::SeqCst) {
            return Err(PlatformError::AccessDenied);
        }
        let map = self.processes.lock();
        map.get(&pid).cloned().ok_or(PlatformError::ProcessNotFound)
    }

    async fn terminate_process(
        &self,
        pid: u32,
        expected_create_time_ms: u64,
        _force: bool,
        _tree: bool,
    ) -> PlatformResult<()> {
        if self.inject_error.load(Ordering::SeqCst) {
            return Err(PlatformError::AccessDenied);
        }

        let map = self.processes.lock();
        let details = map.get(&pid).ok_or(PlatformError::ProcessNotFound)?;

        check_protected_process(pid, &details.name)?;

        if expected_create_time_ms > 0 && details.create_time_ms != expected_create_time_ms {
            return Err(PlatformError::PidReused);
        }

        drop(map);
        self.killed_pids.lock().push(pid);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Unit & Integration Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_redact_command_line() {
        let cmd1 = "node server.js --port 8080 --password mySecretPassword123 --env prod";
        let res1 = redact_command_line(cmd1);
        assert_eq!(
            res1,
            "node server.js --port 8080 --password [REDACTED] --env prod"
        );

        let cmd2 = "python app.py --token=eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9 --debug";
        let res2 = redact_command_line(cmd2);
        assert_eq!(res2, "python app.py --token=[REDACTED] --debug");

        let cmd3 = "git clone https://user:pass@repo.git -p topSecret";
        let res3 = redact_command_line(cmd3);
        assert_eq!(res3, "git clone https://[REDACTED]@repo.git -p [REDACTED]");
    }

    #[test]
    fn test_redact_command_line_covers_all_secret_shapes() {
        let command = concat!(
            "tool --auth-token tok1 --token tok2 --api-key=key3 --apikey key4 ",
            "--secret=tok5 --password pass6 --passwd=pass7 --pass pass8 ",
            "--access-token=tok9 --refresh-token tok10 --private-key key11 -p tok12 ",
            "--port 8080 --env prod --debug"
        );
        let redacted = redact_command_line(command);
        for leaked in [
            "tok1", "tok2", "key3", "key4", "tok5", "pass6", "pass7", "pass8", "tok9", "tok10",
            "key11", "tok12",
        ] {
            assert!(!redacted.contains(leaked), "leaked {leaked}: {redacted}");
        }
        assert!(redacted.contains("--port 8080"));
        assert!(redacted.contains("--env prod"));
        assert!(redacted.contains("--debug"));
        assert_eq!(redacted.matches("[REDACTED]").count(), 12);

        let auth = redact_command_line(
            "curl Authorization: Bearer bearer-token-abc Authorization: Basic basic-token-def",
        );
        assert!(!auth.contains("bearer-token-abc"));
        assert!(!auth.contains("basic-token-def"));
        assert!(auth.contains("Authorization: Bearer [REDACTED]"));
        assert!(auth.contains("Authorization: Basic [REDACTED]"));

        let bare_auth =
            redact_command_line("client Bearer standalone-token Basic standalone-basic");
        assert_eq!(bare_auth, "client Bearer [REDACTED] Basic [REDACTED]");

        let urls = redact_command_line(
            "psql postgres://user:pass@db.local:5432/app redis-cli redis://:hidden@cache.local",
        );
        assert!(!urls.contains("user:pass"));
        assert!(!urls.contains("hidden"));
        assert!(urls.contains("postgres://[REDACTED]@db.local:5432/app"));
        assert!(urls.contains("redis://[REDACTED]@cache.local"));

        let env = redact_command_line(
            "API_TOKEN=envtok DB_PASSWORD=envpass MY_APIKEY=envkey AUTH_HEADER=envauth CREDENTIAL=envcred SSH_PRIVATE_KEY=envpk SAFE_SETTING=ok",
        );
        for leaked in ["envtok", "envpass", "envkey", "envauth", "envcred", "envpk"] {
            assert!(!env.contains(leaked), "leaked {leaked}: {env}");
        }
        assert!(env.contains("SAFE_SETTING=ok"));

        let prefixed = redact_command_line(
            "tokens sk-proj-abc AIzaSyXYZ ghp_123 gho_456 xoxb-789 AKIAEXAMPLE",
        );
        for leaked in [
            "sk-proj-abc",
            "AIzaSyXYZ",
            "ghp_123",
            "gho_456",
            "xoxb-789",
            "AKIAEXAMPLE",
        ] {
            assert!(!prefixed.contains(leaked), "leaked {leaked}: {prefixed}");
        }
        assert_eq!(prefixed.matches("[REDACTED]").count(), 6);

        let benign = redact_command_line(
            "node server.js --port 8080 --output=dist --url=https://example.com/docs",
        );
        assert_eq!(
            benign,
            "node server.js --port 8080 --output=dist --url=https://example.com/docs"
        );
    }

    #[test]
    fn test_protected_process_denylist() {
        assert!(check_protected_process(0, "System Idle Process").is_err());
        assert!(check_protected_process(4, "System").is_err());
        assert!(check_protected_process(1234, "csrss.exe").is_err());
        assert!(check_protected_process(5678, "MsMpEng.exe").is_err());
        assert!(check_protected_process(9999, "services.exe").is_err());
        assert!(check_protected_process(std::process::id(), "luminex.exe").is_err());

        // Regular dev processes should pass
        assert!(check_protected_process(4567, "node.exe").is_ok());
        assert!(check_protected_process(8910, "cargo.exe").is_ok());
    }

    #[tokio::test]
    async fn test_fake_process_probe_nominal() {
        let fake = FakeProcessProbe::new();
        let sockets = fake.get_sockets().await;
        assert!(sockets.is_ok());
        let sock_list = sockets.unwrap_or_default();
        assert_eq!(sock_list.len(), 2);

        let details = fake.get_process_details(31415).await;
        assert!(details.is_ok());
        if let Ok(d) = details {
            assert_eq!(d.name, "node.exe");
            assert!(!d.is_protected);
        }

        // Nominal termination
        let term_res = fake
            .terminate_process(31415, 1_700_000_000_000, false, false)
            .await;
        assert!(term_res.is_ok());
        assert_eq!(*fake.killed_pids.lock(), vec![31415]);
    }

    #[tokio::test]
    async fn test_fake_process_probe_pid_reuse_protection() {
        let fake = FakeProcessProbe::new();
        // Target creation time in stored plan was 1_700_000_000_000
        // Simulate PID reuse where new process has create time 1_700_000_500_000
        fake.set_pid_creation_time(31415, 1_700_000_500_000);

        let term_res = fake
            .terminate_process(31415, 1_700_000_000_000, false, false)
            .await;
        assert!(matches!(term_res, Err(PlatformError::PidReused)));
    }

    #[tokio::test]
    async fn test_fake_process_probe_deny_list_rejection() {
        let fake = FakeProcessProbe::new();
        let term_res = fake
            .terminate_process(4, 1_600_000_000_000, true, false)
            .await;
        assert!(matches!(term_res, Err(PlatformError::ProtectedProcess(_))));
    }

    #[tokio::test]
    async fn test_windows_process_probe_non_crashing() {
        let probe = WindowsProcessProbe::new();
        let sockets = probe.get_sockets().await;
        assert!(sockets.is_ok());
    }

    #[test]
    fn export_bindings_socketprotocol() {
        let _ = <SocketProtocol as ts_rs::TS>::export_all();
    }

    #[test]
    fn export_bindings_socketentry() {
        let _ = <SocketEntry as ts_rs::TS>::export_all();
    }

    #[test]
    fn export_bindings_processdetails() {
        let _ = <ProcessDetails as ts_rs::TS>::export_all();
    }

    #[test]
    fn export_bindings_killpreviewresponse() {
        let _ = <KillPreviewResponse as ts_rs::TS>::export_all();
    }

    #[test]
    fn export_bindings_killexecutionresult() {
        let _ = <KillExecutionResult as ts_rs::TS>::export_all();
    }
}

#[cfg(test)]
mod pid_identity_regression_tests {
    use super::*;

    #[test]
    fn matching_creation_time_is_accepted() {
        assert!(verify_pid_identity(1_700_000_000_000, 1_700_000_000_050).is_ok());
    }

    #[test]
    fn reused_pid_with_different_creation_time_is_refused() {
        assert!(matches!(
            verify_pid_identity(1_700_000_000_000, 1_700_000_900_000),
            Err(PlatformError::PidReused)
        ));
    }

    #[test]
    fn unknown_live_creation_time_fails_closed() {
        // F-04: previously the guard was skipped when the live creation time was 0.
        assert!(matches!(
            verify_pid_identity(1_700_000_000_000, 0),
            Err(PlatformError::IdentityUnverified)
        ));
    }

    #[test]
    fn unknown_expected_creation_time_fails_closed() {
        assert!(matches!(
            verify_pid_identity(0, 1_700_000_000_000),
            Err(PlatformError::IdentityUnverified)
        ));
    }

    #[test]
    fn child_start_time_filter_rejects_older_and_unknown_processes() {
        assert!(is_valid_child_process(1_000, 1_000));
        assert!(is_valid_child_process(1_000, 1_500));
        assert!(!is_valid_child_process(1_000, 999));
        assert!(!is_valid_child_process(1_000, 0));
        assert!(!is_valid_child_process(0, 1_500));
    }
}
