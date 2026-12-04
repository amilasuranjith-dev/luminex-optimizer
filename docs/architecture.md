# Luminex Optimizer — Technical Architecture Specification (v2.0)

> Status: Revised after technical review of v1. Source of truth for all implementation work.
> Companion files: `.agents/rules/rules.md` (binding workflow rules), `.agents/skills/luminex-secure-resilient-code/SKILL.md` (coding patterns), `scripts/verify.ps1` (verification gate).
> Appendix A lists every correction made to v1 and why.

---

## 1. Purpose, Goals, Non-Goals

**Luminex Optimizer** is a lightweight Windows desktop suite for software engineers and power users: live hardware/network telemetry, a developer-safe cleaner, port/process management, developer utilities, and (last, gated) disk-space tooling.

### Goals
- Small footprint. Rust core stays lean; the UI webview only exists while the window is open.
- Never lose user data. Every destructive operation is previewed, validated at execution time, logged, and where possible reversible.
- Never crash. A fault in one module must not take down the app (module isolation + supervision).
- Every feature has an independent runtime kill-switch that releases its resources.
- Distinct visual identity (see §13); no generic dashboard templates.

### Non-Goals (v1)
- No cloud sync, accounts, or telemetry upload. Fully offline.
- No custom partition-data mover (see §8.6 for why).
- No kernel drivers shipped by us.
- No macOS/Linux support.

---

## 2. Measurable Quality Targets

Targets are measured, not assumed. Slice S00 includes a spike that records the baseline; targets are revisited with evidence if unachievable.

| Metric | Target | How measured |
| :--- | :--- | :--- |
| Rust core process, window open, all modules on | <= 35 MB private working set | `Get-Process luminex-optimizer` + Task Manager "Memory", 10-minute soak |
| WebView2 child processes | Reported separately (typically 60–120 MB) | Sum of `msedgewebview2.exe` children of the app |
| Tray mode (window destroyed, webview gone) | <= 15–20 MB total process tree | Same method; window is **destroyed**, not hidden |
| Idle CPU, window hidden | < 0.5% of one core | Perf counter, 5-minute window |
| Idle CPU, window visible | < 2% of one core | Same |
| Cold start to interactive | < 1.5 s on SSD | Stopwatch from process start to first telemetry paint |
| Memory growth over 8 h soak | < 2 MB drift | Sampled every minute |
| Crash-free module restarts | 100% of injected panics recovered | Fault-injection test per module |

**Key design consequences**
- Tray mode **destroys** the webview window and keeps only the Rust process; the window is recreated on tray click.
- All sampling pauses when the window is hidden, except modules that must keep recording (network daily usage), which use a slower cadence.

---

## 3. Technology Stack (pin exact versions in Cargo.lock / package-lock.json)

| Layer | Choice | Notes |
| :--- | :--- | :--- |
| Shell | Tauri 2.x | Capabilities/ACL model, tray, single-instance, autostart plugins |
| Backend | Rust (stable, edition 2021) | `tokio`, `serde`, `thiserror`, `anyhow` (binary boundary only), `tracing`, `async-trait` |
| Win32 | `windows` crate | **Only** inside `luminex-platform` crate |
| System info | `sysinfo` | Targeted refresh only (never `refresh_all`) |
| Storage | `rusqlite` (bundled), WAL | One writer thread; see §9 |
| NVIDIA | `nvml-wrapper` | Loaded dynamically, optional |
| Frontend | React 18, TypeScript (strict), TailwindCSS, Zustand, Lucide | No charting library |
| Type sync | `tauri-specta` (fallback: `ts-rs`) | Generates TS types from Rust IPC types |
| Tests | `cargo test`, `proptest`, Vitest, Testing Library | |
| Quality | `clippy -D warnings`, `rustfmt`, `cargo-audit`, `cargo-deny`, ESLint, `tsc --noEmit` | Enforced by `scripts/verify.ps1` |

Minimum OS: Windows 10 1809+ (WebView2 Evergreen runtime required; bootstrapper in installer).

---

## 4. Process & Privilege Model

The main application **never runs elevated**. Manifest: `asInvoker`.

Operations that need elevation are performed by a separate, small helper binary launched on demand through UAC:

| Needs elevation | Why |
| :--- | :--- |
| Writing the `hosts` file | Protected system file |
| Writing **system** PATH | HKLM write |
| Partition operations | Raw disk access |
| Per-process network attribution (ETW) | Kernel network provider needs admin / Performance Log Users |

**Helper rules**
- Separate crate `luminex-helper`; contains no business logic of its own — it calls `luminex-platform`.
- Accepts a **closed enum** of operations (`WriteHostsBlock`, `WriteSystemPath`, …). No generic "run command" or "write file" operation exists.
- IPC: named pipe, DACL restricted to the current user SID, random per-session pipe name + nonce passed on launch; verifies the caller's image path/signature where feasible.
- One operation per elevation, then exits. No resident elevated service.
- Every request/response is logged (without secrets) to the audit log.

---

## 5. Repository & Crate Layout

```
luminex-optimizer/
├─ Cargo.toml                    # workspace
├─ src-tauri/                    # Tauri app crate "luminex-app"
│  ├─ capabilities/              # Tauri 2 permission files (minimal)
│  └─ src/
│     ├─ main.rs                 # builder, tray, single-instance, lifecycle
│     ├─ core/                   # AppError, settings, module registry, event hub
│     ├─ modules/                # telemetry, network_radar, port_hunter, cleaner, dev_toolkit, partition
│     ├─ storage/                # SQLite writer thread, migrations, queries
│     └─ ipc/                    # #[tauri::command] layer: validation + DTOs only
├─ crates/
│  ├─ luminex-platform/          # ONLY crate allowed to contain `unsafe` / raw Win32
│  └─ luminex-helper/            # elevated helper binary
├─ src/                          # React frontend (features/<module>/…)
├─ docs/                         # architecture.md, PROGRESS.md, slices/, adr/
├─ scripts/verify.ps1
└─ .agents/                      # rules + skills for Antigravity
```

**Boundary rules**
- `ipc/` validates input and maps DTOs; it contains no business logic.
- `modules/*` depend on `luminex-platform` through **traits** (`SystemProbe`, `ProcessApi`, `DiskApi`, …) so they are unit-testable with fakes.
- `unsafe` appears nowhere except `luminex-platform`; every `unsafe` block carries a `// SAFETY:` comment.

---

## 6. Module System

```rust
#[async_trait::async_trait]            // async fn in traits is NOT dyn-compatible without this
pub trait LuminexModule: Send + Sync {
    fn id(&self) -> ModuleId;
    fn setting_key(&self) -> &'static str;
    async fn start(&self, ctx: ModuleContext) -> AppResult<()>; // spawns tasks bound to ctx.cancel
    async fn stop(&self) -> AppResult<()>;                      // cancels + awaits; releases ALL resources
    fn health(&self) -> ModuleHealth;                           // Disabled | Starting | Running | Degraded(reason) | Failed(reason)
}
```

### Lifecycle & isolation
- Each module runs its work in tokio tasks tied to a `CancellationToken`. A panic inside a spawned task is contained by tokio (surfaces as `JoinError`) — it does not abort the process. Release profile uses `panic = "unwind"` (never `abort`).
- A **supervisor** per module restarts it with exponential backoff (e.g. 1 s → 30 s). After N failures in a window the module is marked `Failed`, the UI shows the reason, and it stays off until the user retries.
- Disabling a module (settings switch) calls `stop()`: tasks cancelled, handles/COM objects dropped, timers cleared, SQLite writes for that module stop.

### Kill-switch table

| Module id | Settings key | Effect when disabled |
| :--- | :--- | :--- |
| `telemetry` | `enable_telemetry` | Sampler task cancelled; PDH/NVML handles released |
| `network_radar` | `enable_network_radar` | Interface polling + SQLite daily writes stop |
| `port_hunter` | `enable_port_hunter` | Socket table polling stops |
| `dev_toolkit` | `enable_dev_toolkit` | UI hidden; no filesystem scans scheduled |
| `cleaner` | `enable_cleaner` | No background size estimation |
| `partition` | `enable_partitioner` | Disk API objects released; helper never launched. **Default: OFF** |

---

## 7. IPC & Data Flow

- **Commands** (request/response) for actions and queries.
- **Streaming** telemetry uses Tauri 2 `Channel<T>` created by the frontend when a view mounts; closed on unmount.
- **Latest-value semantics:** the sampler publishes into a `tokio::sync::watch` channel (only the newest sample matters). The IPC forwarder reads from it and sends over the `Channel`. Slow/absent consumers never accumulate backlog.
- Where queued events are required, use bounded `mpsc` with `try_send`; on `Full` drop the sample and increment a counter. **Never `.await` a send from a sampler.** (A bounded channel applies back-pressure; it does not drop by itself.)
- **Visibility-aware:** the backend listens to window events (hidden/minimised/destroyed) and throttles or pauses visual-only sampling.
- **Error DTO** sent to the frontend:

```rust
#[derive(Serialize, specta::Type)]
pub struct IpcError { pub code: ErrorCode, pub message: String, pub retryable: bool }
```

- **Two-phase destructive commands:** `preview_*` returns a `plan_id` + a stored plan; `execute_*(plan_id)` runs only that stored plan. The frontend can never inject raw paths or PIDs into an execute call.

---

## 8. Feature Specifications

### 8.1 Hardware Telemetry (`telemetry`)

- **CPU / RAM:** `sysinfo` with targeted refresh (CPU usage + memory only), 1 s cadence while visible, 5 s when hidden-but-needed.
- **GPU (vendor-neutral baseline):** PDH counters `\GPU Engine(*)\Utilization Percentage` and `\GPU Adapter Memory(*)\*` (WDDM 2.0+; works for NVIDIA/AMD/Intel).
- **NVIDIA enrichment:** `nvml-wrapper`; temperature, power, clocks. Loaded by **absolute path** (System32 / NVSMI), never via the DLL search path (DLL-planting risk). Absent → fall back to PDH.
- **AMD enrichment:** ADLX (current SDK; ADL is legacy). Optional; absent → PDH only.
- **Intel:** no stable public temperature API → show utilisation, temperature as "N/A". Do not fake values.
- **CPU temperature:** `MSAcpi_ThermalZoneTemperature` is an ACPI zone, frequently not the CPU die and missing on many machines → label it "ACPI zone (approximate)". An "Advanced sensors" option (default OFF) may use LibreHardwareMonitor via an isolated sidecar **only if** it does not require the WinRing0 driver (WinRing0 has a known privilege-escalation CVE and is on Microsoft's vulnerable-driver blocklist; its replacement must be verified at implementation time — record the decision in an ADR). The sidecar must only run while the window is visible.
- **Memory:** ring buffer `VecDeque` with fixed capacity 60 for the live chart.
- **Edge cases:** sensor missing, driver absent, counters returning NaN/negative, GPU hot-unplug, sleep/resume (resync baselines).

### 8.2 Network Radar with VPN De-duplication (`network_radar`)

**Problem.** With a VPN/tunnel, the same logical traffic is counted twice: once on the tunnel adapter (plaintext) and once on the physical adapter (encrypted + overhead). Naive tools sum both.

**Measurement source.** `GetIfTable2` / `GetIfEntry2` (`MIB_IF_ROW2`: 64-bit `InOctets`/`OutOctets`, `Type`, `InterfaceAndOperStatusFlags`, `TunnelType`, `InterfaceGuid`). No admin, no packet capture. (WinPCap is abandoned and Npcap needs a driver install — not used for bandwidth totals.)

**Adapter classification** (each adapter gets exactly one class):

| Class | Rule (heuristic, user-overridable) |
| :--- | :--- |
| `Physical` | `HardwareInterface` flag set, type Ethernet (6) or Wi-Fi (71), not a filter interface |
| `VpnTunnel` | Not hardware AND (type Tunnel (131) / Prop-Virtual (53) / description matches Wintun, TAP, WireGuard, WARP, NetMod, OpenVPN…) |
| `HostVirtual` | Hyper-V vEthernet, WSL, Docker adapters (also double-count — NAT'd through the physical NIC) |
| `Loopback` / `Unknown` | Excluded from totals; Unknown shown with a "classify" action; override stored in settings |

**Accounting rules**
- **True Physical Bandwidth** = sum over all `Physical` adapters (Ethernet + Wi-Fi both active are both counted).
- **Tunnel Bandwidth** = sum over `VpnTunnel` adapters; shown as a separate "logical/tunnelled" stream, never added to the physical total.
- Split-tunnelled traffic appears only in physical; that is correct.
- Rates come from deltas of 64-bit counters; handle: counter reset (negative delta → rebaseline), adapter removed/added (`NotifyIpInterfaceChange`), sleep/resume, reboot (counters reset).
- Persist last-seen counters per adapter GUID so a restart does not double-count or lose the gap incorrectly (gap while app was not running is unknown → recorded as 0, not guessed).
- **Per-process attribution** (optional, Tier 2): ETW `Microsoft-Windows-Kernel-Network` requires elevation → uses the helper; module reports "needs elevation" instead of failing. Never claims per-process numbers without it.
- Daily rows keyed by **local date**; flush batched (every 30–60 s and on exit) with UPSERT; a flush spanning midnight splits deltas by date.

### 8.3 Zombie Port & Process Hunter (`port_hunter`)

- **Socket table:** `GetExtendedTcpTable` / `GetExtendedUdpTable` (`*_OWNER_PID_ALL`, IPv4 + IPv6). Table size can change between the sizing call and the read → bounded retry loop on `ERROR_INSUFFICIENT_BUFFER`.
- **Process inspection:** `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` → `QueryFullProcessImageNameW`; working set via `GetProcessMemoryInfo`; thread count; command line via `sysinfo` (fails for protected/elevated processes → show "unavailable", never error out).
- **Secrets:** command lines may contain tokens/passwords. Display is fine; **never persist or log them**; mask `--password`, `--token`, `Authorization`-like patterns in any exported/logged form.
- **Termination ladder** (Windows has no SIGTERM):
  1. Re-resolve target: verify PID **and process creation time** still match the previewed plan (PID-reuse protection).
  2. Graceful: post `WM_CLOSE` to the process's top-level windows (`EnumWindows`), wait up to 3 s. (Console apps: `GenerateConsoleCtrlEvent` only when attached; otherwise skip.)
  3. Forced: `TerminateProcess` (requires `PROCESS_TERMINATE`).
  4. Optional "kill process tree" (explicit toggle).
- **Deny-list (cannot be killed from UI):** PID 0/4, own process and helper, `csrss`, `smss`, `wininit`, `winlogon`, `services`, `lsass`, `System`, `Registry`, `MsMpEng` (Defender). `svchost.exe` and other session-0 services require a "danger" confirmation that names what they host.
- **Edge cases:** access denied (show reason), process exits mid-operation, port owned by PID 4 (HTTP.sys → explain, don't kill), many `node.exe` instances (disambiguate by command line + cwd where available).

### 8.4 Developer Shield & System Cleaner (`cleaner`)

**Pipeline:** `Scan (read-only)` → `Plan (candidates with category, size, risk, reason)` → `User review` → `Execute (each path re-validated at execution time)` → `Report + audit log`.

**Safety model — allowlist first, deny-list on top**
1. Only paths inside an explicit **allowlist of cleanable roots** per category are ever candidates.
2. A **protected deny-list** is applied on top and always wins.
3. Paths are canonicalised (short 8.3 names expanded, `..` resolved) and compared **case-insensitively, component-wise**.
4. **Reparse points** (junctions/symlinks) are never traversed; the link itself may be removed, never its target.
5. A category root itself is never deleted, only its contents.
6. In-use files are skipped and reported; no forced unlocking.
7. Dry-run is the default; `Execute` only operates on a stored plan (§7).
8. Recycle Bin first for anything that is user-authored; direct delete only for known-regenerable caches.

**Protected (never candidates):** Android SDK (`AppData\Local\Android\Sdk`), AVDs (`.android\avd`), `.android\adbkey*`, any `.git` directory and working trees with uncommitted state, Flutter SDK + pub-cache root, `.ssh`, `.aws`, `.azure`, `.kube`, `.gnupg`, `.docker\config.json`, `.npmrc`, `.gradle\gradle.properties`, `.m2\settings.xml`, `.env*`, password-manager/wallet files, WSL distro disks (`ext4.vhdx`), Docker Desktop disk images, IDE settings.

**Categories**

| Category | Notes |
| :--- | :--- |
| System junk | Windows Temp, user Temp, crash dumps, Recycle Bin (irreversible → explicit warning) |
| OEM leftovers | e.g. `C:\SWSetup`: OEM-specific, **opt-in**, shown as "review recommended" |
| Dev caches | npm cache, Gradle transforms/caches (never `gradle.properties`), NuGet/pip/Cargo registry caches (opt-in; re-download cost shown) |
| Docker | Via Docker CLI/Engine API (`volume ls -f dangling=true`, prune) behind confirmation. **Never delete Docker's VHDX files directly.** |
| Browser caches | Chromium/Brave/Edge cache directories only (never profiles/cookies/passwords); skipped while the browser is running |

**Audit log:** `cleaner_audit` rows (time, category, path, bytes, mode). Retention 180 days.

### 8.5 Developer Toolkit (`dev_toolkit`)

**a) `node_modules` sweeper**
- Candidate = `node_modules` directory whose parent contains `package.json`; only the outermost one per project.
- **Staleness** is not file last-access time (NTFS last-access updates are disabled by default on modern Windows → unreliable). Use the newest of: latest git commit time, lockfile mtime, newest mtime among project source files (bounded depth, excluding `node_modules`). Threshold default 90 days, configurable.
- Skip when: no lockfile (warn: not reproducibly restorable), a process has its working directory inside the project (running dev server), or the project is currently open in a detected IDE.
- Scanner: bounded parallelism (semaphore), does not follow reparse points, skips `AppData`, `Windows`, `.git`, `$Recycle.Bin`; handles long paths (`\\?\` prefix).
- Preview shows size + estimated reinstall command; deletion through the cleaner pipeline (§8.4).

**b) PATH Doctor**
- Read user PATH (HKCU) and system PATH (HKLM). Preserve `REG_EXPAND_SZ` and unexpanded tokens like `%SystemRoot%` — **never write back the expanded form**.
- Detect: missing directories, duplicates (case-insensitive, trailing-slash-normalised, after expansion), shadowed executables (two `node.exe`/`python.exe` — show which wins), over-length values.
- Apply flow: timestamped JSON backup → diff preview → write (system PATH via helper) → broadcast `WM_SETTINGCHANGE("Environment")` via `SendMessageTimeout` → one-click undo.
- Claim is reducing lookup misses and ambiguity; do not promise measurable launch-speed gains.

**c) Hosts switcher**
- Managed blocks only: `# >>> luminex:<profile>` … `# <<< luminex:<profile>`; content outside blocks is never modified.
- Validate every entry (IP parse, hostname syntax). Preserve CRLF and encoding. Atomic replace (temp file + replace) through the helper; backup before each write; flush DNS after.
- Known caveat: Windows Defender can flag hosts changes; surface this in the UI.

**d) Build Throttle Guard**
- PDH: `\Processor Information(_Total)\% of Maximum Frequency`, `% Processor Performance`, plus temperature where available.
- Detects "build sessions" by watching known toolchain processes (cargo, rustc, cl, msbuild, java/gradle, node, tsc, vite, webpack) and reports sustained frequency drop versus session start, distinguishing thermal vs power-plan causes when data allows.

### 8.6 Partition Free-Space Engine (`partition`) — HIGH RISK, LAST, GATED

**Feasibility reality check (this changes the scope).** A volume can only grow into **unallocated space immediately to its right**. Typical layout: `[EFI][MSR][C:][Recovery][D:]`. Shrinking D: creates free space at the **end** of D:, which is not adjacent to C:. Moving free space from D: to C: therefore requires **relocating partitions/data** — which is exactly the operation third-party tools get wrong and which causes unbootable systems on power loss. v1's "VSS snapshot as rollback" was also invalid: shadow copies live on the volume itself, may be deleted by a resize, and do not capture the partition table.

**Scope tiers**

| Tier | Capability | Status |
| :--- | :--- | :--- |
| 0 | **Read-only analysis:** show layout, explain why direct transfer is/isn't possible, preflight health report, dry run | In scope (MVP) |
| 1 | Shrink a volume and/or extend a volume **into already-adjacent unallocated space**, via Windows Storage Management API (`MSFT_Partition` resize; VDS `IVdsVolume` is deprecated) | In scope after S08.0 gate |
| 2 | Relocating a partition boundary (data movement) | **Out of scope** unless spike S08.0 proves a safe approach with failure-injection tests; otherwise a guided hand-off to a vetted tool, never our own cluster mover |

**Mandatory safety gates for any write (Tier 1+)**
1. Runs only via the elevated helper; module default OFF; explicit "I understand" typed confirmation.
2. Preflight: on AC power (`GetSystemPowerStatus`) **and** battery > 50%; disk reliability counters healthy; NTFS dirty bit clear; BitLocker status checked (refuse unless suspended/off); no pending reboot; not the system's only recovery path.
3. **Partition-table backup** (`IOCTL_DISK_GET_DRIVE_LAYOUT_EX` dump) written to a user-chosen location **off the target disk**, plus a prominent recommendation for a full disk image. VSS is optional file-level help only and is never described as a rollback of the partition table.
4. Dry-run output reviewed by the user before execute.
5. State journal written before each step so a crash can be diagnosed on next launch (diagnosis + guidance, not magical auto-repair).

**Testing rule:** all partition tests run on throw-away virtual disks (`diskpart` → `create vdisk` / VHDX). The agent must **never** target a physical disk. CI refuses to run partition tests unless the target is a mounted VHD.

### 8.7 Analytics & Settings

- Analytics: daily/weekly network usage from SQLite (physical vs tunnel), cleaner history, top processes by recorded traffic (when available).
- Settings: module kill-switches, theme, polling cadence presets, retention periods, adapter classification overrides, "start with Windows", tray behaviour.
- Settings are validated on load; invalid/missing values fall back to defaults and are repaired, never crash.

---

## 9. Persistence (SQLite)

- `rusqlite`, `PRAGMA journal_mode=WAL; synchronous=NORMAL; foreign_keys=ON; busy_timeout=5000;`
- **One dedicated writer thread** owns the write connection and receives batched commands over a bounded channel. Reads use separate read-only connections via `spawn_blocking`. (Connection pooling is unnecessary and adds memory.)
- Migrations: `PRAGMA user_version` + ordered, idempotent migration steps, each in a transaction, with a pre-migration backup copy of the DB file.
- Parameterised queries only; never string-formatted SQL.
- Corrupt DB → quarantine file (`*.corrupt-<ts>`), recreate, notify user; never crash-loop.

```sql
CREATE TABLE IF NOT EXISTS network_daily_usage (
    date           TEXT PRIMARY KEY,                 -- local date YYYY-MM-DD
    physical_rx    INTEGER NOT NULL DEFAULT 0,
    physical_tx    INTEGER NOT NULL DEFAULT 0,
    tunnel_rx      INTEGER NOT NULL DEFAULT 0,
    tunnel_tx      INTEGER NOT NULL DEFAULT 0,
    updated_at     INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS network_adapter_baseline (
    adapter_guid   TEXT PRIMARY KEY,
    class          TEXT NOT NULL,
    last_in        INTEGER NOT NULL,
    last_out       INTEGER NOT NULL,
    last_seen      INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS process_network_log (
    date           TEXT NOT NULL,
    process_name   TEXT NOT NULL,
    bytes_rx       INTEGER NOT NULL,
    bytes_tx       INTEGER NOT NULL,
    PRIMARY KEY (date, process_name)
);

CREATE TABLE IF NOT EXISTS cleaner_audit (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    ts             INTEGER NOT NULL,
    category       TEXT NOT NULL,
    path           TEXT NOT NULL,
    bytes          INTEGER NOT NULL,
    mode           TEXT NOT NULL                    -- recycle | delete
);
CREATE INDEX IF NOT EXISTS idx_cleaner_audit_ts ON cleaner_audit(ts);

CREATE TABLE IF NOT EXISTS app_settings (
    key            TEXT PRIMARY KEY,
    value          TEXT NOT NULL,
    updated_at     INTEGER NOT NULL
);
```

**Retention (pruned daily):** network daily 400 days, process log 90 days, cleaner audit 180 days. All values configurable.

---

## 10. Security Architecture

| Threat | Mitigation |
| :--- | :--- |
| Path traversal / junction abuse in cleaner | Allowlist roots, canonicalisation, reparse-point refusal, re-validation at execute time, two-phase commands |
| Arbitrary action via IPC | Typed DTOs, enums instead of free strings, length limits, `plan_id` pattern, minimal Tauri capabilities per window |
| XSS in webview (process names, command lines are untrusted text) | React escaping only; `dangerouslySetInnerHTML` forbidden; strict CSP |
| Privilege escalation through helper | Closed operation enum, per-session pipe + nonce + user-SID DACL, one-shot elevation |
| DLL planting | Load `nvml.dll`/system libs by absolute path or `LOAD_LIBRARY_SEARCH_SYSTEM32`; never from CWD |
| Vulnerable driver | No bundled kernel drivers; WinRing0 prohibited |
| Secrets leakage | Command lines never persisted/logged; log redaction; no telemetry upload |
| Supply chain | Pinned deps, `cargo audit`, `cargo deny`, `npm audit`, minimal dependency policy, lockfiles committed |
| Update/installer tampering | Code-signed binaries and installer; Tauri updater with signature verification |
| PID reuse / TOCTOU on kill | Creation-time check at execute |

**Tauri hardening:** capabilities limited to the commands we define (no `shell`, `fs`, or `http` plugins unless a slice requires them, justified in an ADR); CSP `default-src 'self'; script-src 'self'; connect-src ipc: http://ipc.localhost; font-src 'self'; img-src 'self' data:` (adjust only with justification); fonts and assets bundled locally; devtools disabled in release; no remote content; `withGlobalTauri` off.

---

## 11. Reliability & Error-Handling Standards

- Every fallible function returns `AppResult<T>`; the error enum is typed with `thiserror`. `anyhow` is allowed only at binary entry points/setup glue.
- **Crate lints:** `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing, clippy::todo, clippy::unimplemented, clippy::dbg_macro)]`; `#![forbid(unsafe_code)]` in every crate except `luminex-platform`. `clippy.toml` allows `unwrap`/`expect`/`panic`/indexing **in tests only**.
- All Win32 handles use RAII (`OwnedHandle` / `windows::core::Owned`); COM initialised per thread with a guard that uninitialises on drop.
- **Timeouts everywhere:** WMI/PDH/COM calls can hang. They run on dedicated threads with request/response channels and a deadline; a timed-out call degrades the module (`Degraded`), it does not block the app.
- Global panic hook logs the panic + backtrace; supervised tasks restart (§6).
- Frontend: top-level and per-feature React error boundaries; every view has loading, empty, error, and "module disabled" states.
- Graceful shutdown: cancel tokens → flush SQLite → release handles, with a hard 3 s ceiling.

**Observability:** `tracing` with a rolling file appender (size-capped, e.g. 5 × 2 MB), default level `info`, redaction helpers for paths/command lines, diagnostics export (zip) for bug reports.

---

## 12. Testing & Quality Gates

| Level | What |
| :--- | :--- |
| Unit | Pure logic: classifiers, path guard, PATH parser, hosts block editor, retention |
| Property | `proptest` on path guard (mixed case, `..`, 8.3 names, trailing dots/spaces, junctions), PATH round-trip |
| Integration | Real SQLite in temp dir; module lifecycle start/stop/restart; fault injection (panic, timeout) |
| Platform (Windows runner) | Port table against a test listener; interface counters; process kill on a spawned dummy process |
| Frontend | Vitest + Testing Library for stores/components; listener-cleanup tests |
| Soak | Memory/CPU sample over 10 min (CI smoke) and 8 h (manual before release) |
| Partition | VHDX-only (see §8.6) |

**Gate:** `scripts/verify.ps1` (fmt, clippy `-D warnings`, tests, `cargo audit`, `cargo deny`, `tsc --noEmit`, ESLint, Vitest, `npm audit`, forbidden-pattern scan). A slice is not done until it passes — see `.agents/rules/rules.md`.

---

## 13. UI/UX Design System (Windows 11 Native Desktop)

1. **Surfaces & Cards:** Calm neutral surfaces (Dark mode: `#0b0f19` canvas, `#111827` surface; Light mode: `#f8fafc` canvas, `#ffffff` surface). Rounded cards with 10–14px radius (`rounded-xl` / `rounded-2xl`), subtle 1px borders (`border-border`), and soft layered elevation shadows. Eliminates full-screen neon glare.
2. **Themes & Accents:**
   - Supported modes: **System Preference**, **Dark Mode**, and **Light Mode**.
   - Accents (Emerald `#10b981` / Orange `#f97316`) used strictly for interactive highlights, active indicators, status badges, and chart metrics.
   - Contrast ratio strictly >= 4.5:1 (WCAG AA) across all typography in both dark and light modes.
3. **Typography:**
   - UI Labels & Headings: Modern sans-serif font stack (`system-ui`, `"Segoe UI Variable Text"`, `"Segoe UI"`, `Inter`, `sans-serif`).
   - Numeric Readouts & Telemetry: Monospace font stack (`"Cascadia Code"`, `Consolas`, `monospace`) strictly reserved for numbers, byte sizes, network rates, PIDs, and LBA offsets.
4. **Data Visualisation:** Pure hand-crafted **SVG** gauges and 60-point sparklines with thin strokes (1.5–2px), subtle backdrop tracks, and soft gradient fills. Strictly zero external chart libraries.
5. **Accessibility:** Text contrast >= 4.5:1, visible focus rings (`focus-visible:ring-2`), full keyboard navigation, `prefers-reduced-motion` disabling transitions.
6. **Layout & Navigation:** Clean vertical left sidebar navigation with refined icons, friendly labels, and active-item indicator pill. Integrated custom title bar area with Windows 11 style controls.
7. **Micro-Interactions & Modals:**
   - Smooth 150–200ms transitions.
   - Clean skeleton loaders instead of crude spinners.
   - Actionable confirmation dialogs for destructive actions (kill, clean, hosts) displaying clear summaries and calm danger highlights.

---

## 14. Roadmap — Vertical Slices

Each slice is delivered end-to-end (platform → module → storage → IPC → UI → settings toggle → tests) and must pass its verification gate before the next begins (see `rules.md`).

| Slice | Name | Contents | Exit evidence (beyond `verify.ps1`) |
| :--- | :--- | :--- | :--- |
| S00 | Foundation | Workspace, lints, CI/verify script, `AppError`, settings store, module registry + supervisor, tray (destroy-window mode), single instance, design-system shell, memory-baseline spike, ADR template | Baseline numbers recorded; injected panic in a dummy module recovered |
| S01 | Telemetry | CPU/RAM live gauges (S01a), GPU via PDH + NVML (S01b), temps with honest labelling (S01c) | Kill-switch drops sampler; visible/hidden CPU targets met |
| S02 | Network Radar | Adapter classifier, physical vs tunnel streams, daily SQLite log, overrides | Verified with a VPN on/off: physical total ≈ real, no double count |
| S03 | Port Hunter | Socket table, process details, kill ladder, deny-list | Kill test on dummy process; PID-reuse test |
| S04 | Cleaner | Pipeline + guard + system junk + browser + dev caches + Docker via CLI | Property tests on guard; dry-run vs execute parity |
| S05 | Dev Toolkit | S05a node_modules sweeper, S05b PATH Doctor, S05c Hosts (needs helper), S05d Throttle Guard | Backup/undo proven; helper pipe security test |
| S06 | Analytics | Charts from SQLite, retention pruning | Soak shows bounded DB growth |
| S07 | Hardening & Release | Capabilities audit, CSP, signing, installer, updater, 8 h soak | Security checklist signed off |
| S08 | Partition (gated) | S08.0 feasibility spike + ADR → Tier 0 → Tier 1 | VHDX-only evidence; Tier 2 only if ADR approves |
| S10 | Cyber-Emerald Gaming HUD | Locked Dark Gaming UI (`#00ff88`), `shadcn/ui` (`Recharts`) radial & area gauges, remove debug cards | Build + visual check (`docs/V3-EXPANSION-PLAN.md`) |
| S11 | Multi-Stack Dev Sweeper | Safe stale `.next`, `target`, `dist`, `.turbo`, `.gradle` sweeper alongside `node_modules` | Two-phase preview/execute + Developer Shield tests |
| S12 | Claude 5x Key Switcher | 5+ KodeKloud keys, live `x-litellm-key-spend` radial meters, 1-click `~/.claude/settings.json` swap | Atomic backup + live API spend check via Rust IPC |
| S13 | AI Branding Studio | `learning-vault` + `git log` → Gemini Free + Haiku 5.5 → LinkedIn/FB/IG posts & Reel scripts | End-to-end generation + save to `CAREER-HUB` |
| S14 | Daily Hub & VPN Quota | Two-way `CAREER-HUB` task board + Azure/AWS 95 GB VPN quota gauges | Markdown sync + SSH read-only probe |

> **V3 Master Upgrade Specification:** See [`docs/V3-EXPANSION-PLAN.md`](./V3-EXPANSION-PLAN.md) for the complete December 2026 audit, Cyber-Emerald Gaming HUD token palette, `shadcn/ui` chart architecture, and S10–S14 implementation order.

---

## 15. Risk Register

| Risk | Likelihood | Impact | Mitigation |
| :--- | :--- | :--- | :--- |
| Memory targets unachievable with WebView2 | Medium | Medium | Tray = destroyed window; report webview separately; revisit target after S00 spike |
| VPN classification heuristics wrong for an unknown adapter | High | Low | Unknown class + user override |
| Cleaner deletes something valuable | Low | Critical | Allowlist + deny-list + preview + audit + Recycle Bin first |
| Partition operation corrupts a disk | Low | Critical | Tiering, gates, VHDX-only testing, Tier 2 out of scope |
| Sensor APIs unavailable on user's hardware | High | Low | Honest "N/A", no fabricated values |
| Defender flags hosts/PATH edits or helper | Medium | Medium | Sign binaries, document behaviour, minimal operations |

---

## Appendix A — Corrections from v1

| # | v1 statement | Problem | v2 resolution |
| :-- | :--- | :--- | :--- |
| 1 | "<= 35 MB active, < 15 MB in tray" | WebView2 runs in separate processes and dominates memory; a hidden webview stays alive | Targets split: Rust core vs webview; tray **destroys** the window; measured in S00 |
| 2 | "Canvas-rendered SVG wave gauges" | Canvas and SVG are different technologies | SVG gauges/sparklines |
| 3 | "WinPCap/ETW" for network | WinPCap abandoned; Npcap needs a driver; ETW needs admin | `GetIfTable2` for totals (no admin); ETW only via helper for per-process |
| 4 | Classify adapters with `IF_TYPE_PROP_VIRTUAL` only | Misses tunnel type, host-virtual adapters (WSL/Hyper-V/Docker double-count too) | Four-class model + `HardwareInterface` flag + overrides |
| 5 | Bounded `mpsc` "drops stale items automatically" | Bounded channels apply back-pressure; they don't drop | `watch` for latest value; `try_send` + drop counter elsewhere |
| 6 | `async fn` in `dyn`-used trait | Not dyn-compatible | `#[async_trait]` (or enum dispatch) |
| 7 | "Graceful SIGTERM" | Not a Windows concept | `WM_CLOSE` → wait → `TerminateProcess`, PID-reuse check, deny-list |
| 8 | Partition: shrink D, extend C via VDS | C can only extend into adjacent unallocated space; D's free space is at D's end | Tiered scope; Tier 2 (relocation) out of scope; Storage Management API instead of deprecated VDS |
| 9 | VSS snapshot as rollback | Shadow copies are on-volume, can be removed by resize, don't cover partition table | Partition-table backup off-disk + image recommendation |
| 10 | Custom cluster-shifting journal | Re-implements the most dangerous part of partition tools | Removed; diagnosis journal only |
| 11 | MSAcpi thermal zone / bundled LibreHardwareMonitor driver | ACPI zone ≠ CPU die; WinRing0 driver is vulnerable and blocklisted | Honest labelling; no bundled kernel driver; ADR-gated optional sidecar |
| 12 | ADL for AMD | Legacy | ADLX, optional |
| 13 | `node_modules` ">90 days untouched" | NTFS last-access unreliable | Git commit time / lockfile / source mtime; running-process and lockfile guards |
| 14 | PATH Doctor "optimises launch speed" | Overclaim; also risk of flattening `%VAR%` tokens | Preserve `REG_EXPAND_SZ`, backup/undo, honest claim |
| 15 | App implicitly needs admin | Running a GUI elevated is a security risk | `asInvoker` app + on-demand elevated helper with closed operation set |
| 16 | SQLite "connection pooling" | Unneeded; writer contention | Single writer thread + read connections; migrations, indexes, retention |
| 17 | `process_network_log` had no key/retention | Unbounded growth, duplicates | Composite PK, retention job |
| 18 | `AppError` serialised as a bare string | Frontend can't branch on error kind | Structured `IpcError { code, message, retryable }` |
| 19 | No security model | Cleaner/kill/hosts are high-impact | §10 threat table, Tauri capabilities, CSP, two-phase commands |
| 20 | No verification method | "Done" undefined | `rules.md` slice gate + `verify.ps1` |
