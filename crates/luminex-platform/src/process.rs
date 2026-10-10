use crate::{PlatformError, PlatformResult};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr};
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

/// Redacts sensitive arguments (passwords, tokens, keys) from a command-line string.
pub fn redact_command_line(cmd: &str) -> String {
    let sensitive_keys = [
        "--password",
        "--token",
        "--secret",
        "--api-key",
        "--apikey",
        "--auth",
        "-p",
    ];

    let parts: Vec<&str> = cmd.split_whitespace().collect();
    let mut sanitized = Vec::with_capacity(parts.len());
    let mut mask_next = false;

    for part in parts {
        if mask_next {
            sanitized.push("[REDACTED]".to_string());
            mask_next = false;
            continue;
        }

        let part_lower = part.to_lowercase();
        let mut handled = false;

        // Check key=value format
        if let Some((k, _)) = part.split_once('=') {
            let k_lower = k.to_lowercase();
            for &key in &sensitive_keys {
                if k_lower == key || k_lower.ends_with(key) {
                    sanitized.push(format!("{}=[REDACTED]", k));
                    handled = true;
                    break;
                }
            }
        }

        if !handled {
            for &key in &sensitive_keys {
                if part_lower == key {
                    sanitized.push(part.to_string());
                    mask_next = true;
                    handled = true;
                    break;
                }
            }
        }

        if !handled {
            sanitized.push(part.to_string());
        }
    }

    sanitized.join(" ")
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
    fn get_process_create_time_and_memory(pid: u32) -> (u64, u64, String) {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::ProcessStatus::{
            GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
        };
        use windows::Win32::System::Threading::{
            GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
            PROCESS_QUERY_LIMITED_INFORMATION,
        };

        if pid == 0 {
            return (0, 0, "System Idle Process".to_string());
        }
        if pid == 4 {
            return (0, 0, "System".to_string());
        }

        let handle = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
            Ok(h) => h,
            Err(_) => return (0, 0, String::new()),
        };

        let mut create_time = FILETIME::default();
        let mut exit_time = FILETIME::default();
        let mut kernel_time = FILETIME::default();
        let mut user_time = FILETIME::default();

        let create_time_ms = if unsafe {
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
        };

        let mut mem_counters = PROCESS_MEMORY_COUNTERS::default();
        let mem_size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let mem_bytes =
            if unsafe { GetProcessMemoryInfo(handle, &mut mem_counters, mem_size) }.is_ok() {
                mem_counters.WorkingSetSize as u64
            } else {
                0
            };

        let mut path_buf = [0u16; 1024];
        let mut path_len = path_buf.len() as u32;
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
            let slice = match path_buf.get(..path_len as usize) {
                Some(s) => s,
                None => &path_buf[..],
            };
            String::from_utf16_lossy(slice)
        } else {
            String::new()
        };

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
            use windows::Win32::System::Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
                TH32CS_SNAPPROCESS,
            };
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

            // 2. PID-reuse check: verify OS creation timestamp
            if expected_create_time_ms > 0 && proc_info.create_time_ms > 0 {
                let diff = proc_info.create_time_ms.abs_diff(expected_create_time_ms);
                if diff > 100 {
                    return Err(PlatformError::PidReused);
                }
            }

            tokio::task::spawn_blocking(move || {
                // If tree termination requested, find all children first
                let mut children_pids = Vec::new();
                if tree {
                    let snapshot = match unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }
                    {
                        Ok(s) => s,
                        Err(e) => {
                            return Err(PlatformError::Win32 {
                                code: e.code().0 as u32,
                                message: format!("Failed to create toolhelp snapshot: {}", e),
                            })
                        }
                    };

                    let mut entry = PROCESSENTRY32W {
                        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                        ..Default::default()
                    };

                    if unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok() {
                        loop {
                            if entry.th32ParentProcessID == pid {
                                children_pids.push(entry.th32ProcessID);
                            }
                            if unsafe { Process32NextW(snapshot, &mut entry) }.is_err() {
                                break;
                            }
                        }
                    }
                    let _ = unsafe { CloseHandle(snapshot) };
                }

                // 3. Termination ladder on target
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

                // Graceful stage: post WM_CLOSE if not force
                if !force {
                    unsafe extern "system" fn enum_windows_proc(
                        hwnd: HWND,
                        lparam: LPARAM,
                    ) -> BOOL {
                        let target_pid = lparam.0 as u32;
                        let mut process_id = 0u32;
                        let _ = GetWindowThreadProcessId(hwnd, Some(&mut process_id));
                        if process_id == target_pid {
                            let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                        }
                        BOOL(1)
                    }

                    let _ = unsafe { EnumWindows(Some(enum_windows_proc), LPARAM(pid as isize)) };

                    // Wait up to 1.5 seconds checking if process exits
                    for _ in 0..15 {
                        std::thread::sleep(Duration::from_millis(100));
                        let mut exit_code = 0u32;
                        if unsafe { GetExitCodeProcess(handle, &mut exit_code) }.is_ok()
                            && exit_code != 259
                        {
                            // STILL_ACTIVE = 259
                            let _ = unsafe { CloseHandle(handle) };
                            return Ok(());
                        }
                    }
                }

                // Forced stage: TerminateProcess
                let term_result = unsafe { TerminateProcess(handle, 1) };
                let _ = unsafe { CloseHandle(handle) };

                if term_result.is_err() {
                    return Err(PlatformError::Win32 {
                        code: 1,
                        message: "Failed to terminate process".to_string(),
                    });
                }

                // Terminate child processes if requested
                if tree {
                    for child_pid in children_pids {
                        if let Ok(child_handle) =
                            unsafe { OpenProcess(PROCESS_TERMINATE, false, child_pid) }
                        {
                            let _ = unsafe { TerminateProcess(child_handle, 1) };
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

pub struct FakeProcessProbe {
    pub sockets: Mutex<Vec<SocketEntry>>,
    pub processes: Mutex<HashMap<u32, ProcessDetails>>,
    pub inject_error: AtomicBool,
    pub killed_pids: Mutex<Vec<u32>>,
}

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

impl Default for FakeProcessProbe {
    fn default() -> Self {
        Self::new()
    }
}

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
        assert_eq!(res3, "git clone https://user:pass@repo.git -p [REDACTED]");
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
