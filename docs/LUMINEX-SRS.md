# Luminex Optimizer — Software Requirements Specification (SRS) & Living Feature Registry

* **Document Version:** 3.0 (Living Specification)
* **Last Updated:** 2026-12-05
* **Product:** Luminex Optimizer — Windows Native Developer & Hardware Command Center
* **Stack:** Tauri 2 · Rust (`#![forbid(unsafe_code)]` in app layer) · React 18 + TypeScript (Strict) · Tailwind CSS v4 · `shadcn/ui` + Recharts · SQLite WAL (`luminex.db`)

---

## 1. Purpose & Product Vision

Luminex Optimizer is a lightweight, crash-proof, Windows-native desktop command center engineered specifically for software developers. It unifies real-time hardware telemetry, VPN-aware network monitoring, zombie port cleanup, SDK-safe disk sweeping, environment tooling, and AI developer workflow automation (Claude Code 5x API key management, personal branding studio, daily focus hub) inside a single **Cyber-Emerald Gaming HUD** with strict security boundaries and zero background bloat when modules are disabled.

---

## 2. Core Non-Functional & Security Requirements

| ID | Requirement | Enforced Mechanism |
| :--- | :--- | :--- |
| **NFR-01** | **Zero-Crash Rust Runtime** | `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]` across all crates; typed `AppError`/`IpcError`. |
| **NFR-02** | **Strict Unsafe Isolation** | `#![forbid(unsafe_code)]` in `src-tauri` and `luminex-helper`; Win32/COM FFI isolated solely inside `crates/luminex-platform` with `// SAFETY:` proofs. |
| **NFR-03** | **Strict CSP & Zero Secret Leaks** | `default-src 'self'` in Tauri WebView; all external HTTPS calls run in Rust (`reqwest` with `rustls-tls`); API keys masked in UI and never logged. |
| **NFR-04** | **Module Kill-Switches (0% Idle)** | Every module implements `LuminexModule` (`start`/`stop` with `CancellationToken`) under `ModuleSupervisor`. Disabling a module stops all tasks and releases handles. |
| **NFR-05** | **Destructive Safety Protocol** | Allowlist-first, deny-list-wins (Developer Shield), two-phase `Preview -> Plan Token -> Execute`, atomic backups (`.bak`), immutable SQLite audit logs. |
| **NFR-06** | **Bounded Memory & Low Footprint** | Fixed 60-point ring buffers, bounded channels only, tray destroy-window lifecycle (`<= 35 MB` active, `<= 20 MB` tray). |
| **NFR-07** | **Locked Cyber-Emerald HUD** | Permanent dark mode (`#05080d` void canvas, `#0a101a` glass panels, `#00ff88` neon emerald, `#06b6d4` cyan, `#f59e0b` amber, `#ef4444` crimson). |
| **NFR-08** | **Automated Quality Gate** | Every change must pass `scripts/verify.ps1` (`cargo fmt`, `clippy -D warnings`, `cargo test`, `cargo audit`, `cargo deny`, `tsc`, `eslint`, `vitest`, `npm audit`, forbidden patterns). |

---

## 3. Master Feature Registry (All Features)

### 3.1 Implemented Features

| Feature ID | Slice | Module ID / Setting Key | Status | Summary & Core Capabilities |
| :--- | :---: | :--- | :---: | :--- |
| **FR-00** | **S00** | `supervisor` / `start_in_tray` | **LIVE** | Tokio module supervisor, SQLite WAL with schema migrations (`v1`–`v5`), system tray destroy-window lifecycle, Win32 working-set baseline diagnostics. |
| **FR-01** | **S01** | `telemetry` / `enable_telemetry` | **LIVE** | 1Hz CPU & RAM telemetry (`sysinfo`), GPU engine (`PDH` + dynamic `nvml.dll`), honest CPU/GPU thermal sensor reporting, unfocused throttling, 60s ring buffer. |
| **FR-02** | **S02** | `network_radar` / `enable_network_radar` | **LIVE** | Native `GetIfTable2` adapter classification (`Physical`, `VpnTunnel`, `HostVirtual`, `Loopback`), physical vs. NetMod/WireGuard de-duplication, daily SQLite traffic logs. |
| **FR-03** | **S03** | `port_hunter` / `enable_port_hunter` | **LIVE** | Live TCP/UDP socket table (`GetExtendedTcpTable`), PID process details, command-line secret redaction, OS critical-process deny-list, two-phase graceful/force kill ladder (kill plan TTL 5 min; PID creation-time identity check fails closed; tree mode terminates children on both paths). |
| **FR-04** | **S04** | `cleaner` / `enable_cleaner` | **LIVE** | Developer Shield (protects `.git`, `.env`, `.claude`, SDK homes, active repos), allowlist junk scanner, two-phase `Preview -> Plan Token (10 min TTL) -> Execute`, SQLite `cleaner_audit`. Shield also covers `.claude` (API tokens) and `.git` (`cleaner.rs` `is_path_protected`). |
| **FR-05** | **S05** | `dev_toolkit` / `enable_dev_toolkit` | **LIVE** | Stale `node_modules` sweeper, Windows `PATH` Doctor (preserves `REG_EXPAND_SZ`), atomic `hosts` profile switcher with rollback, compiler/build throttle monitor. |
| **FR-06** | **S06** | `analytics` / `enable_analytics` | **LIVE** | Historical bandwidth & cleaner reclamation trends, configurable retention pruning + SQLite `VACUUM`, RFC 4180 CSV & JSON export. |
| **FR-07** | **S07** | Security & Release | **LIVE** | Minimal Tauri capabilities, strict CSP, `IMAGE_SUBSYSTEM_WINDOWS_GUI` release binary, supply-chain `cargo audit`/`cargo deny`/`npm audit`. |
| **FR-08** | **S08** | `partitioner` / `enable_partitioner` | **LIVE (Tier 0)** | Read-only physical disk/partition layout inspection, contiguous unallocated gap detection, BitLocker/AC/dirty-bit preflight, transfer feasibility simulator (writes gated per ADR 0003). |
| **FR-10** | **S10** | UI Shell (`themeStore`) | **LIVE** | Locked Cyber-Emerald Gaming HUD, `shadcn/ui` + `Recharts` (`RadialGaugeMeter`, `NeonAreaChart`, `QuotaBarChart`, `StorageDonutChart`), debug diagnostics relocated to `Settings -> Advanced`. |
| **FR-12** | **S12** | `ai_hub` / `enable_ai_hub` | **LIVE** | Claude Code 5x API Key Switcher: local SQLite key vault (masked UI), live Rust `reqwest` `x-litellm-key-spend` probe (`422`/`401`/timeout safe), atomic `~/.claude/settings.json` switcher + `.bak` backup, 1-click Auto-Switch Healthiest. |
| **FR-14** | **S14** | `daily_hub` / `enable_daily_hub` | **LIVE** | Daily Command Hub: confined CAREER-HUB TODAY.md editor and GOALS.md checkbox toggles with unique backups; on-demand bounded read-only SSH quota probe for Azure Pune and AWS Sydney (95 GB profiles). |

### 3.2 Planned V3 Expansion Features

| Feature ID | Slice | Module ID / Setting Key | Status | Planned Capabilities |
| :--- | :---: | :--- | :---: | :--- |
| **FR-11** | **S11** | `cleaner` / `dev_toolkit` | **PLANNED** | Multi-Stack Dev Artifact Sweeper: scan workspace roots for stale `.next`, Rust `target`, `dist`, `build`, `.turbo`, `.vite`, `.gradle` (>14 days inactive) with `StorageDonutChart` and Developer Shield protection. |
| **FR-13** | **S13** | `ai_studio` / `enable_ai_studio` | **PLANNED** | AI Personal Branding & Social Content Studio: harvest `learning-vault` + `CAREER-HUB` + local `git log` -> Gemini 2.0 Flash (free compression) -> Claude Haiku 5.5 -> LinkedIn posts, FB/IG captions, and 30–45s Reel scripts. |

---

## 4. Database Schema Overview (`luminex.db` — SQLite WAL)

| Migration | Table(s) | Purpose |
| :---: | :--- | :--- |
| `v1` | `app_settings` | Persisted key/value settings and module kill-switches. |
| `v2` | `network_daily_usage` | Daily de-duplicated physical vs. VPN tunnel byte totals. |
| `v3` | `cleaner_audit` | Immutable ledger of dry-run and executed cleanup actions. |
| `v4` | `telemetry_rollups` | Historical CPU/RAM/GPU rollup samples for Analytics. |
| `v5` | `claude_api_keys`, `claude_switch_audit` | Local Claude Code API key profiles, cached quota probes, and atomic switch audit trail. |
| `v6` | `ai_studio_secrets`, `ai_studio_posts` | Local Gemini secret and bounded AI Studio draft history. |
| `v7` | `vpn_servers` | Editable Azure Pune and AWS Sydney SSH profiles, 95 GB quota, cached read-only probe results and errors. |

---

## 5. Extensibility Protocol — How to Add New Features (S15+)

This SRS is designed as a **living specification**. Whenever a new feature is proposed, follow this exact checklist to keep Luminex modular, safe, and consistent:

1. **Assign Feature & Slice IDs:** Add a new row to Section 3.2 (`FR-NN` / `S<NN>`) and create `docs/slices/S<NN>-<name>.md`.
2. **Define Module & Kill-Switch:**
   - Implement `LuminexModule` in `src-tauri/src/modules/<feature>.rs` with `CancellationToken` cleanup on `stop()`.
   - Add `enable_<feature>: bool` to `AppSettings` (`src-tauri/src/core/settings.rs`), `ModuleSupervisor::sync_with_settings`, and `SettingsView.tsx`.
3. **Storage (if persistent):**
   - Increment `PRAGMA user_version` in `src-tauri/src/storage/db.rs` with idempotent `CREATE TABLE IF NOT EXISTS` and parameterized queries only.
4. **Typed IPC & Bindings:**
   - Annotate all request/response DTOs with `#[derive(TS)]` (`#[ts(export, export_to = "../../src/bindings/<Type>.ts")]`).
   - Register commands in `src-tauri/src/ipc/mod.rs` and `src-tauri/src/main.rs`.
   - Never expose raw secrets or accept raw destructive filesystem paths from the frontend.
5. **Cyber-Emerald HUD Integration:**
   - Create `src/store/<feature>Store.ts` and `src/features/<feature>/<Feature>View.tsx`.
   - Use `hud-card`, `Badge`, and `src/components/charts/` (`RadialGaugeMeter`, `NeonAreaChart`, `QuotaBarChart`, `StorageDonutChart`).
   - Handle all 4 UI states: **Loading**, **Empty**, **Error**, and **Module Disabled**.
   - Register the tab in `src/components/Navigation.tsx` and wrap in `<ErrorBoundary>` inside `src/App.tsx`.
6. **Verify & Update Registry:**
   - Add Rust unit + fault-injection tests and Vitest UI tests.
   - Pass full `scripts/verify.ps1` (exit 0).
   - Move the feature from Section 3.2 (`PLANNED`) to Section 3.1 (`LIVE`) and update `docs/PROGRESS.md`.

---

## 6. Future Feature Backlog (Extensibility Slots)

Use this section to capture new feature ideas before promoting them to formal slices:

- [ ] **FR-15 (Candidate):** Docker Engine Direct Named Pipe Probe (`//./pipe/docker_engine`) for instant container/volume disk reclamation.
- [ ] **FR-16 (Candidate):** WSL2 VHDX Compaction Assistant (`wsl --shutdown` + guided `diskpart` compact).
- [ ] **FR-17 (Candidate):** Quick Performance Presets ("Max Dev Telemetry 1s" vs. "Ultra-Silent Battery 10s").
- [ ] **FR-18 (Candidate):** *Reserved for next user-requested module.*
