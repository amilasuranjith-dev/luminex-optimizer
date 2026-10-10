# Slice Brief: S02 — Network Radar with VPN De-duplication

**Slice ID:** `S02`  
**Vertical Slice Name:** Network Radar (`network_radar`)  
**Status:** In Progress  
**Specification Reference:** `docs/architecture.md` §8.2, §14

---

## 1. Summary & User-Facing Value
Developers frequently work behind VPNs, proxy tunnels, and cloud gateways (e.g. NetMod, WireGuard, OpenVPN, Azure VPN, AWS Client VPN). Naive monitoring tools sum traffic across all network interfaces, which counts the same packet twice: once on the virtual tunnel interface (in plaintext) and again on the physical Ethernet/Wi-Fi adapter (encrypted with encapsulation overhead).

S02 implements zero-admin network accounting using Windows IP Helper API (`GetIfTable2`). It classifies each adapter into one of five mutually exclusive classes (`Physical`, `VpnTunnel`, `HostVirtual`, `Loopback`, `Unknown`), calculates the **True Physical Bandwidth** independently of the **Tunnel Bandwidth**, persists daily traffic totals to SQLite (`network_daily_usage`) in local time, and exposes a real-time download/upload speed meter in the frontend with dual-stream visualization.

---

## 2. Exact Acceptance Criteria
1. **Adapter Classification:**
   - Detects all network adapters via `GetIfTable2` without requiring administrator privileges or driver installations (e.g. Npcap/WinPCap).
   - Correctly identifies `Physical` adapters (`HardwareInterface` flag set, Ethernet/Wi-Fi type).
   - Correctly identifies `VpnTunnel` adapters (Tunnel/Virtual types or description matching Wintun, TAP, WireGuard, NetMod, OpenVPN, WARP).
   - Excludes `Loopback` and virtual hypervisor networks (`HostVirtual` like WSL, Docker, Hyper-V) from physical totals.
2. **De-duplication Accounting:**
   - **True Physical Bandwidth** is computed strictly as the sum over `Physical` adapters.
   - **Tunnel Bandwidth** is tracked as a separate logical stream; it is never added to the physical total.
   - Bandwidth rates (Bytes/sec down and up) are computed using 64-bit counter deltas with saturating arithmetic.
   - Negative deltas (counter reset due to reboot, sleep/resume, or adapter disable) rebaseline without generating fake bandwidth spikes or errors.
3. **SQLite Daily Aggregation:**
   - Maintains cumulative daily bytes (in/out for physical and tunnel) in `network_daily_usage`.
   - Flushes deltas to disk periodically (every 30 s) and flushes on module `stop()`.
4. **Resilience & Resource Control:**
   - Non-blocking async execution using bounded channels (`watch`) and `tokio::task::spawn_blocking`.
   - Ring buffer bounded to 60 samples for live charts.
   - Toggling `enable_network_radar: false` cancels sampling tasks, closes channels, and yields 0% CPU.

---

## 3. Invariants & Negative Guarantees
- **No Packet Capture Drivers:** Strictly relies on OS MIB tables; no WinPCap or Npcap driver dependencies.
- **No Double Counting:** Physical total $\neq$ Physical + Tunnel.
- **Zero Unwraps / Panics:** `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]` strictly enforced.
- **Clock Skew Safety:** Counters handle negative deltas gracefully via rebaselining.

---

## 4. Platform Layer API & Test Double Spec
`crates/luminex-platform` defines the `NetworkProbe` trait:
```rust
#[async_trait::async_trait]
pub trait NetworkProbe: Send + Sync {
    async fn sample_adapters(&self) -> PlatformResult<Vec<RawAdapterSample>>;
}
```
- `WindowsNetworkProbe`: Calls `GetIfTable2` via `windows::Win32::NetworkManagement::IpHelper` and maps `MIB_IF_ROW2` entries safely.
- `FakeNetworkProbe`: Test double allowing deterministic injection of physical and tunnel adapter traffic to prove de-duplication math.

---

## 5. Storage & IPC Contract
### SQLite Schema:
```sql
CREATE TABLE IF NOT EXISTS network_daily_usage (
    date TEXT PRIMARY KEY,
    physical_in_bytes INTEGER NOT NULL,
    physical_out_bytes INTEGER NOT NULL,
    tunnel_in_bytes INTEGER NOT NULL,
    tunnel_out_bytes INTEGER NOT NULL,
    last_updated_ms INTEGER NOT NULL
);
```

### Tauri IPC Commands:
- `get_network_snapshot() -> Result<NetworkSnapshot, IpcError>`
- `get_network_adapters() -> Result<Vec<NetworkAdapterInfo>, IpcError>`
- `get_network_daily_usage() -> Result<DailyNetworkUsage, IpcError>`

---

## 6. UI States Specification
- **Loading State:** Skeleton speedometer placeholder while the first sampling delta resolves.
- **Active State:**
  - Live download and upload speed indicators (MB/s).
  - Dual stream meter: Physical Bandwidth vs Tunnel Bandwidth.
  - "VPN De-duplication Active" indicator badge.
  - 60-second rolling speed sparklines.
  - Detected adapter summary table.
- **Disabled State:** Clean card when `enable_network_radar: false` with one-click enable button.
- **Empty / Offline State:** Informative display when no active physical adapters have traffic.

---

## 7. Verification & Test Plan
1. Unit test in `luminex-platform`: Verify `FakeNetworkProbe` adapter classification and 64-bit counter delta calculations.
2. Unit test in `src-tauri`: Test `NetworkRadarModule` de-duplication logic (verify Physical total matches physical adapter only, even when a high-traffic tunnel adapter is running concurrently).
3. SQLite daily aggregation test: Verify `network_daily_usage` upsert and midnight rollover logic.
4. Run full `scripts/verify.ps1` gate.
