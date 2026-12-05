# Luminex Optimizer — Project Progress & Slice Tracking

Last Updated: 2026-12-05

---

## 1. Vertical Slice Status Table

| Slice | Name | Scope & Summary | Status | Verified Date | Notes |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **S00** | **Foundation** | Workspace, lints, verify gate, error types, settings DB, supervisor, tray destroy-window, theme shell, baseline spike | **VERIFIED** | 2026-10-10 | Gate exit 0, Rust 24.5MB baseline, ADR 0002 ts-rs |
| **S01** | **Telemetry** | CPU/RAM live gauges (S01a), GPU via PDH + NVML (S01b), temperatures with honest labelling (S01c) | **VERIFIED** | 2026-10-10 | Gate exit 0, 60s sparklines, kill-switch 0% CPU, NVML fallback |
| **S02** | **Network Radar** | Adapter classifier, physical vs tunnel de-duplication, SQLite daily usage logging | **VERIFIED** | 2026-10-10 | Gate exit 0, Dual-stream NetMod/WireGuard de-duplication, SQLite daily logging |
| **S03** | **Port Hunter** | TCP/UDP socket table, process details resolution, kill ladder, protected deny-list | **VERIFIED** | 2026-10-10 | Gate exit 0, Two-phase stored kill plans, PID-reuse protection, secret redaction |
| **S04** | **Cleaner** | Dev Shield allowlist/deny-list pipeline, junk scanning, preview/execute stored plan, audit log | **VERIFIED** | 2026-10-10 | Gate exit 0, Developer Shield deny-list, preview plan TTL, audit ledger |
| **S05** | **Dev Toolkit** | node_modules sweeper, PATH doctor, hosts switcher, build compile throttle monitor | **VERIFIED** | 2026-10-10 | Gate exit 0, PATH doctor with REG_EXPAND_SZ preservation, node_modules sweeper, Hosts switcher |
| **S06** | **Analytics** | SQLite historical analytics, retention pruning, bandwidth trends, pure SVG charts | **VERIFIED** | 2026-10-10 | Gate exit 0, pure SVG charts, RFC 4180 CSV & JSON export, configurable pruning & VACUUM |
| **S07** | **Hardening & Release** | Capabilities audit, CSP, code signing, installer packaging, 8-hour soak test | **VERIFIED** | 2026-10-10 | Full gate exit 0, hardened CSP, release profile optimized, cargo deny/audit clean |
| **S08** | **Partition (Gated)** | S08.0 Feasibility ADR spike → Tier 0 Read-Only Layout Analysis → Tier 1 Adjacent unallocated space resize | **VERIFIED (Tier 0)** | 2026-10-10 | Gate exit 0, ADR 0003 accepted, Tier 0 Read-Only Diagnostic verified, Tier 1/2 write operations strictly gated |
| **S09** | **UI Redesign (v1)** | Initial Windows 11 app shell, light/dark themes | **SUPERSEDED BY S10** | 2026-10-11 | Replaced by S10 Cyber-Emerald Gaming HUD overhaul (`docs/V3-EXPANSION-PLAN.md`) |
| **S10** | **Gaming HUD & `shadcn` Charts** | Locked Dark Cyber-Emerald Gaming HUD (`#00ff88`), `shadcn/ui` + `Recharts` radial speedometers & neon area graphs, remove debug cards | **READY FOR APPROVAL** | 2026-12-04 | Locked `#05080d`/`#00ff88` HUD, `RadialGaugeMeter`/`NeonAreaChart`/`QuotaBarChart`/`StorageDonutChart`, debug cards moved to Settings → Advanced |
| **S11** | **Multi-Stack Dev Sweeper** | Safe dev cache cleaner for stale `.next`, `target` (Rust), `dist`, `.turbo`, `.gradle` alongside `node_modules` | **PLANNED** | — | Extends S04/S05 Developer Shield |
| **S12** | **Claude 5x API Key Switcher** | Manage 5+ KodeKloud keys + Google email labels, live `x-litellm-key-spend` token radial meters, 1-click `~/.claude/settings.json` switch | **READY FOR APPROVAL** | 2026-12-04 | `ai_hub` Rust module, SQLite v5 migration, `reqwest` probe (`422`/`401`/timeout), atomic `.bak` switcher, `enable_ai_hub` kill-switch |
| **S13** | **AI Branding & Content Studio** | Harvest `learning-vault` + `CAREER-HUB` + `git log` → Gemini Free + Haiku 5.5 pipeline → LinkedIn/FB/IG posts & 30-45s Reel scripts | **PLANNED** | — | Token-saving hybrid AI flow |
| **S14** | **Daily Hub & VPN Quota** | Two-way `CAREER-HUB` (`TODAY.md`/`GOALS.md`) UI + live Azure Pune & AWS Sydney 95 GB VPN quota radial gauges | **READY FOR APPROVAL** | 2026-12-05 | Full verification gate passed 10/10; Rust tests 88 + 84, frontend 42; release check passed with zero warnings. Live SSH and manual UI/resource checks remain unverified. |

---

## 2. Parking Lot (Ideas & Enhancements)

* [ ] **Docker Engine Direct Probe:** In S04, connect directly via Windows Named Pipe (`//./pipe/docker_engine`) instead of CLI invocation for faster volume stats if Docker is running.
* [ ] **Custom Process Groups:** In S03, allow grouping related processes (e.g. all Flutter and Dart processes) into a single logical tree card.
* [ ] **Quick Profile Presets:** In S00/Settings, introduce presets like "Maximum Power Dev" (polling every 1s) vs "Minimal Silent Mode" (polling every 10s).
* [ ] **WSL2 VHDX Compaction Guide:** In S04, offer a guided step-by-step trigger for `wsl --shutdown` and `diskpart` compact for WSL disks.

---

## 3. Open Questions & Technical Spikes

1. **WebView2 Dynamic Window Recreation Latency:** Measure exact paint time when recreating the WebView2 window from tray mode on Windows 10/11 machines to ensure it meets the $<1.5\text{ s}$ target under cold conditions.
2. **`cargo-deny` Pre-installation:** Completed. `cargo-deny v0.20` installed and full gate passed.
