# Slice Brief: S03 — Zombie Port & Process Hunter

**Slice ID:** `S03`  
**Vertical Slice Name:** Zombie Port & Process Hunter (`port_hunter`)  
**Status:** In Progress  
**Specification Reference:** `docs/architecture.md` §8.3, §10, §14

---

## 1. Summary & User-Facing Value
Developers frequently encounter "Address already in use" (EADDRINUSE) errors when dev servers (Node/Vite/Next.js, Python Flask/FastAPI, Go, Rust, Docker) crash, hang in the background, or leave zombie listeners behind. Identifying and terminating these rogue processes typically requires cumbersome shell commands (`netstat -ano | findstr :3000`, `taskkill /PID ... /F`) where developers risk terminating the wrong process or mistyping PIDs.

Slice S03 delivers a high-speed, zero-admin Zombie Port & Process Hunter with enterprise-grade safety:
1. **Interactive Port Radar:** Real-time enumeration of IPv4 and IPv6 TCP and UDP sockets with owning process names, memory footprints, and masked command lines.
2. **Deny-List & System Protection:** Hardened deny-list strictly protecting OS-critical processes (`csrss`, `smss`, `services`, `lsass`, `MsMpEng`, PID 0, PID 4, and Luminex itself).
3. **Two-Phase Destruction Safety:** All termination operations require a `preview` step that generates a time-bounded stored plan. Execution validates process creation time against the stored plan to eliminate PID-reuse hazards.
4. **Graceful-to-Forced Termination Ladder:** Sends `WM_CLOSE` to top-level windows first, allowing clean shutdown, followed by `TerminateProcess` if necessary, with an explicit option for process tree termination.
5. **Secret Redaction:** Command-line flags and environment tokens (`--password`, `--token`, `Authorization`, `api_key`) are masked prior to display and never persisted to logs.

---

## 2. Exact Acceptance Criteria
1. **Socket Table Enumeration:**
   - Calls `GetExtendedTcpTable` and `GetExtendedUdpTable` with `*_OWNER_PID_ALL` for both IPv4 and IPv6.
   - Handles dynamic buffer expansion using a bounded retry loop on `ERROR_INSUFFICIENT_BUFFER`.
   - Resolves owning process metadata: Process ID, executable name, full image path, memory working set bytes, and process creation timestamp.
   - Accurately reports TCP socket states (`LISTEN`, `ESTABLISHED`, `TIME_WAIT`, `CLOSE_WAIT`, etc.).
2. **PID-Reuse Protection & Two-Phase Execution:**
   - `preview_kill_process(pid)` records the exact OS creation timestamp of the target process and issues a cryptographically secure `plan_id`.
   - `execute_kill_process(plan_id, force, tree)` re-queries the process creation timestamp. If the process was terminated and replaced by a recycled PID, execution fails with `PID_REUSED`.
   - Preview plans expire after 5 minutes.
3. **Termination Ladder:**
   - **Step 1 (Graceful):** Posts `WM_CLOSE` to all top-level windows belonging to the target process via `EnumWindows`.
   - **Step 2 (Wait & Check):** Waits up to 2 seconds for clean exit.
   - **Step 3 (Force):** Invokes `TerminateProcess` if still active or if `force` was requested.
   - **Process Tree (Optional):** When requested, walks child processes via Toolhelp32 snapshot and terminates them.
4. **Deny-List & System Defense:**
   - Blocks any attempt to kill PID 0 (Idle), PID 4 (System), own PID, `csrss.exe`, `smss.exe`, `wininit.exe`, `winlogon.exe`, `services.exe`, `lsass.exe`, `System`, `Registry`, or `MsMpEng.exe` (Defender).
   - Identifies PID 4 as `HTTP.sys` (Windows HTTP service) and instructs the user rather than failing cryptically.
   - Identifies `svchost.exe` / session-0 services and marks them with an explicit danger warning.
5. **UI & Kill-Switch:**
   - Real-time search and filter chips: `All`, `Listening`, `Established`, `Dev Ports` (3000, 5173, 8000, 8080, etc.).
   - Interactive Kill Confirmation Modal displaying PID, executable path, memory, redacted CLI, and ports owned.
   - Toggling `enable_port_hunter: false` stops polling and frees resources.

---

## 3. Invariants & Negative Guarantees
- **No Accidental Kills:** No process termination can occur without an unexpired `plan_id`.
- **No PID Reuse Kills:** If a process dies between preview and execute, the new occupant of that PID is NEVER terminated.
- **No Secret Leakage:** Passwords, bearer tokens, and secrets in command-line arguments are sanitized.
- **Zero Panic / Zero Unwrap:** `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]` strictly enforced.
- **No Memory Leaks:** Supervisor `stop()` releases all polling channels and active plans.

---

## 4. Platform Layer API & Test Double Spec
`crates/luminex-platform/src/process.rs`:
```rust
#[async_trait::async_trait]
pub trait ProcessProbe: Send + Sync {
    async fn get_sockets(&self) -> PlatformResult<Vec<SocketEntry>>;
    async fn get_process_details(&self, pid: u32) -> PlatformResult<ProcessDetails>;
    async fn terminate_process(
        &self,
        pid: u32,
        expected_create_time: u64,
        force: bool,
        tree: bool,
    ) -> PlatformResult<()>;
}
```
- `WindowsProcessProbe`: Real implementation using Win32 IP Helper, PSAPI, Toolhelp32, and User32 window messaging.
- `FakeProcessProbe`: In-memory test double supporting mock socket injection, process creation timestamp mismatch simulation, and deny-list verification.

---

## 5. IPC Contract
- `get_socket_table() -> Result<Vec<SocketEntry>, IpcError>`
- `preview_kill_process(pid: u32) -> Result<KillPreviewResponse, IpcError>`
- `execute_kill_process(plan_id: String, force: bool, tree: bool) -> Result<KillExecutionResult, IpcError>`

---

## 6. Verification Steps
1. Unit tests verifying PID-reuse rejection, deny-list rejection, and command-line secret masking.
2. Integration tests on `PortHunterModule` lifecycle (`start`, `stop`, `health`).
3. Verification that `scripts/verify.ps1` completes with Exit Code 0.
