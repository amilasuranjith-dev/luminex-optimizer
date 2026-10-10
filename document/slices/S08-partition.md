# S08 — Partition Free-Space Engine (Tier 0 Read-Only Diagnostic ONLY)

## 1. Objective
Provide developers with safe, comprehensive, read-only disk layout visualization, contiguous unallocated space evaluation, system safety preflight diagnostics, and transfer feasibility simulation. Under no circumstances will any disk write, resize, or cluster relocation code be included in this slice.

## 2. Scope

### In-Scope (Tier 0 Read-Only ONLY per ADR 0003)
- **Domain Modeling & Platform Trait:**
  - `PartitionProvider` trait with `FakePartitionProvider` and `RealPartitionProvider`.
  - Data models: `DiskLayout`, `PartitionInfo`, `PartitionGap`, `PartitionPreflightReport`, `FeasibilityDryRunResult`.
- **System Preflight Diagnostics:**
  - Battery/AC power verification via `GetSystemPowerStatus`.
  - BitLocker status evaluation and volume dirty bit inspection.
  - Windows Recovery (`WinRE`) and boot partition adjacency detection.
- **Contiguous Space Evaluation & Dry-Run Simulator:**
  - Evaluates whether unallocated free space is directly adjacent to a target partition's high-LBA boundary.
  - Explains why data movement would be necessary when partitions (e.g. Recovery or intervening volumes) block contiguous expansion.
- **Supervisor Integration & Settings Kill-Switch:**
  - `PartitionModule` wired into `LuminexSupervisor`.
  - Kill switch: `enable_partition_analysis` in `AppSettings`.
- **IPC Interface & Frontend:**
  - `get_disk_layouts`, `get_preflight_report`, `simulate_transfer_feasibility`.
  - Pure React UI in `src/features/partition/PartitionView.tsx` with responsive partition layout bar, preflight health scorecard, feasibility dry-run calculator, loading, empty, error, and disabled states.

### Out-of-Scope (Strictly Prohibited & Gated per ADR 0003)
- Tier 1: Writing partition table modifications or volume growth writes (`IOCTL_DISK_SET_DRIVE_LAYOUT_EX`, `MSFT_Partition.Resize`, `diskpart` write commands).
- Tier 2: Relocating partition boundaries, moving clusters, raw filesystem block shifts.

## 3. Architecture Alignment
- Conforms directly to §8.6 (Partition Free-Space Engine — High Risk, Last, Gated) and ADR 0003.

## 4. Acceptance Criteria
1. `PartitionProvider` trait and implementations compile with zero `unwrap`/`expect`/`panic`/`indexing_slicing`.
2. Unit tests verify contiguous gap calculation, non-contiguous block detection, and AC power status.
3. IPC commands safely return typed DTOs with TS generation via `ts-rs`.
4. UI renders visual disk layout blocks with percentage bar, contiguous gap badges, preflight checklist, and simulation findings.
5. All tests pass and `scripts/verify.ps1` exits 0.
