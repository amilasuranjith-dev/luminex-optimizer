#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::todo,
    clippy::unimplemented,
    clippy::dbg_macro
)]

pub mod analytics;
pub mod artifacts;
pub mod cleaner;
pub mod dev_toolkit;
pub mod job_object;
pub mod network;
pub mod partition;
pub mod process;
pub mod secrets;
pub mod telemetry;
pub use analytics::{
    calculate_tunnel_overhead_ratio, format_cleaner_trends_csv, format_export_json,
    format_network_trends_csv, AnalyticsSummary, CleanerTrendPoint, NetworkTrendPoint, PruneResult,
    SystemTrendPoint,
};
pub use artifacts::{
    classify_artifact, delete_dev_artifact, scan_dev_artifacts, validate_dev_artifact,
    ArtifactKind, DevArtifactCandidate,
};
#[cfg(any(test, feature = "test-fakes"))]
pub use cleaner::FakeCleanerProbe;
pub use cleaner::{
    is_path_protected, CleanCandidate, CleanCategory, CleanExecutionReport, CleanPreviewResponse,
    CleanerAuditEntry, CleanerProbe, RiskLevel, WindowsCleanerProbe,
};
#[cfg(any(test, feature = "test-fakes"))]
pub use dev_toolkit::FakeDevToolkitProbe;
pub use dev_toolkit::{
    compute_cleaned_path, expand_env_vars, find_shadowed_binaries, parse_hosts_file,
    parse_path_string, render_hosts_file, validate_hosts_profiles, validate_hosts_rule,
    validate_path_value, BuildThrottleStatus, DevToolkitProbe, HostsProfile, HostsRule,
    PathDoctorReport, PathEntry, ShadowedBinary, WindowsDevToolkitProbe,
};
#[cfg(any(test, feature = "test-fakes"))]
pub use network::FakeNetworkProbe;
pub use network::{
    classify_adapter, AdapterClass, NetworkProbe, RawAdapterSample, WindowsNetworkProbe,
};
#[cfg(any(test, feature = "test-fakes"))]
pub use partition::FakePartitionProvider;
pub use partition::{
    calculate_unallocated_gaps, evaluate_transfer_feasibility, DiskLayout, FeasibilityDryRunResult,
    PartitionGap, PartitionInfo, PartitionPreflightReport, PartitionProvider,
    WindowsPartitionProvider,
};
#[cfg(any(test, feature = "test-fakes"))]
pub use process::FakeProcessProbe;
pub use process::{
    check_protected_process, redact_command_line, KillExecutionResult, KillPreviewResponse,
    ProcessDetails, ProcessProbe, SocketEntry, SocketProtocol, WindowsProcessProbe,
};
pub use secrets::{protect_secret, unprotect_secret};
#[cfg(any(test, feature = "test-fakes"))]
pub use telemetry::FakeTelemetryProbe;
pub use telemetry::{
    CpuMemoryMetrics, GpuMetrics, TelemetryProbe, TelemetrySnapshot, ThermalMetrics,
    WindowsTelemetryProbe,
};

#[cfg(any(test, feature = "test-fakes"))]
use std::sync::atomic::{AtomicUsize, Ordering};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum PlatformError {
    #[error("Windows API error (code {code}): {message}")]
    Win32 { code: u32, message: String },
    #[error("Access denied")]
    AccessDenied,
    #[error("Process not found")]
    ProcessNotFound,
    #[error("Protected process cannot be terminated: {0}")]
    ProtectedProcess(String),
    #[error("PID reuse detected: target process was replaced")]
    PidReused,
    #[error("Process identity could not be verified; refusing to act on it")]
    IdentityUnverified,
    #[error("Partial deletion, some content could not be removed: {0}")]
    PartialDeletion(String),
    #[error("Operation timed out: {0}")]
    Timeout(String),
    #[error("Invalid input: {0}")]
    InvalidInput(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

pub type PlatformResult<T> = Result<T, PlatformError>;

/// System Hardware & Process probing trait for dependency injection
pub trait SystemProbe: Send + Sync {
    fn current_process_memory(&self) -> PlatformResult<usize>;
    fn is_on_ac_power(&self) -> PlatformResult<bool>;
}

/// Real Windows implementation using Win32 API
pub struct WindowsSystemProbe;

impl WindowsSystemProbe {
    pub fn new() -> Self {
        Self
    }
}

impl Default for WindowsSystemProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemProbe for WindowsSystemProbe {
    fn current_process_memory(&self) -> PlatformResult<usize> {
        #[cfg(target_os = "windows")]
        {
            use windows::Win32::System::ProcessStatus::{
                GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
            };
            use windows::Win32::System::Threading::GetCurrentProcess;

            let mut counters = PROCESS_MEMORY_COUNTERS::default();
            let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;

            // SAFETY: Calling GetCurrentProcess retrieves pseudo-handle, and counters pointer is valid with matching cb size.
            let success = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) };

            if success.is_ok() {
                Ok(counters.WorkingSetSize)
            } else {
                Err(PlatformError::Win32 {
                    code: 1,
                    message: "Failed to get process memory info".to_string(),
                })
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            Ok(25 * 1024 * 1024)
        }
    }

    fn is_on_ac_power(&self) -> PlatformResult<bool> {
        // Safe default on desktop/laptop
        Ok(true)
    }
}

#[cfg(any(test, feature = "test-fakes"))]
/// Fake implementation for unit tests
pub struct FakeSystemProbe {
    memory_bytes: AtomicUsize,
}

#[cfg(any(test, feature = "test-fakes"))]
impl FakeSystemProbe {
    pub fn new(initial_memory: usize) -> Self {
        Self {
            memory_bytes: AtomicUsize::new(initial_memory),
        }
    }

    pub fn set_memory(&self, bytes: usize) {
        self.memory_bytes.store(bytes, Ordering::SeqCst);
    }
}

#[cfg(any(test, feature = "test-fakes"))]
impl Default for FakeSystemProbe {
    fn default() -> Self {
        Self::new(30 * 1024 * 1024)
    }
}

#[cfg(any(test, feature = "test-fakes"))]
impl SystemProbe for FakeSystemProbe {
    fn current_process_memory(&self) -> PlatformResult<usize> {
        Ok(self.memory_bytes.load(Ordering::SeqCst))
    }

    fn is_on_ac_power(&self) -> PlatformResult<bool> {
        Ok(true)
    }
}

/// Returns today's local calendar date (`YYYY-MM-DD`), used for local-day rollover rollups.
pub fn local_date_string() -> String {
    #[cfg(target_os = "windows")]
    {
        // SAFETY: GetLocalTime takes no pointers and returns a SYSTEMTIME by value.
        let st = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        date_string_from_unix_days((secs / 86_400) as i64)
    }
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
fn date_string_from_unix_days(days: i64) -> String {
    let mut year: i64 = 1970;
    let mut remaining = days.max(0);
    loop {
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        let days_in_year: i64 = if leap { 366 } else { 365 };
        if remaining < days_in_year {
            break;
        }
        remaining -= days_in_year;
        year += 1;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let month_days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut month = 1;
    let mut index = 0usize;
    while let Some(&md) = month_days.get(index) {
        if remaining < i64::from(md) {
            break;
        }
        remaining -= i64::from(md);
        month += 1;
        index += 1;
    }
    let day = remaining + 1;
    format!("{:04}-{:02}-{:02}", year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_local_date_helpers() {
        assert_eq!(date_string_from_unix_days(0), "1970-01-01");
        assert_eq!(date_string_from_unix_days(19_723), "2024-01-01");
        let today = local_date_string();
        assert_eq!(today.len(), 10);
        assert_eq!(today.as_bytes().get(4), Some(&b'-'));
        assert_eq!(today.as_bytes().get(7), Some(&b'-'));
        assert!(today.chars().next().is_some_and(|c| c == '2'));
    }

    #[test]
    fn test_fake_system_probe() {
        let fake = FakeSystemProbe::new(1024 * 1024);
        let mem = fake.current_process_memory();
        assert!(mem.is_ok());
        if let Ok(m) = mem {
            assert_eq!(m, 1024 * 1024);
        }
    }

    #[test]
    fn test_windows_system_probe() {
        let probe = WindowsSystemProbe::new();
        let mem = probe.current_process_memory();
        assert!(mem.is_ok());
    }
}
