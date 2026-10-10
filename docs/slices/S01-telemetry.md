# Slice Brief: S01 — Hardware Telemetry

**Slice ID:** `S01`  
**Vertical Slice Name:** Hardware Telemetry (`telemetry`)  
**Status:** In Progress  
**Specification Reference:** `docs/architecture.md` §8.1, §6, §14

---

## 1. Summary & User-Facing Value
Developers require accurate, low-overhead monitoring of core hardware metrics (CPU utilization %, RAM usage & available GB, GPU 3D engine utilization % & memory, and thermal statuses).
S01 delivers a live, non-blocking telemetry stream displayed via responsive cyber-neon SVG radial gauges and 60-second sparklines. Critically, S01 implements honest thermal labelling (differentiating ACPI zone estimates from die temperatures), graceful fallback to Windows Performance Data Helper (PDH) when vendor-specific drivers (NVML) are absent, and an instant kill-switch dropping the sampling loop to 0% CPU.

---

## 2. Exact Acceptance Criteria
1. **CPU & RAM Metrics (S01a):**
   - Live CPU overall utilization % updated every 1 s when GUI is visible.
   - Live RAM used bytes, total bytes, and utilization percentage.
   - Polling rate throttles to 5 s when the window is hidden or minimized.
2. **GPU Metrics (S01b):**
   - Vendor-neutral GPU 3D engine utilization and dedicated adapter memory via Windows PDH counters (`\GPU Engine(*)\Utilization Percentage` and `\GPU Adapter Memory(*)`).
   - NVIDIA enrichment via NVML dynamically probed by absolute path (`%SystemRoot%\System32\nvml.dll`). If absent, degrades cleanly to PDH without error or panic.
3. **Temperatures & Honest Labelling (S01c):**
   - If CPU temperature is queried via ACPI thermal zones, label explicitly in UI as `ACPI zone (approximate)`.
   - If dedicated GPU temperature is available via NVML, report GPU Die temp.
   - If sensor is absent or non-reporting, UI renders `N/A` cleanly—never fabricated or mock values.
4. **Resilience & Resource Control:**
   - Background sampling executes in non-blocking threads with timeouts.
   - Telemetry ring buffer capped at 60 points in memory.
   - Toggling `enable_telemetry: false` stops the sampler thread, drops channel handles, and yields 0% background CPU consumption.

---

## 3. Invariants & Negative Guarantees
- **Zero Unwraps / Panics:** `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]` strictly enforced.
- **No Async Thread Starvation:** Sampler calls use `tokio::task::spawn_blocking` and `tokio::sync::watch`; samplers never `.await` on channel capacity.
- **No DLL Planting:** NVML dynamic loading validates absolute system path; no unqualified `LoadLibrary` calls.
- **Bounded Buffer:** History queue is strictly bounded to 60 samples (`VecDeque::with_capacity(60)`).

---

## 4. Platform Layer API & Test Double Spec
`crates/luminex-platform` defines the `TelemetryProbe` trait:
```rust
#[async_trait::async_trait]
pub trait TelemetryProbe: Send + Sync {
    async fn sample_cpu_memory(&self) -> Result<CpuMemoryMetrics, PlatformError>;
    async fn sample_gpu(&self) -> Result<GpuMetrics, PlatformError>;
    async fn sample_temperatures(&self) -> Result<ThermalMetrics, PlatformError>;
}
```
- `WindowsTelemetryProbe`: Real implementation using `sysinfo` (targeted CPU+Memory refresh), Windows PDH API, and NVML fallback.
- `FakeTelemetryProbe`: Test double allowing programmed metrics, simulated timeouts, and forced errors for fault-injection.

---

## 5. Storage & IPC Contract
### Tauri IPC Commands:
- `get_telemetry_snapshot() -> Result<TelemetrySnapshot, IpcError>`
- Stream / Watch updates emitted over channel or polled at 1 s cadence.

### DTOs (`ts-rs` generated):
- `CpuMemoryMetrics`: `cpu_usage_pct`, `ram_used_bytes`, `ram_total_bytes`, `ram_usage_pct`.
- `GpuMetrics`: `engine_usage_pct`, `memory_used_bytes`, `memory_total_bytes`, `vendor`, `source` (PDH or NVML).
- `ThermalMetrics`: `cpu_temp_celsius` (`Option<f32>`), `cpu_temp_label` (`String`), `gpu_temp_celsius` (`Option<f32>`), `gpu_temp_label` (`String`).
- `TelemetrySnapshot`: Combined snapshot with 60-point recent history.

---

## 6. UI States Specification
- **Loading State:** Cyber-skeleton pulse placeholder for gauges while the first sample resolves.
- **Active State:** Circular SVG gauges (green neon / orange neon accent), min/max stats, 60-sample sparkline chart.
- **Disabled State:** When `enable_telemetry: false` in settings, displays clean card: "Telemetry disabled in Settings" with a one-click "Enable" button.
- **Degraded / Sensor Missing State:** Shows "N/A" on missing temperature or GPU sensors with tooltip explaining hardware limitations.

---

## 7. Verification & Test Plan
1. `luminex-platform` unit tests verifying `FakeTelemetryProbe` and `WindowsTelemetryProbe` initialization.
2. `TelemetryModule` start/stop lifecycle test: verify background task cancels and drops channels when stopped.
3. Fault-injection test: simulate sensor failures and verify module remains in `Degraded` rather than crashing.
4. Run `scripts/verify.ps1` full gate.
