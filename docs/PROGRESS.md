# Luminex Optimizer — Project Progress & Slice Tracking

Last Updated: 2026-12-28 (synced with `main` at `67d59b9`)

Specification: [LUMINEX-SRS.md](LUMINEX-SRS.md) v3.1. IDs such as **A-03** refer to its Appendix A.

---

## 1. Vertical Slice Status Table

**Status meaning:** *VERIFIED* = merged and checked when its slice closed. *MERGED* = live on `main`, with manual checks or fixes still open. *SUPERSEDED* = replaced by a later slice.

| Slice | Name | Scope & Summary | Status | Date | Notes | Open issues |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S00** | **Foundation** | Workspace, lints, verify gate, error types, settings database, supervisor, tray, theme shell | **VERIFIED** | 2026-10-10 | 24.5 MB Rust baseline, ADR 0002 | A-04, A-17, A-18, A-19, A-26 |
| **S01** | **Telemetry** | CPU and RAM gauges, NVIDIA GPU through NVML, honest temperature labels | **VERIFIED** | 2026-10-10 | NVML checks on real hardware listed in `UNVERIFIED.md` | A-25 |
| **S02** | **Network Radar** | Adapter classifier, physical and tunnel de-duplication, daily usage | **VERIFIED** | 2026-10-10 | Live VPN check listed in `UNVERIFIED.md` | A-21 |
| **S03** | **Port Hunter** | Socket table, process details, two-step stop, protected list | **VERIFIED** | 2026-10-10 | Stored plans, PID-reuse protection | A-09, A-12, A-22 |
| **S04** | **Cleaner** | Developer Shield, junk scan, stored plan, audit log | **VERIFIED** | 2026-10-10 | 10-minute single-use plans | **A-01**, A-20 |
| **S05** | **Dev Toolkit** | PATH Doctor, hosts profiles, build monitor | **VERIFIED** | 2026-10-10 | The `node_modules` sweeper was replaced by S11 | A-10, A-11, A-25 |
| **S06** | **Analytics** | History, pruning, trends, CSV and JSON export | **VERIFIED** | 2026-10-10 | Charts moved to Recharts in S10 | A-20, A-29 |
| **S07** | **Hardening & Release** | Capabilities, CSP, release profile, dependency audits | **VERIFIED** | 2026-10-10 | Audits passed then; new advisories now fail the gate | A-23, A-32 |
| **S08** | **Partition (Tier 0)** | Read-only layout, safety report, simulation | **VERIFIED (Tier 0)** | 2026-10-10 | Off by default; writes gated by ADR 0003 | **A-05**, A-03 |
| **S09** | **UI Redesign (v1)** | First Windows 11 shell | **SUPERSEDED BY S10** | 2026-10-11 | No separate code remains | — |
| **S10** | **Gaming HUD & Charts** | Cyber-Emerald theme, Recharts gauges and graphs | **MERGED** | 2026-12-04 | Commit `320e3a2` | A-33 |
| **S11** | **Multi-Stack Dev Sweeper** | Idle `node_modules`, `.next`, `.turbo`, `.vite`, `dist`, `build`, `target`, `.gradle` | **MERGED** | 2026-12-05 | Commit `afb377d`; no slice file or report was written | **A-01**, **A-02**, A-24 |
| **S12** | **Claude Key Switcher** | Stored keys, budget check, one-click switch with backup | **MERGED** | 2026-12-04 | Commit `320e3a2`; migration v5 | A-08, A-15, A-27 |
| **S13** | **AI Writing Studio** | Notes and Git history → Gemini → Claude → drafts | **MERGED** | 2026-12-05 | Commit `449c27d`; migration v6; no slice file or report was written | **A-06**, A-07, A-14, A-28 |
| **S14** | **Daily Hub & VPN Quota** | `TODAY.md` and `GOALS.md` editing, VPN usage over SSH | **MERGED** | 2026-12-05 | Commit `8aa0ddd`; migration v7. Live SSH and manual resource checks remain unverified | A-13, A-14, A-31 |

**A-03** (kill-switches not enforced for every command) affects S01–S06, S08 and S11.

---

## 2. Quality Gate — 2026-12-28

`scripts/verify.ps1` (full run) **failed with exit code 1**: 7 of 10 steps pass.

| Result | Steps |
| :--- | :--- |
| Pass | `cargo fmt`, `cargo clippy`, `cargo test` (88 + 84), `tsc`, `eslint`, `vitest` (42), forbidden patterns |
| Fail | `cargo audit`, `cargo deny`, `npm audit` |

All three failures are published dependency advisories, not code or test failures. `cargo check --release --workspace` passes.

---

## 3. Audit — 2026-12-28

The full-codebase audit recorded 34 items: 6 high, 19 medium, 8 low and 1 informational. No application code was changed. Suggested order of work:

- [ ] **Data loss and trust:** A-01, A-02, A-03, A-05
- [ ] **Broken features:** A-04, A-06, A-16, A-19
- [ ] **Security:** A-07, A-08, A-09, A-10, A-11, A-23
- [ ] **Reliability and accuracy:** A-12 to A-15, A-17, A-18, A-20 to A-22, A-24, A-25
- [ ] **Clean-up:** A-26 to A-34

---

## 4. Parking Lot (Ideas & Enhancements)

* [ ] **Docker Engine Direct Probe:** In S04, connect through the Windows named pipe `//./pipe/docker_engine` for faster volume statistics.
* [ ] **Custom Process Groups:** In S03, group related processes, such as Flutter and Dart, into one card.
* [ ] **Quick Profile Presets:** In Settings, offer presets such as "Maximum Power Dev" (1 s) and "Minimal Silent Mode" (10 s).
* [ ] **WSL2 VHDX Compaction Guide:** In S04, guide the user through `wsl --shutdown` and disk compaction.

---

## 5. Open Questions & Technical Spikes

1. **Window recreation time:** Measure how long the window takes to reopen from the tray (target under 1.5 s). Blocked until A-04 is fixed, because closing the window currently ends the process.
2. **Resource budgets:** Re-measure memory and idle CPU on a release build. The last figures predate S10–S14.
3. **`cargo-deny` installation:** Done.
