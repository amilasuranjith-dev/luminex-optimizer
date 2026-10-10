# S06 — Analytics & Historical Intelligence Engine

## 1. Objective
Provide a unified, zero-overhead historical telemetry and resource intelligence engine for Luminex Optimizer. It aggregates daily network traffic (isolating physical network consumption from VPN/tunnel encapsulation), disk reclamation audit metrics from the cleaner pipeline, and periodic system resource loads (CPU/RAM/GPU). It enforces rigorous SQLite retention limits to prevent unbounded database expansion, provides instant JSON/CSV export, and visualises trends through responsive hand-crafted SVG charts conforming to the Luminex design system.

## 2. Scope

### In-Scope
- **SQLite Aggregation Engine (`src-tauri/src/modules/analytics.rs`):**
  - Daily network bandwidth trends across user-selectable windows (7d, 14d, 30d, 90d), preserving physical vs tunnel separation to reveal true ISP data consumption.
  - Cleaner audit aggregation: Cumulative storage reclaimed, frequency of runs, dry-run vs real execution ratios, and reclaimed bytes by category.
  - Resource load samples (`telemetry_samples` table): Periodic snapshots of CPU, RAM used/total, and GPU percentages with bounded sampling.
  - Retention enforcement engine: Configurable pruning (defaulting to 90 days for network/telemetry rollups, 180 days for cleaner audits) with SQLite `VACUUM` capability to reclaim physical file blocks.
  - Export system: Streaming/formatted export of aggregated analytics to JSON and standard RFC 4180 CSV formats.
- **Frontend Experience (`src/features/analytics/` & `src/store/analyticsStore.ts`):**
  - KPI metric cards: Total Reclaimed Space, True Physical Traffic, Tunnel Overhead Multiplier, Average System Pressure, and Database Storage Footprint.
  - Responsive pure-SVG multi-line charts with hover crosshairs, grid lines, and tooltips:
    - Bandwidth Historical Trend (Physical vs Tunnel RX/TX).
    - Cleaner Reclaim History (Bar / Area visualisation of disk freed over time).
    - System Pressure Rollup (CPU & RAM utilization percentages).
  - Time range selector (7D, 14D, 30D, 90D).
  - One-click Retention Pruner with confirmation dialog.
  - One-click JSON/CSV export with clipboard copy and file download trigger.
  - Full adherence to Emerald/Orange CSS custom properties, zero external charting libraries, loading skeletons, empty states, error boundaries, and kill-switch muted state.

### Out-of-Scope
- Complex external cloud sync or remote telemetry (all data stays 100% local in user's SQLite database).
- Heavyweight canvas-based chart dependencies (Chart.js, Recharts, D3); strictly pure hand-coded SVG conforming to §13.4.

## 3. Architecture Alignment
- Follows §8.4 (Network Radar storage), §8.7 (Cleaner audit), §10.2 (Settings toggle `analytics`), §12 (Quality gates), §13 (Design System).
- Zero `unwrap`, zero `panic`, strict `AppError` and `IpcError` mapping.
- Background sampling respects module supervisor `stop()` lifecycle, terminating all channels and background loops within 100ms.

## 4. Dependencies
- `rusqlite` for transaction-safe local SQLite queries.
- `serde`, `serde_json` for export and serialization.
- `ts-rs` for strict TypeScript contract generation.
- `zustand` for high-performance selective React state updates.

## 5. Acceptance Criteria
1. **Functional:**
   - Network historical queries accurately reflect aggregate sums without double-counting tunnel bytes into physical totals.
   - Cleaner audit metrics accurately summarize total bytes freed and category distribution.
   - Retention pruning safely removes aged entries and updates the database size.
   - Export produces valid RFC 4180 CSV and schema-valid JSON.
2. **Resilience & Security:**
   - Handles empty databases, corrupted rows, or zero-data periods gracefully without NaN or division-by-zero crashes.
   - Bounded queries (maximum limits on returned data points) to eliminate memory exhaustion.
   - All SQL queries use prepared statements with parameterized inputs.
3. **Performance:**
   - Aggregation queries complete in under 5ms on standard developer workloads.
   - SVG charting renders at 60fps with zero layout thrashing or canvas memory overhead.
   - Module `stop()` immediately cancels any active sampling tasks.
