# ADR 0003: Partition Free-Space Engine Feasibility & Safety Boundary

* **Status:** Accepted (Tier 0 Approved; Tier 1/2 Deferred/Gated)
* **Date:** 2026-10-10
* **Deciders:** Lead Engineer & System Architect

## Context
The user requested partition space transfer capabilities inspired by commercial disk partition managers (e.g., transferring free space between partitions without data loss or corruption).

In standard Windows storage layouts (especially UEFI/GPT installations), disk structure typically follows:
`[EFI System (100MB)][MSR (16MB)][C: (OS Volume)][Windows RE Recovery (600MB-1GB)][D: (Data Volume)][Unallocated Space]`

Under Windows Storage Management APIs (`MSFT_Partition` / `IOCTL_DISK_GET_DRIVE_LAYOUT_EX`):
1. A volume can only be extended into **unallocated space immediately contiguous to its right boundary** (higher LBA offset).
2. Shrinking a filesystem volume (e.g., shrinking `D:`) creates unallocated space at the **tail** (right side) of `D:`.
3. To transfer free space from `D:` to `C:`, the intervening partitions (such as `D:` and the Windows Recovery partition) must be shifted rightward cluster by cluster.

## Feasibility & Risk Analysis

### 1. Data Relocation (Cluster Shifting / Tier 2) Risks
* **Power Loss & System Crash Catastrophe:** If the system loses power, experiences a kernel panic (BSOD), or encounters a hardware fault during cluster relocation, the partition table and filesystem metadata enter an inconsistent state, rendering the OS or data unbootable and corrupted.
* **VSS Snapshot Invalidation:** Shadow copies (VSS) reside on the volume itself. Partition resizing and cluster relocation can invalidate or delete VSS snapshots. VSS cannot restore a destroyed GPT partition table or corrupted NTFS $MFT.
* **Cluster Level Shifting Complexity:** Reliable raw cluster relocation requires an offline environment (WinPE/native boot phase) with full power loss journaling. Implementing raw block shifting inside a userland or elevated desktop daemon carries an unacceptably high catastrophic data-loss risk.

### 2. Contiguous Boundary Extension (Tier 1) Feasibility
* Extending a partition into **already-contiguous unallocated space** to its immediate right is natively supported by the Windows Storage API (`MSFT_Partition.Resize` / `IOCTL_DISK_GROW_PARTITION`) and can be performed without relocating clusters.
* However, in >90% of real-world user configurations, free space is not contiguous to `C:`, meaning Tier 1 alone does not satisfy the "transfer space from D: to C:" use case without moving partitions.

### 3. Read-Only Analysis & Safety Diagnostic (Tier 0) Feasibility
* Read-only layout enumeration via `IOCTL_DISK_GET_DRIVE_LAYOUT_EX` and `GetVolumeInformationW`:
  - 100% safe, non-destructive, zero write operations.
  - Can inspect physical disks, GPT/MBR partition tables, partition starting/ending byte offsets, cluster sizes, filesystems, and unallocated gaps.
  - Can calculate exact contiguous unallocated gaps and evaluate whether adjacent expansion is technically possible.
  - Can generate a preflight safety diagnosis (AC power, BitLocker status, disk health, recovery partition presence) and explain clearly why data movement is risky and require dedicated recovery images.

## Decision

1. **Implement Tier 0 Read-Only Engine ONLY in Luminex Optimizer:**
   - Enumerate all physical disk drives and partitions using Win32 `IOCTL_DISK_GET_DRIVE_LAYOUT_EX`.
   - Compute partition boundaries, cluster sizes, and identify contiguous unallocated gaps.
   - Run a comprehensive preflight health evaluation (AC power status, dirty bits, BitLocker state).
   - Provide a dry-run feasibility simulation showing whether adjacent expansion is possible or why partition relocation would be required.
2. **Strictly Gate Tier 1 & Tier 2 Writes:**
   - **Zero destructive write code** (`IOCTL_DISK_SET_DRIVE_LAYOUT_EX`, disk resizing, raw cluster moves) will be included in the release codebase without explicit manual confirmation, external partition backup verification, and offline boot recovery tools.
   - Provide guided educational diagnostic reports to the user rather than reckless userland disk manipulation.

## Consequences
* **Safety:** Zero risk of disk corruption, zero chance of unbootable systems.
* **Transparency:** Developers can inspect their exact disk layout, detect fragmented gaps, and assess safety before touching storage.
* **Strict Compliance:** Adheres to architecture §8.6 and non-negotiable safety rules.
