use crate::{PlatformError, PlatformResult};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
#[cfg(any(test, feature = "test-fakes"))]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use sysinfo::System;

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/CpuMemoryMetrics.ts")]
pub struct CpuMemoryMetrics {
    pub cpu_usage_pct: f32,
    pub ram_used_bytes: u64,
    pub ram_total_bytes: u64,
    pub ram_usage_pct: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/GpuMetrics.ts")]
pub struct GpuMetrics {
    /// `None` whenever the platform cannot read a real GPU engine-usage counter.
    pub engine_usage_pct: Option<f32>,
    #[ts(type = "number")]
    pub memory_used_bytes: u64,
    #[ts(type = "number")]
    pub memory_total_bytes: u64,
    pub vendor: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/ThermalMetrics.ts")]
pub struct ThermalMetrics {
    pub cpu_temp_celsius: Option<f32>,
    pub cpu_temp_label: String,
    pub gpu_temp_celsius: Option<f32>,
    pub gpu_temp_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/TelemetrySnapshot.ts")]
pub struct TelemetrySnapshot {
    pub cpu_memory: CpuMemoryMetrics,
    pub gpu: GpuMetrics,
    pub thermals: ThermalMetrics,
    pub timestamp_ms: u64,
}

#[async_trait::async_trait]
pub trait TelemetryProbe: Send + Sync {
    async fn sample_cpu_memory(&self) -> PlatformResult<CpuMemoryMetrics>;
    async fn sample_gpu(&self) -> PlatformResult<GpuMetrics>;
    async fn sample_thermals(&self) -> PlatformResult<ThermalMetrics>;
    async fn sample_full(&self) -> PlatformResult<TelemetrySnapshot>;
}

// ---------------------------------------------------------------------------
// Fake Implementation for Unit & Integration Testing
// ---------------------------------------------------------------------------

#[cfg(any(test, feature = "test-fakes"))]
pub struct FakeTelemetryProbe {
    pub cpu_usage: Mutex<f32>,
    pub ram_used: Mutex<u64>,
    pub ram_total: Mutex<u64>,
    pub gpu_usage: Mutex<f32>,
    pub gpu_source: Mutex<String>,
    pub cpu_temp: Mutex<Option<f32>>,
    pub gpu_temp: Mutex<Option<f32>>,
    pub fail_gpu: AtomicBool,
    pub fail_thermals: AtomicBool,
}

#[cfg(any(test, feature = "test-fakes"))]
impl FakeTelemetryProbe {
    pub fn new() -> Self {
        Self {
            cpu_usage: Mutex::new(18.5),
            ram_used: Mutex::new(8 * 1024 * 1024 * 1024),
            ram_total: Mutex::new(32 * 1024 * 1024 * 1024),
            gpu_usage: Mutex::new(12.0),
            gpu_source: Mutex::new("PDH".to_string()),
            cpu_temp: Mutex::new(Some(54.0)),
            gpu_temp: Mutex::new(Some(61.0)),
            fail_gpu: AtomicBool::new(false),
            fail_thermals: AtomicBool::new(false),
        }
    }

    pub fn set_cpu_usage(&self, val: f32) {
        *self.cpu_usage.lock() = val;
    }

    pub fn set_gpu_failure(&self, fail: bool) {
        self.fail_gpu.store(fail, Ordering::SeqCst);
    }

    pub fn set_thermals_failure(&self, fail: bool) {
        self.fail_thermals.store(fail, Ordering::SeqCst);
    }
}

#[cfg(any(test, feature = "test-fakes"))]
impl Default for FakeTelemetryProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(any(test, feature = "test-fakes"))]
#[async_trait::async_trait]
impl TelemetryProbe for FakeTelemetryProbe {
    async fn sample_cpu_memory(&self) -> PlatformResult<CpuMemoryMetrics> {
        let cpu = *self.cpu_usage.lock();
        let used = *self.ram_used.lock();
        let total = *self.ram_total.lock();
        let pct = if total > 0 {
            ((used as f64 / total as f64) * 100.0) as f32
        } else {
            0.0
        };

        Ok(CpuMemoryMetrics {
            cpu_usage_pct: cpu,
            ram_used_bytes: used,
            ram_total_bytes: total,
            ram_usage_pct: pct,
        })
    }

    async fn sample_gpu(&self) -> PlatformResult<GpuMetrics> {
        if self.fail_gpu.load(Ordering::SeqCst) {
            return Err(PlatformError::Win32 {
                code: 0x80004005,
                message: "Simulated GPU sensor failure".to_string(),
            });
        }

        Ok(GpuMetrics {
            engine_usage_pct: Some(*self.gpu_usage.lock()),
            memory_used_bytes: 2 * 1024 * 1024 * 1024,
            memory_total_bytes: 8 * 1024 * 1024 * 1024,
            vendor: "NVIDIA (Simulated)".to_string(),
            source: self.gpu_source.lock().clone(),
        })
    }

    async fn sample_thermals(&self) -> PlatformResult<ThermalMetrics> {
        if self.fail_thermals.load(Ordering::SeqCst) {
            return Ok(ThermalMetrics {
                cpu_temp_celsius: None,
                cpu_temp_label: "N/A".to_string(),
                gpu_temp_celsius: None,
                gpu_temp_label: "N/A".to_string(),
            });
        }

        Ok(ThermalMetrics {
            cpu_temp_celsius: *self.cpu_temp.lock(),
            cpu_temp_label: "ACPI zone (approximate)".to_string(),
            gpu_temp_celsius: *self.gpu_temp.lock(),
            gpu_temp_label: "NVML Die".to_string(),
        })
    }

    async fn sample_full(&self) -> PlatformResult<TelemetrySnapshot> {
        let cpu_memory = self.sample_cpu_memory().await?;
        let gpu = self.sample_gpu().await.unwrap_or(GpuMetrics {
            engine_usage_pct: None,
            memory_used_bytes: 0,
            memory_total_bytes: 0,
            vendor: "Unknown".to_string(),
            source: "N/A".to_string(),
        });
        let thermals = self.sample_thermals().await.unwrap_or(ThermalMetrics {
            cpu_temp_celsius: None,
            cpu_temp_label: "N/A".to_string(),
            gpu_temp_celsius: None,
            gpu_temp_label: "N/A".to_string(),
        });

        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        Ok(TelemetrySnapshot {
            cpu_memory,
            gpu,
            thermals,
            timestamp_ms,
        })
    }
}

// ---------------------------------------------------------------------------
// Real Windows Implementation
// ---------------------------------------------------------------------------

pub struct WindowsTelemetryProbe {
    sys: Arc<Mutex<System>>,
    nvml: Arc<Mutex<Option<nvml_wrapper::Nvml>>>,
}

impl WindowsTelemetryProbe {
    pub fn new() -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        sys.refresh_memory();

        // Load NVML explicitly by absolute System32 path to prevent DLL planting (A-30).
        let system_root = std::env::var_os("SystemRoot")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
        let nvml_path = system_root.join("System32").join("nvml.dll");
        let nvml_inst = if nvml_path.is_file() {
            nvml_wrapper::Nvml::builder()
                .lib_path(nvml_path.as_os_str())
                .init()
                .ok()
        } else {
            None
        };

        Self {
            sys: Arc::new(Mutex::new(sys)),
            nvml: Arc::new(Mutex::new(nvml_inst)),
        }
    }
}

impl Default for WindowsTelemetryProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl TelemetryProbe for WindowsTelemetryProbe {
    async fn sample_cpu_memory(&self) -> PlatformResult<CpuMemoryMetrics> {
        let sys_arc = Arc::clone(&self.sys);
        tokio::task::spawn_blocking(move || {
            let mut sys = sys_arc.lock();
            sys.refresh_cpu_usage();
            sys.refresh_memory();

            let cpu_usage_pct = sys.global_cpu_usage();
            let ram_used_bytes = sys.used_memory();
            let ram_total_bytes = sys.total_memory();
            let ram_usage_pct = if ram_total_bytes > 0 {
                ((ram_used_bytes as f64 / ram_total_bytes as f64) * 100.0) as f32
            } else {
                0.0
            };

            Ok(CpuMemoryMetrics {
                cpu_usage_pct,
                ram_used_bytes,
                ram_total_bytes,
                ram_usage_pct,
            })
        })
        .await
        .map_err(|e| PlatformError::Io(std::io::Error::other(e)))?
    }

    async fn sample_gpu(&self) -> PlatformResult<GpuMetrics> {
        let nvml_guard = self.nvml.lock();
        if let Some(ref nvml) = *nvml_guard {
            if let Ok(device) = nvml.device_by_index(0) {
                let util = device.utilization_rates().ok().map(|u| u.gpu as f32);
                let mem = device
                    .memory_info()
                    .map(|m| (m.used, m.total))
                    .unwrap_or((0, 0));
                let name = device.name().unwrap_or_else(|_| "NVIDIA GPU".to_string());

                return Ok(GpuMetrics {
                    engine_usage_pct: util,
                    memory_used_bytes: mem.0,
                    memory_total_bytes: mem.1,
                    vendor: name,
                    source: "NVML".to_string(),
                });
            }
        }

        // No vendor-neutral engine-usage counter is read here; report honestly unavailable.
        Ok(GpuMetrics {
            engine_usage_pct: None,
            memory_used_bytes: 0,
            memory_total_bytes: 0,
            vendor: "Standard Display Adapter".to_string(),
            source: "Unavailable".to_string(),
        })
    }

    async fn sample_thermals(&self) -> PlatformResult<ThermalMetrics> {
        let mut gpu_temp: Option<f32> = None;
        let mut gpu_label = "N/A".to_string();

        let nvml_guard = self.nvml.lock();
        if let Some(ref nvml) = *nvml_guard {
            if let Ok(device) = nvml.device_by_index(0) {
                if let Ok(temp) =
                    device.temperature(nvml_wrapper::enum_wrappers::device::TemperatureSensor::Gpu)
                {
                    gpu_temp = Some(temp as f32);
                    gpu_label = "NVML Die".to_string();
                }
            }
        }

        // Honest labelling: no fake CPU temps; if ACPI is not active in user mode, report N/A
        Ok(ThermalMetrics {
            cpu_temp_celsius: None,
            cpu_temp_label: "N/A (No driver bypass)".to_string(),
            gpu_temp_celsius: gpu_temp,
            gpu_temp_label: gpu_label,
        })
    }

    async fn sample_full(&self) -> PlatformResult<TelemetrySnapshot> {
        let cpu_memory = self.sample_cpu_memory().await?;
        let gpu = self.sample_gpu().await.unwrap_or(GpuMetrics {
            engine_usage_pct: None,
            memory_used_bytes: 0,
            memory_total_bytes: 0,
            vendor: "Unknown".to_string(),
            source: "N/A".to_string(),
        });
        let thermals = self.sample_thermals().await.unwrap_or(ThermalMetrics {
            cpu_temp_celsius: None,
            cpu_temp_label: "N/A".to_string(),
            gpu_temp_celsius: None,
            gpu_temp_label: "N/A".to_string(),
        });

        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        Ok(TelemetrySnapshot {
            cpu_memory,
            gpu,
            thermals,
            timestamp_ms,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_fake_telemetry_probe_nominal() {
        let probe = FakeTelemetryProbe::new();
        probe.set_cpu_usage(45.5);

        let snap_res = probe.sample_full().await;
        assert!(snap_res.is_ok());
        if let Ok(snap) = snap_res {
            assert!((snap.cpu_memory.cpu_usage_pct - 45.5).abs() < f32::EPSILON);
            assert_eq!(snap.gpu.source, "PDH");
            assert_eq!(snap.gpu.engine_usage_pct, Some(12.0));
            assert!(snap.thermals.cpu_temp_celsius.is_some());
        }
    }

    #[tokio::test]
    async fn test_fake_telemetry_probe_fault_injection() {
        let probe = FakeTelemetryProbe::new();
        probe.set_gpu_failure(true);
        probe.set_thermals_failure(true);

        // sample_gpu directly should return error
        let gpu_res = probe.sample_gpu().await;
        assert!(gpu_res.is_err());

        // sample_full should degrade gracefully without error
        let snap_res = probe.sample_full().await;
        assert!(snap_res.is_ok());
        if let Ok(snap) = snap_res {
            assert_eq!(snap.gpu.source, "N/A");
            assert!(snap.gpu.engine_usage_pct.is_none());
            assert!(snap.thermals.cpu_temp_celsius.is_none());
            assert_eq!(snap.thermals.cpu_temp_label, "N/A");
        }
    }

    #[tokio::test]
    async fn test_windows_telemetry_probe_non_crashing() {
        let probe = WindowsTelemetryProbe::new();
        let snap_res = probe.sample_full().await;
        assert!(snap_res.is_ok());
        if let Ok(snap) = snap_res {
            assert!(snap.cpu_memory.ram_total_bytes > 0);
            assert!(snap.timestamp_ms > 0);
        }
    }
}
