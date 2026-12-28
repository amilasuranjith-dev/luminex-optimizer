# Luminex Optimizer — Software Requirements Specification & Architecture (SRS)

* **Document version:** 3.1 (ground truth, rebuilt from source)
* **Last updated:** 2026-12-28
* **Code baseline:** `main` at `67d59b9` (slices S00–S14, SQLite migrations v1–v7)
* **Product:** Luminex Optimizer — Windows desktop command center for developers
* **Stack:** Tauri 2.12 · Rust 2021 · React 18 + TypeScript (strict) · Zustand 5 · Tailwind CSS 4 · Recharts · SQLite (WAL)

**How to read this document.** It describes what the code does today, not what it is meant to do. Where the two differ, the text carries an audit ID such as **A-03**, listed in [Appendix A](#appendix-a--known-deviations). `file:line` references are valid for the baseline commit above. A bare `main.rs`, `ai_hub.rs`, `ai_studio.rs`, `core/`, `modules/` or `storage/` path is under `src-tauri/src/`; `luminex-platform/` is under `crates/`.

---

## 1. System Overview & Architecture

Luminex runs as one unprivileged Windows process. A React interface in WebView2 talks to a Rust core through 55 typed Tauri commands (54 in release builds). Ten feature modules run under one supervisor and share one SQLite database. All Win32 calls live in one crate, `luminex-platform`.

```mermaid
flowchart TD
    subgraph WV["WebView2 (strict CSP, no network access)"]
        UI["React HUD<br/>11 views in src/features/*"] --> ST["Zustand stores<br/>12 in src/store/*"]
    end
    ST -->|"invoke(command, args)"| IPC["Tauri IPC<br/>src-tauri/src/ipc/mod.rs<br/>55 commands"]
    IPC --> MOD["Feature modules<br/>src-tauri/src/modules/*"]
    IPC --> SET["SettingsRepository<br/>core/settings.rs"]
    SET --> SUP["ModuleSupervisor<br/>core/supervisor.rs"]
    SUP -->|"start / stop / health"| MOD
    MOD --> PLAT["crates/luminex-platform<br/>only crate with unsafe Win32 code"]
    MOD --> DB[("SQLite WAL<br/>luminex.db, v7")]
    MOD -->|"HTTPS, rustls"| API["Gemini API<br/>Claude-compatible endpoint"]
    MOD -->|"argument vector, no shell"| SUB["git log / ssh"]
    MOD --> FS["Confined files<br/>core/safe_io.rs"]
    PLAT --> OS["Windows APIs, registry, hosts file"]
    HELP["crates/luminex-helper<br/>inert stub, never launched"]:::off
    classDef off stroke-dasharray: 4 4
```

### 1.1 Process and window lifecycle

| Stage | Behavior in code | Source |
| :--- | :--- | :--- |
| Start | Opens the database, falls back to an in-memory database if that fails, registers modules, applies kill-switches | `src-tauri/src/main.rs` |
| Single instance | A second launch focuses the running window | `tauri-plugin-single-instance` |
| Window | 1100×750, minimum 900×600, frameless, label `main` | `tauri.conf.json`, `main.rs:53-66` |
| Focus change | Telemetry samples every 1 s when focused and every 5 s when not | `main.rs:229`, `modules/telemetry.rs` |
| Close | The window is destroyed to free WebView2. **The process then exits instead of staying in the tray** (A-04) | `main.rs:231-242` |
| Tray | Menu with Show and Exit; no icon image is set (A-19) | `main.rs:156` |

### 1.2 Module contract

Every feature implements `LuminexModule` (`core/module.rs`): `id()`, `setting_key()`, `start(ctx)`, `stop()`, `health()`. `ModuleContext` carries a `CancellationToken` and a database handle. Health is one of `Disabled`, `Starting`, `Running`, `Degraded(reason)`, `Failed(reason)`.

`ModuleSupervisor::sync_with_settings` runs at startup and after every settings change. It starts enabled modules that are `Disabled` or `Starting`, and cancels and stops disabled ones. It does not restart `Failed` or `Degraded` modules (A-18).

### 1.3 Repository layout

| Path | Contents |
| :--- | :--- |
| `src/` | React interface: `features/`, `store/`, `components/`, generated `bindings/` (64 types) |
| `src-tauri/src/core/` | Errors, settings, supervisor, module trait, `safe_io`, `bounded_process` |
| `src-tauri/src/modules/` | One file per feature module |
| `src-tauri/src/storage/db.rs` | Schema, migrations, single writer thread, queries |
| `crates/luminex-platform/` | Win32 probes and pure logic; fakes behind the `test-fakes` feature |
| `crates/luminex-helper/` | Placeholder for a future elevated helper |

---

## 2. Non-Functional Requirements & Resource Budgets

| ID | Requirement | Mechanism in code | State |
| :--- | :--- | :--- | :--- |
| **NFR-01** | No panics in Rust | Crate headers deny `unwrap_used`, `expect_used`, `panic`, `indexing_slicing`; typed `AppError` / `IpcError` | Met. The headers omit `todo`, `unimplemented`, `dbg_macro` (A-30) |
| **NFR-02** | Unsafe code isolated | `forbid(unsafe_code)` in `src-tauri` and `luminex-helper` | Met |
| **NFR-03** | Webview has no network access; secrets masked | CSP `connect-src ipc:` only; HTTP runs in Rust; keys leave Rust masked | Met on screen. Keys are stored unencrypted (A-08) |
| **NFR-04** | A disabled module does nothing | Supervisor cancels tasks | **Partly met.** Background tasks stop, but seven modules still answer commands (A-03) |
| **NFR-05** | Destructive actions are previewed, then run by plan ID | Plan stores with expiry; audit rows | **Partly met.** Cleaner, sweeper and process stop comply. PATH and hosts do not (A-10, A-11); nested protected files are deleted (A-01) |
| **NFR-06** | Bounded memory | 60-sample rings, bounded channel (100), capped bodies and outputs | Met for memory. `telemetry_rollups` grows until pruned (A-29) |
| **NFR-07** | Fixed dark theme | `luminex-emerald` (default) or `luminex-orange` | Met |
| **NFR-08** | Quality gate passes | `scripts/verify.ps1`, 10 steps | **Not met on 2026-12-28:** 7 of 10 pass; three dependency audits fail (A-23) |

### 2.1 Resource budgets

| Metric | Target | Latest evidence |
| :--- | :--- | :--- |
| Rust process, window open | ≤ 35 MB | 24.5 MB (S00 report) and 31.2 MB (S07 report), both 2026-10-10. Not re-measured since S10–S14 |
| Tray mode, whole process tree | ≤ 20 MB | Not reachable today: closing the window ends the process (A-04) |
| Idle CPU, window visible | < 2% of one core | < 0.6% (S07 report). Not re-measured |
| Cold start to interactive | < 1.5 s | Not measured |

### 2.2 Limits enforced in code

| Area | Limits |
| :--- | :--- |
| Sampling | Telemetry 1 s / 5 s; network 1 s; sockets 2 s; analytics rollup 60 s |
| Buffers | 60 telemetry and 60 network samples; 100 queued database writes |
| Plans | Clean 10 min; artifact sweep 10 min; process stop 5 min |
| Artifact scan | 8 roots, depth 4, 500 candidates, size depth 6, idle threshold 1–3650 days |
| HTTP | Quota check 10 s and 4 KB; AI Studio 30 s and 256 KB; redirects refused |
| Subprocesses | `git` 10 s and 16 KB; `ssh` 12 s and 4 KB (see A-14 on timeouts) |
| Documents | 64 KB per file; 96 KB total AI context; 8 projects; 20 note files; 500 folder entries |

---

## 3. Security, Capability & Access Matrix

### 3.1 Tauri permissions

One capability file, `src-tauri/capabilities/default.json`, applies to window `main` only.

| Permission | Purpose |
| :--- | :--- |
| `core:default` | Tauri core defaults |
| `core:window:allow-start-dragging` | Frameless title bar |
| `core:window:allow-minimize`, `allow-toggle-maximize`, `allow-close` | Title bar buttons |

No filesystem, shell, HTTP or dialog plugin is exposed to the webview.

**CSP:** `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; connect-src ipc: http://ipc.localhost; font-src 'self'; img-src 'self' data:`

### 3.2 Process privilege

| Binary | Privilege | Abilities |
| :--- | :--- | :--- |
| `luminex-app` | Runs as the current user; never requests elevation | Everything in this document |
| `luminex-helper` | Not launched and not bundled | Defines `HelperOperation::{Ping, QueryStatus}`; `main` does nothing |

Because no elevation path exists, saving the hosts file fails unless the user starts Luminex as administrator (A-10).

### 3.3 Filesystem access

| Module | Reads | Writes or deletes | Guards |
| :--- | :--- | :--- | :--- |
| Cleaner | `%TEMP%`, `%WINDIR%\Temp`, `%LOCALAPPDATA%\CrashDumps`; Chrome, Edge and Brave caches; npm, pip and Gradle transform caches; `C:\SWSetup` | Deletes top-level children of those folders | Plan ID, Developer Shield, no reparse points |
| Dev Toolkit sweeper | `E:\Projects`, `%USERPROFILE%\Projects` by default | Deletes listed artifact folders | Artifact ID, project marker, idle check repeated at execution, Developer Shield |
| Dev Toolkit PATH | `HKCU\Environment\Path` | Same value, as `REG_EXPAND_SZ` | Backup in memory only (A-11) |
| Dev Toolkit hosts | System hosts file | Same file | `.bak` copy; no input validation (A-10) |
| AI Hub | `%USERPROFILE%\.claude\settings.json` | Same file | Unique backup, temp file + fsync + rename, refuses malformed JSON |
| AI Studio | `LEARNINGS.md` files in the notes folder, daily notes, project Git history | `<daily notes folder>\posts\*.md` | Size caps, no links, create-new only |
| Daily Hub | `TODAY.md`, `GOALS.md` in the daily notes folder | Same two files | Fixed names, unique backup, atomic replace, no links |

**Developer Shield** (`crates/luminex-platform/src/cleaner.rs:75`) refuses any path that contains one of these:

- `.git`, `.ssh`, `.gnupg`, `.claude`, or a name starting with `.env`
- `.aws`, `.azure`, `.kube`, `.npmrc`, `gradle.properties`, `settings.xml`
- Android SDK, `.android` or `avd` folders
- `.vhdx`, `.vmdk` or `.qcow2` files
- `C:\`, `C:\Windows`, `C:\Program Files`, `C:\Program Files (x86)` or `C:\Users` themselves

It checks the item's own path, **not the contents of a folder being deleted** (A-01).

### 3.4 Network and subprocess allowlist

| Destination | Used by | Rules |
| :--- | :--- | :--- |
| `https://generativelanguage.googleapis.com` | AI Studio step 1 | Fixed host; key sent in the `x-goog-api-key` header |
| Active Claude profile's base URL | AI Studio step 2 | HTTPS only; no credentials, query or fragment |
| Claude profile's base URL | AI Hub quota check | HTTPS, or HTTP only for exact `localhost` / `127.0.0.1` |
| `git` | AI Studio | Fixed arguments: `-C <dir> --no-pager log --oneline -n 20` (A-07) |
| `ssh` | Daily Hub | Fixed read-only remote command; `BatchMode=yes`, `StrictHostKeyChecking=yes`; validated host, port and user |

Both programs start from an argument vector, never a shell. No other outbound traffic exists.

### 3.5 Secret lifecycle

| Stage | Claude keys | Gemini key |
| :--- | :--- | :--- |
| Entry | Password field, sent once over IPC | Same |
| Storage | `claude_api_keys.api_key`, plain text (A-08) | `ai_studio_secrets.value`, plain text (A-08) |
| Display | First 5 and last 4 characters; `****` for 8 or fewer | Same |
| Use | Request header; written to Claude Code's `settings.json` on switch | Request header |
| Logs | Never logged | Never logged |
| Removal | Delete button, no confirmation (A-27) | Remove button |

SSH uses the user's own agent or key files. Luminex never reads or stores an SSH key.

---

## 4. Feature Specifications

Every feature below is merged to `main` and reachable in the interface.

| FR | Slice | Module ID | Kill-switch key | Default | Status |
| :--- | :--- | :--- | :--- | :--- | :--- |
| FR-00 | S00 | core | none | — | **LIVE** |
| FR-01 | S01 | `telemetry` | `enable_telemetry` | on | **LIVE** |
| FR-02 | S02 | `network_radar` | `enable_network_radar` | on | **LIVE** |
| FR-03 | S03 | `port_hunter` | `enable_port_hunter` | on | **LIVE** |
| FR-04 | S04 | `cleaner` | `enable_cleaner` | on | **LIVE** |
| FR-05 | S05 | `dev_toolkit` | `enable_dev_toolkit` | on | **LIVE** |
| FR-06 | S06 | `analytics` | `enable_analytics` | on | **LIVE** |
| FR-07 | S07 | security and release | none | — | **LIVE** |
| FR-08 | S08 | `partitioner` | `enable_partitioner` | **off** | **LIVE (Tier 0, read-only)** |
| FR-09 | S09 | UI shell v1 | none | — | **Replaced by FR-10** |
| FR-10 | S10 | UI shell | none | — | **LIVE** |
| FR-11 | S11 | `dev_toolkit` | `enable_dev_toolkit` | on | **LIVE** |
| FR-12 | S12 | `ai_hub` | `enable_ai_hub` | on | **LIVE** |
| FR-13 | S13 | `ai_studio` | `enable_ai_studio` | on | **LIVE**; default Gemini model must be changed (A-06) |
| FR-14 | S14 | `daily_hub` | `enable_daily_hub` | on | **LIVE** |

### FR-00 — Foundation

- **Files:** `main.rs`, `core/*`, `storage/db.rs`, `SettingsView.tsx`, `settingsStore.ts`, `App.tsx`, `ErrorBoundary.tsx`
- **Capabilities:** settings, module supervisor, tray, single instance, memory reading, module health.
- **Flow:** `update_setting` validates the key and value, writes to SQLite, reloads settings and syncs the supervisor.
- **Safety guards:** keys are allowlisted; booleans must be `true` or `false`; themes must be known.
- **Edge cases handled:** database open failure falls back to memory; a render error in one view shows a recovery card.
- **Deviations:** A-04, A-17, A-18, A-19, A-26.

### FR-01 — Telemetry

- **Files:** `modules/telemetry.rs`, `luminex-platform/src/telemetry.rs`, `DashboardView.tsx`, `telemetryStore.ts`
- **Capabilities:** CPU and RAM through `sysinfo`; load and temperature for the first NVIDIA GPU through NVML.
- **Flow:** the module samples into a 60-entry ring and a watch channel; the view polls the snapshot.
- **Edge cases handled:** CPU temperature is always reported as unavailable, never estimated.
- **Deviations:** without an NVIDIA GPU the load reads 0% and is labeled "PDH (Baseline)", although PDH is not used (A-25).

### FR-02 — Network Radar

- **Files:** `modules/network_radar.rs`, `luminex-platform/src/network.rs`, `NetworkView.tsx`, `networkStore.ts`
- **Capabilities:** per-adapter speed; adapters classified as `Physical`, `VpnTunnel`, `HostVirtual` or `Loopback`; daily totals with tunnel traffic kept separate from physical traffic.
- **Flow:** `GetIfTable2` every second, byte deltas, then a database upsert every 30 ticks and on stop.
- **Edge cases handled:** counter resets count as zero; the Win32 table is always freed.
- **Deviations:** A-21.

### FR-03 — Port Hunter

- **Files:** `modules/port_hunter.rs`, `luminex-platform/src/process.rs`, `PortsView.tsx`, `portsStore.ts`
- **Capabilities:** IPv4 and IPv6 TCP/UDP sockets with owning process; two-step process stop.
- **Flow:** `preview_kill_process(pid)` stores a plan; `execute_kill_process(plan_id, force, tree)` consumes it once.
- **Safety guards:**
  - PIDs 0 and 4, Luminex itself and named system processes are refused.
  - Creation time must match within 100 ms; an unknown identity is refused.
  - Direct children are recorded at preview and checked again.
- **Deviations:** the "close normally" option also ends the process by force after 1.5 s (A-12); some secret formats stay visible in command lines (A-09).

### FR-04 — Cleaner

- **Files:** `modules/cleaner.rs`, `luminex-platform/src/cleaner.rs`, `CleanerView.tsx`, `cleanerStore.ts`
- **Capabilities:** scans four categories (`SystemJunk`, `BrowserCaches`, `DevCaches`, `OemLeftovers`), then runs a dry run or a permanent delete.
- **Safety guards:**
  - Only children of fixed folders can be listed, never the folders themselves.
  - Plans are single-use and expire after 10 minutes.
  - Selections are matched against the stored plan.
  - The view starts in dry-run mode and asks for confirmation before deleting.
- **Edge cases handled:** files in use are skipped; a half-finished folder removal is audited as `partial`.
- **Deviations:** A-01, A-20.

### FR-05 — Dev Toolkit

- **Files:** `modules/dev_toolkit.rs`, `luminex-platform/src/dev_toolkit.rs`, `DevToolsView.tsx`, `devToolsStore.ts`
- **Capabilities:**
  - PATH Doctor: missing, duplicate and shadowed entries for the user PATH, with undo.
  - Hosts profiles: managed blocks between `# >>> luminex:<name>` and `# <<< luminex:<name>`.
  - Build monitor: lists running build tools.
- **Safety guards:** `%VAR%` references are preserved; other hosts content is kept.
- **Deviations:** A-10, A-11, A-25.

### FR-06 — Analytics

- **Files:** `modules/analytics.rs`, `luminex-platform/src/analytics.rs`, `AnalyticsView.tsx`, `analyticsStore.ts`
- **Capabilities:** network, cleanup and system trends; CSV and JSON export; manual pruning followed by `VACUUM`.
- **Flow:** one row per minute goes to `telemetry_rollups` from the telemetry snapshot.
- **Safety guards:** trend queries are limited to 1–365 days and 1–1000 rows; CSV follows RFC 4180.
- **Deviations:** A-20, A-29.

### FR-07 — Security & Release

- **Files:** `tauri.conf.json`, `capabilities/default.json`, `Cargo.toml`, `deny.toml`, `scripts/verify.ps1`
- **Capabilities:** minimal permissions, strict CSP, hardened release profile, dependency audits.
- **State:** `cargo check --release` succeeds. The dependency audits currently fail (A-23).

### FR-08 — Partition (Tier 0)

- **Files:** `modules/partition.rs`, `luminex-platform/src/partition.rs`, `PartitionView.tsx`, `partitionStore.ts`
- **Capabilities:** disk layout view, safety report, space-transfer simulation. Nothing is ever written to a disk (ADR 0003).
- **Deviations:** the layout is estimated from volume sizes, not read from the partition table. BitLocker, dirty-bit and pending-reboot results are fixed values. **Do not rely on this screen for real partition work** (A-05).

### FR-09 — UI Redesign v1

Delivered on 2026-10-11 and replaced by FR-10. No separate code remains.

### FR-10 — Cyber-Emerald HUD

- **Files:** `Navigation.tsx`, `Header.tsx`, `components/charts/*`, `components/ui/*`, `themeStore.ts`, `index.css`
- **Capabilities:** 11 tabs; gauge, area, bar and donut charts. Animations are off for charts that update live.
- **Edge cases handled:** gauges show `N/A` for missing values; empty charts show a message.
- **Deviations:** A-33. `Sparkline.tsx` and `SvgGauge.tsx` are no longer used.

### FR-11 — Multi-Stack Artifact Sweeper

- **Files:** `modules/dev_toolkit.rs`, `luminex-platform/src/artifacts.rs`, `DevToolsView.tsx`, `artifactGroups.ts`, `devToolsStore.ts`
- **Capabilities:** finds idle build folders beside a matching project file:

| Folder | Required beside it |
| :--- | :--- |
| `node_modules`, `.next`, `.turbo`, `.vite`, `dist` | `package.json` |
| `build` | `package.json` or a Gradle file |
| `target` | `Cargo.toml` |
| `.gradle` | A Gradle file |

- **Flow:** `preview_artifact_sweep` stores a plan with IDs; `execute_artifact_sweep` accepts IDs only and re-checks marker, idle time, links and Shield for each folder.
- **Edge cases handled:** projects with unknown activity are never listed; a dry run keeps the plan, a real run consumes it.
- **Deviations:** the list silently reloads with a 14-day limit after each run (A-02); hand-written `build` or `dist` folders look like artifacts (A-24); protected files inside a folder are deleted (A-01).

### FR-12 — Claude Key Switcher (AI Hub)

- **Files:** `modules/ai_hub.rs`, `AiHubView.tsx`, `aiHubStore.ts`
- **Capabilities:** stores labeled keys, checks remaining budget, switches Claude Code to a chosen key or to the one with the most budget left.
- **Flow:** a one-token `POST /v1/messages` request reads `x-litellm-key-spend`. Switching writes `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_BASE_URL`, `ANTHROPIC_MODEL` and `model` to Claude Code's `settings.json`.
- **Status rules:** ≤ 10% left is `Exhausted`, ≤ 25% is `Warning`, otherwise `Healthy`; 422 is `Exhausted`; 401 and 403 are `Invalid`; anything else is `Error`.
- **Safety guards:** backups never overwrite each other; malformed JSON is refused; label, email, URL and budget are validated.
- **Deviations:** A-08, A-15, A-27.

### FR-13 — AI Writing Studio

- **Files:** `modules/ai_studio.rs`, `core/safe_io.rs`, `core/bounded_process.rs`, `AiStudioView.tsx`, `aiStudioStore.ts`
- **Capabilities:** gathers notes and Git history, condenses them with Gemini (step 1), writes LinkedIn, social and Reel drafts with Claude (step 2), and saves them as Markdown.
- **Flow:** `preview_ai_studio_context` → `run_ai_studio_stage1` (up to 1200 tokens) → `run_ai_studio_stage2` (up to 2000 tokens) → `save_ai_studio_draft`.
- **Languages:** English and Singlish, which the prompt defines as Singapore English (`ai_studio.rs:733-734`).
- **Safety guards:** the user can preview the text before it is sent; provider error bodies are not shown; draft names are sanitized and never overwrite.
- **Deviations:** the default model `gemini-2.0-flash` was shut down on 2026-06-01, so step 1 cannot work until another model is entered (A-06). Also A-07, A-14, A-28.

### FR-14 — Daily Hub & VPN Quota

- **Files:** `modules/daily_hub.rs`, `core/safe_io.rs`, `DailyHubView.tsx`, `dailyHubStore.ts`
- **Capabilities:** edits `TODAY.md`, toggles checkboxes in `GOALS.md`, and reads VPN traffic totals over SSH on request.
- **Flow:** the SSH check runs one fixed read-only SQLite query against the server's `client_traffics` table and stores the total in decimal GB.
- **Safety guards:** two fixed file names; files over 64 KB cannot be saved; each write makes a unique backup; changing a server's address clears its old reading.
- **Edge cases handled:** missing files, truncated files and unreachable servers each show their own state.
- **Deviations:** A-13, A-14, A-31. A live SSH check has not been verified.

---

## 5. IPC Command Catalog

Generated from `src-tauri/src/ipc/mod.rs`. Registered, defined and UI-called commands match exactly: 55 of 55.

**Guard column:** *Module check* means the module refuses the call while disabled. *None* means the command still runs while the module is off (A-03). Every command returns `Result<Output, IpcError>`, where `IpcError` is `{ code, message, retryable }`.

| Command Name | Module | Input DTO | Output DTO | Security / Kill-Switch Guard |
| :--- | :--- | :--- | :--- | :--- |
| `get_settings` | core | — | `AppSettings` | Read-only |
| `update_setting` | core | `key: String, value: String` | `()` | Key and value allowlist |
| `get_modules_health` | core | — | `Vec<(String, ModuleHealth)>` | Read-only |
| `trigger_fault_injection` | `dummy_test` | — | `()` | Debug builds only |
| `get_memory_baseline` | core | — | `usize` | Read-only |
| `get_telemetry_snapshot` | `telemetry` | — | `Option<TelemetrySnapshot>` | None; empty while off |
| `get_telemetry_history` | `telemetry` | — | `Vec<TelemetrySnapshot>` | None |
| `get_network_snapshot` | `network_radar` | — | `Option<NetworkSnapshot>` | None; empty while off |
| `get_network_history` | `network_radar` | — | `Vec<NetworkSnapshot>` | None |
| `get_daily_network_usage` | `network_radar` | `date: String` | `Option<DailyNetworkUsage>` | None; database read |
| `refresh_socket_table` | `port_hunter` | — | `Vec<SocketEntry>` | None |
| `preview_kill_process` | `port_hunter` | `pid: u32` | `KillPreviewResponse` | None; protected-process check |
| `execute_kill_process` | `port_hunter` | `plan_id: String, force: bool, tree: bool` | `KillExecutionResult` | None; plan ID and identity check |
| `preview_clean_plan` | `cleaner` | `categories: Vec<CleanCategory>` | `CleanPreviewResponse` | None; fixed folders |
| `execute_clean_plan` | `cleaner` | `plan_id: String, selected_paths: Vec<String>, dry_run: bool` | `CleanExecutionReport` | None; plan ID and Shield |
| `get_cleaner_audit_history` | `cleaner` | `limit: usize` | `Vec<CleanerAuditEntry>` | None |
| `diagnose_path` | `dev_toolkit` | — | `PathDoctorReport` | None |
| `apply_path_clean` | `dev_toolkit` | `proposed_path: String` | `()` | **None; text not validated** (A-11) |
| `rollback_path` | `dev_toolkit` | — | `String` | None; in-memory backup |
| `get_hosts_profiles` | `dev_toolkit` | — | `Vec<HostsProfile>` | None |
| `save_hosts_profiles` | `dev_toolkit` | `profiles: Vec<HostsProfile>` | `()` | **None; fields not validated** (A-10) |
| `preview_artifact_sweep` | `dev_toolkit` | `search_roots: Vec<String>, staleness_days: u32` | `ArtifactPreview` | None; root validation |
| `execute_artifact_sweep` | `dev_toolkit` | `plan_id: String, artifact_ids: Vec<String>, dry_run: bool` | `CleanExecutionReport` | None; plan ID, re-check, Shield |
| `get_build_throttle_status` | `dev_toolkit` | — | `BuildThrottleStatus` | None |
| `get_analytics_summary` | `analytics` | — | `AnalyticsSummary` | None |
| `get_network_trends` | `analytics` | `days: u32` | `Vec<NetworkTrendPoint>` | None; 1–365 |
| `get_cleaner_trends` | `analytics` | `days: u32` | `Vec<CleanerTrendPoint>` | None; 1–365 |
| `get_system_trends` | `analytics` | `limit: u32` | `Vec<SystemTrendPoint>` | None; 1–1000 |
| `prune_analytics` | `analytics` | `network_days: u32, cleaner_days: u32, telemetry_days: u32` | `PruneResult` | None; no minimum (A-29) |
| `export_analytics` | `analytics` | `format: String` | `String` | None; `csv` or `json` |
| `get_disk_layouts` | `partitioner` | — | `Vec<DiskLayout>` | None; read-only |
| `get_preflight_report` | `partitioner` | — | `PartitionPreflightReport` | None; read-only |
| `simulate_transfer_feasibility` | `partitioner` | `disk_index: u32, source_partition: Option<String>, target_partition: String, requested_bytes: u64` | `FeasibilityDryRunResult` | None; simulation only |
| `list_claude_keys` | `ai_hub` | — | `Vec<ClaudeKeyProfile>` | Module check; masked |
| `upsert_claude_key` | `ai_hub` | `input: ClaudeKeyInput` | `ClaudeKeyProfile` | Module check; validated |
| `delete_claude_key` | `ai_hub` | `key_id: String` | `bool` | Module check |
| `check_api_key_quota` | `ai_hub` | `key_id: String` | `ClaudeQuotaProbeResult` | Module check |
| `activate_claude_key` | `ai_hub` | `key_id: String` | `ClaudeSwitchResult` | Module check; backup |
| `auto_switch_healthiest_claude_key` | `ai_hub` | — | `ClaudeSwitchResult` | Module check; backup |
| `get_ai_studio_status` | `ai_studio` | — | `AiStudioStatus` | Module check; masked |
| `save_ai_studio_config` | `ai_studio` | `input: AiStudioConfig` | `AiStudioConfig` | Module check; validated |
| `save_gemini_key` | `ai_studio` | `input: GeminiKeyInput` | `AiStudioStatus` | Module check; masked |
| `preview_ai_studio_context` | `ai_studio` | `projects: Vec<String>` | `ContextPreview` | Module check; path checks |
| `run_ai_studio_stage1` | `ai_studio` | `projects: Vec<String>` | `CompressedHooks` | Module check; path checks |
| `run_ai_studio_stage2` | `ai_studio` | `input: StudioGenerateInput` | `StudioDraft` | Module check; size cap |
| `list_ai_studio_drafts` | `ai_studio` | — | `Vec<StudioDraft>` | Module check; newest 50 |
| `save_ai_studio_draft` | `ai_studio` | `input: SaveDraftInput` | `SaveDraftResult` | Module check; confined folder |
| `get_daily_hub_status` | `daily_hub` | — | `DailyHubStatus` | None by design: reports whether the module is on |
| `get_daily_focus` | `daily_hub` | — | `DailyFocus` | Module check; confined file |
| `save_today` | `daily_hub` | `text: String` | `DailyFocus` | Module check; 64 KB, backup |
| `get_goals` | `daily_hub` | — | `GoalsResponse` | Module check; confined file |
| `toggle_goal` | `daily_hub` | `line_index: u32` | `GoalsResponse` | Module check; backup |
| `list_vpn_servers` | `daily_hub` | — | `Vec<VpnServer>` | Module check |
| `save_vpn_server` | `daily_hub` | `input: VpnServerInput` | `VpnServer` | Module check; existing IDs only |
| `probe_vpn_server` | `daily_hub` | `server_id: String` | `VpnServer` | Module check; fixed command |

**Error codes** (`core/error.rs`): `DATABASE_ERROR`, `IO_ERROR` and `MODULE_ERROR_<ID>` are retryable. `PLATFORM_ERROR`, `VALIDATION_ERROR`, `SERIALIZATION_ERROR` and `INTERNAL_ERROR` are not.

---

## 6. Database Schema Reference

- **Location:** `%APPDATA%\LuminexOptimizer\luminex.db`
- **Pragmas:** WAL, `synchronous=NORMAL`, `foreign_keys=ON`, `busy_timeout=5000`
- **Writes:** one writer thread behind a bounded queue of 100. Reads open their own connection.
- **Migrations:** each version runs in its own transaction and then sets `PRAGMA user_version`, so a repeat start changes nothing. All values are bound parameters.

| Version | Table | Key columns | Index | Retention |
| :--- | :--- | :--- | :--- | :--- |
| v1 | `app_settings` | `key` PK, `value`, `updated_at` | PK | Permanent |
| v2 | `network_daily_usage` | `date` PK, `physical_in_bytes`, `physical_out_bytes`, `tunnel_in_bytes`, `tunnel_out_bytes`, `last_updated_ms` | PK | Manual prune |
| v3 | `cleaner_audit` | `id` PK, `timestamp_ms`, `category`, `path`, `bytes_freed`, `mode`, `success` | `idx_cleaner_audit_time` | Manual prune |
| v4 | `telemetry_rollups` | `id` PK, `timestamp_ms`, `cpu_percent`, `ram_percent`, `gpu_percent` | `idx_telemetry_rollups_time` | Manual prune; up to 1,440 rows a day |
| v5 | `claude_api_keys` | `id` PK, `label`, `account_email`, `base_url`, `api_key`, `default_model`, `budget_usd` (0.50), `last_spend_usd`, `last_remaining_pct`, `last_status`, `last_checked_ms`, `is_active`, `created_at`, `updated_at` | PK | Until deleted |
| v5 | `claude_switch_audit` | `id` PK, `timestamp_ms`, `key_id`, `settings_path`, `backup_path`, `success` | PK | Never pruned or shown (A-29) |
| v6 | `ai_studio_secrets` | `name` PK, `value`, `updated_at` | PK | Until removed |
| v6 | `ai_studio_posts` | `id` PK, `created_at_ms`, `language`, `platform`, `content_json` | PK | Newest 100 kept |
| v7 | `vpn_servers` | `id` PK, `label`, `host`, `port` (22), `ssh_user`, `monthly_cap_gb` (95.0), `last_used_gb`, `last_checked_ms`, `last_error` | PK | Two seeded rows: `azure-pune`, `aws-sydney` |

`cleaner_audit.mode` is `dry_run`, `permanent` or `partial`. Sweeper rows use the category `DevArtifact:<label>`.

---

## 7. Configuration & Build Reference

### 7.1 Settings

| Key | Default | Notes |
| :--- | :--- | :--- |
| `theme` | `luminex-emerald` | Or `luminex-orange` |
| `start_in_tray` | `false` | Saved but never read (A-19) |
| `enable_telemetry`, `enable_network_radar`, `enable_port_hunter`, `enable_cleaner`, `enable_dev_toolkit`, `enable_analytics`, `enable_ai_hub`, `enable_ai_studio`, `enable_daily_hub` | `true` | Kill-switches |
| `enable_partitioner` | `false` | Kill-switch, off by default |
| `enable_dummy_test` | `true` | The module exists only in debug builds |
| `career_hub.root` | Built-in path (A-31) | Edited in AI Studio, used by AI Studio and Daily Hub |
| `ai_studio.learning_vault` | Built-in path (A-31) | Notes folder |
| `ai_studio.gemini_model` | `gemini-2.0-flash` | Shut down by the provider (A-06) |
| `ai_studio.projects` | empty | JSON list of folders |

### 7.2 Build files

| File | Key facts |
| :--- | :--- |
| `src-tauri/tauri.conf.json` | Identifier `com.luminex.optimizer`, version 0.1.0, all bundle targets, one window |
| `Cargo.toml` (release) | `panic="unwind"`, `opt-level=3`, `lto="thin"`, `codegen-units=1`, `strip=true` |
| `.cargo/config.toml` | Local, git-ignored: moves the build folder to another drive |
| `src-tauri/src/main.rs` | No console window in release builds |
| `vite.config.ts` | Port 1420; source maps only when `TAURI_DEBUG` is set |
| `tsconfig.json`, ESLint | Strict types; `no-explicit-any`, `no-eval`, `no-console` |
| `deny.toml` | License allowlist; two advisory exceptions that no longer match any dependency |

### 7.3 Quality gate

`pwsh -ExecutionPolicy Bypass -File scripts/verify.ps1` runs ten steps. `-Quick` skips the three audits and is not enough for a release.

| Step | Check | Result on 2026-12-28 |
| :--- | :--- | :--- |
| 1 | `cargo fmt --check` | Pass |
| 2 | `cargo clippy -D warnings` | Pass |
| 3 | `cargo test` | Pass: 88 app and 84 platform tests; 75 of these 172 only export bindings |
| 4 | `cargo audit` | **Fail:** 4 vulnerabilities |
| 5 | `cargo deny check` | **Fail:** `serde_json` advisories |
| 6 | `tsc --noEmit` | Pass |
| 7 | `eslint` | Pass |
| 8 | `vitest` | Pass: 42 tests in 9 files |
| 9 | `npm audit` (high and above) | **Fail:** development packages only |
| 10 | Forbidden patterns | Pass |

`cargo check --release --workspace` also passes.

---

## 8. Extensibility Blueprint (S15 and later)

### 8.1 Checklist

1. **Plan.** Assign `FR-NN` / `S<NN>` and write `docs/slices/S<NN>-<name>.md`.
2. **Module.** Add `src-tauri/src/modules/<feature>.rs` implementing `LuminexModule`. Track every spawned task and end it on cancellation.
3. **Kill-switch.** Add `enable_<feature>` to `AppSettings` (field, default, load, update), `sync_with_settings`, and `SettingsView.tsx`.
4. **Guard every public method** with `ensure_running()`, and add a test that calls each command while the module is off.
5. **Storage.** Add the next `user_version` step in its own transaction. Bind all values. Define retention at the same time.
6. **IPC.** Derive `TS` on every DTO, then register the command in `ipc/mod.rs` and `main.rs`. Run `cargo test` to regenerate bindings.
7. **Destructive actions.** Use preview → plan ID → execute. Accept only IDs from the interface, re-check at execution, back up and audit.
8. **Blocking work** (files, SQLite, processes, Win32) goes through `run_blocking`.
9. **Interface.** Add a store that formats `IpcError` correctly, and a view with Loading, Empty, Error and Disabled states. Register the tab in `Navigation.tsx` and `App.tsx`.
10. **Verify.** Pass the full gate, then update this document and `docs/PROGRESS.md`.

### 8.2 Command template

```rust
// modules/<feature>.rs
pub async fn do_thing(&self, id: &str) -> AppResult<ThingResult> {
    self.ensure_running()?;
    let id = validate_id(id)?;
    let db = self.db.clone();
    run_blocking(move || db.load_thing(&id)).await
}

// ipc/mod.rs
#[tauri::command]
pub async fn do_thing(id: String, state: State<'_, AppState>) -> Result<ThingResult, IpcError> {
    state.feature_module.do_thing(&id).await.map_err(IpcError::from)
}
```

### 8.3 Candidate backlog

- [ ] **FR-15:** Docker disk usage through the `docker_engine` named pipe.
- [ ] **FR-16:** Guided WSL2 disk compaction.
- [ ] **FR-17:** Performance presets for sampling speed.
- [ ] **FR-18:** Reserved.

---

## Appendix A — Known Deviations

Found in the audit of 2026-12-28. "Reproduced" means the behavior was observed, not only read in code. No application code was changed during the audit.

| ID | Severity | Deviation | Main evidence |
| :--- | :--- | :--- | :--- |
| **A-01** | High | Developer Shield ignores a folder's contents, so nested `.git` and `.env` files are deleted. Reproduced | `luminex-platform/src/cleaner.rs:388`, `luminex-platform/src/artifacts.rs:285` |
| **A-02** | High | After any sweep the list reloads with a 14-day limit and selects everything; real deletion has no confirmation | `devToolsStore.ts:152,165,222`, `DevToolsView.tsx:255` |
| **A-03** | High | Seven modules answer commands while off, and the interface does not load saved switches at startup | `modules/cleaner.rs:42`, `SettingsView.tsx:25`, `PartitionView.tsx:17-39` |
| **A-04** | High | Closing the window ends the process, so tray mode does not work. Reproduced | `main.rs:231-242,305-308` |
| **A-05** | High | Disk layout is estimated and safety results are fixed values. Reproduced: 3 partitions shown, 6 present | `luminex-platform/src/partition.rs:258-338,378-386` |
| **A-06** | High | Default Gemini model was shut down on 2026-06-01 | `ai_studio.rs:26` |
| **A-07** | Medium | `git log` honors a repository's own settings, which can start a program. Reproduced | `ai_studio.rs:426-434` |
| **A-08** | Medium | API keys are stored unencrypted, and `settings.json` backups with tokens accumulate | `storage/db.rs:471,508`, `ai_hub.rs:302-329` |
| **A-09** | Medium | Several secret formats are not hidden in command lines. Reproduced | `luminex-platform/src/process.rs:75` |
| **A-10** | Medium | Hosts entries are not validated, failed saves still look saved, and one backup is overwritten | `modules/dev_toolkit.rs:234-250`, `devToolsStore.ts:347-421` |
| **A-11** | Medium | PATH accepts any text, a failed read looks like an empty PATH, and the backup is lost on exit | `modules/dev_toolkit.rs:177-201`, `luminex-platform/src/dev_toolkit.rs:402-414` |
| **A-12** | Medium | "Close normally" ends in a forced stop, and children are matched by parent PID only | `luminex-platform/src/process.rs:157,920-939` |
| **A-13** | Medium | `TODAY.md` can be saved as empty if loading failed; goals toggle by line number only | `DailyHubView.tsx:186-204`, `modules/daily_hub.rs:196-211` |
| **A-14** | Medium | Subprocess timeouts can be exceeded (1 s took 7.2 s, reproduced), and turning a module off does not cancel running requests | `core/bounded_process.rs:56-77` |
| **A-15** | Medium | A reply without spend data counts as 100% left; every 422 counts as used up | `ai_hub.rs:665-678,710-717` |
| **A-16** | Medium | Eight stores show backend errors as "[object Object]" | `portsStore.ts:120`, `cleanerStore.ts:161` |
| **A-17** | Medium | Some failures are invisible: process preview, settings changes, key dialog errors, module health | `PortsView.tsx:335-341`, `SettingsView.tsx:17` |
| **A-18** | Medium | `Degraded` never clears, failed modules are not restarted, and a fast off/on can leave a module marked off | `modules/telemetry.rs:100-119`, `core/supervisor.rs:62-75` |
| **A-19** | Medium | "Start in the background" has no effect, and the tray icon has no image | `core/settings.rs:62`, `main.rs:156` |
| **A-20** | Medium | Dry runs count as space saved, and sweeper rows appear as "Old installer files" | `modules/cleaner.rs:161-167`, `storage/db.rs:1054-1059` |
| **A-21** | Medium | Daily totals roll over at UTC midnight, count traffic from while the module was off, and lose data on a failed write | `modules/network_radar.rs:129-182,270` |
| **A-22** | Medium | File, process and SQLite work runs on async worker threads in several modules | `modules/port_hunter.rs:200`, `luminex-platform/src/cleaner.rs:312-442` |
| **A-23** | Medium | Three dependency audits fail; `serde_json` ships in the Windows build | `Cargo.lock`, `package-lock.json` |
| **A-24** | Medium | Any `build` or `dist` beside a project file counts as an artifact, and idle time uses few signals | `luminex-platform/src/artifacts.rs:102-148` |
| **A-25** | Medium | Missing GPU data shows as 0%, and processor speed is always 100% | `luminex-platform/src/telemetry.rs:283-289`, `luminex-platform/src/dev_toolkit.rs:554-597` |
| **A-26** | Low | If settings cannot be read, most modules default to on | `core/settings.rs:57-97` |
| **A-27** | Low | Key deletion has no confirmation, the active flag is not set in a transaction, and unchecked keys chart as 0% | `AiHubView.tsx:109,117,457`, `storage/db.rs:814-830` |
| **A-28** | Low | AI Studio: cut-off replies go unnoticed, notes are not checked for secrets, and saving a key discards unsaved folder edits | `ai_studio.rs:321-330`, `AiStudioView.tsx:161-168` |
| **A-29** | Low | No automatic retention for rollups, switch audit or backups; pruning has no minimum | `modules/analytics.rs:42-49` |
| **A-30** | Low | Hardening gaps: NVML loaded by name, PID checked before the handle opens, empty selection means all, incomplete lint headers | `luminex-platform/src/telemetry.rs:209-214`, `luminex-platform/src/process.rs:860-884`, `modules/cleaner.rs:133` |
| **A-31** | Low | Personal folder paths and server addresses are built into the source | `core/safe_io.rs:13`, `ai_studio.rs:25`, `storage/db.rs:549,554` |
| **A-32** | Low | Config clean-up: unused `plugin-shell`, missing `vite.svg`, no `.gitattributes`, looser CSP and `deny.toml` than possible | `package.json`, `index.html`, `deny.toml` |
| **A-33** | Low | Interface polish: fixed "5" badge and "Online" label, force option stays ticked, history without dates | `Navigation.tsx`, `PortsView.tsx:53-54`, `CleanerView.tsx:205` |
| **A-34** | Info | The helper is a stub, and browser-preview sample data ships in the release bundle | `crates/luminex-helper/src/main.rs`, `partitionStore.ts` |
