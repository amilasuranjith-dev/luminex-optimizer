# Luminex Optimizer — Documentation Directory

This directory contains the complete technical documentation, architectural specifications, slice briefs, decision records, and verification reports for **Luminex Optimizer**.

---

## 1. Primary Specifications & Reports

* **[architecture.md](architecture.md)** — Master System Specification (The single source of truth for the monolithic modular architecture, data flows, persistence, and security boundaries).
* **[FINAL-HANDOFF.md](FINAL-HANDOFF.md)** — Master Delivery & Engineering Handoff (Full operational runbook, verification matrix, security invariants, and code-signing guidance).
* **[PROGRESS.md](PROGRESS.md)** — Slice tracking ledger, status table, and technical spike notes.
* **[UNVERIFIED.md](UNVERIFIED.md)** — Manual testing checklist for features requiring physical hardware or elevated environments (Real GPU, VPN tunnels, physical disks).

---

## 2. Directory Structure

### `adr/` (Architectural Decision Records)
* **[0002-type-generation-ts-rs.md](adr/0002-type-generation-ts-rs.md)** — Adoption of `ts-rs` for deterministic IPC DTO generation.
* **[0003-partition-engine-feasibility.md](adr/0003-partition-engine-feasibility.md)** — Feasibility analysis and gating deciders for the Partition Free-Space Engine (Tier 0 Read-Only approved; Tier 1/2 writes permanently gated).

### `slices/` (Vertical Slice Briefs)
* **[S00-foundation.md](slices/S00-foundation.md)** — Workspace, supervisor, settings database, tray window lifecycle.
* **[S01-telemetry.md](slices/S01-telemetry.md)** — CPU, RAM, GPU (PDH + NVML), and hardware thermals.
* **[S02-network-radar.md](slices/S02-network-radar.md)** — Adapter classification, physical vs tunnel de-duplication, SQLite daily usage.
* **[S03-port-hunter.md](slices/S03-port-hunter.md)** — TCP/UDP socket table, termination ladder, PID-reuse protection.
* **[S04-cleaner.md](slices/S04-cleaner.md)** — Developer Shield deny-list, junk scanner, dry-run simulation, audit ledger.
* **[S05-dev-toolkit.md](slices/S05-dev-toolkit.md)** — `node_modules` sweeper, PATH doctor, Hosts switcher, build throttle monitor.
* **[S06-analytics.md](slices/S06-analytics.md)** — Historical bandwidth trends, retention pruning with `VACUUM`, CSV/JSON export.
* **[S07-hardening.md](slices/S07-hardening.md)** — Hardened CSP, scoped capabilities, supply chain audits, production release build.
* **[S08-partition.md](slices/S08-partition.md)** — Tier 0 Read-Only disk layout visualization, contiguity gap detection, preflight health report.

### `reports/` (Verification Evidence Reports)
* **[S00.md](reports/S00.md)** through **[S08.md](reports/S08.md)** — Evidence reports documenting full automated gate (`scripts/verify.ps1`) execution output, ON vs OFF resource usage profiles, and §9 self-review checklists for each vertical slice.
