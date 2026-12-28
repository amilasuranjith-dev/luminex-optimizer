---
name: performance-and-shipping
description: >-
  Use when optimizing CPU/RAM/render performance, preparing a release build,
  or finishing a development branch for merge (adapted from obra/superpowers
  finishing-a-development-branch and addyosmani/agent-skills
  performance-optimization + shipping-and-launch).
---

# Performance & Release Shipping

Measure before optimizing, keep resource budgets tight, and finish every branch cleanly.

## Performance Standards (Measure First)

1. **Resource Budgets:**
   - Active working set `<= 35 MB`; minimized tray mode `<= 20 MB`; disabled modules `0%` CPU.
2. **Backend Efficiency:**
   - Offload blocking I/O, SQLite, Win32, and subprocess calls to `tokio::task::spawn_blocking` or dedicated threads.
   - Bound all caches, HTTP reads, process output buffers, and SQLite retention tables (auto-prune old rollups).
   - Cancel `CancellationToken` and drop handles/timers cleanly in every `stop()`.
3. **Frontend Efficiency:**
   - Use granular Zustand selectors (`useShallow`)—never destructure whole stores inside high-frequency views (1Hz telemetry/network).
   - Memoize chart series transforms (`useMemo`) and keep time-series arrays capped at 60 points.
   - Never ship mock data or dev-only diagnostics in production builds.

## Pre-Merge & Shipping Gate

Before merging a branch or building a release installer, ALL must pass with real command output:

1. `pwsh -ExecutionPolicy Bypass -File scripts/verify.ps1` (full gate, **no `-Quick`**) -> **exit 0** (all 10 steps).
2. `cargo check --release --workspace` -> **exit 0**, zero warnings.
3. `git diff -- src/bindings` -> **clean** (zero TypeScript binding drift).
4. Update `docs/LUMINEX-SRS.md` and `docs/PROGRESS.md` to match verified reality.
5. Commit with Conventional Commits (`feat`, `fix`, `perf`, `docs`, `test`), confirm clean `git status`, and remove any temporary audit/log files.
