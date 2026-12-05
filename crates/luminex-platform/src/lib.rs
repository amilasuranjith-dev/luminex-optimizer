#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

pub mod analytics;
pub mod artifacts;
pub mod cleaner;
pub mod dev_toolkit;
pub mod network;
pub mod partition;
pub mod process;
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
    parse_path_string, render_hosts_file, BuildThrottleStatus, DevToolkitProbe, HostsProfile,
    HostsRule, PathDoctorReport, PathEntry, ShadowedBinary, WindowsDevToolkitProbe,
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
    check_protected_process, KillExecutionResult, KillPreviewResponse, ProcessDetails,
    ProcessProbe, SocketEntry, SocketProtocol, WindowsProcessProbe,
};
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

#[cfg(test)]
mod tests {
    use super::*;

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
