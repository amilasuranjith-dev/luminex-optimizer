import { create } from "zustand";
import type { DiskLayout } from "../bindings/DiskLayout";
import type { PartitionPreflightReport } from "../bindings/PartitionPreflightReport";
import type { FeasibilityDryRunResult } from "../bindings/FeasibilityDryRunResult";
import { formatIpcError } from "../lib/ipcError";

interface PartitionState {
  disks: DiskLayout[];
  selectedDiskIndex: number;
  preflight: PartitionPreflightReport | null;
  isLoading: boolean;
  error: string | null;

  sourcePartition: string;
  targetPartition: string;
  requestedSizeGb: number;

  simulationResult: FeasibilityDryRunResult | null;
  isSimulating: boolean;

  fetchLayoutsAndPreflight: () => Promise<void>;
  setSelectedDiskIndex: (index: number) => void;
  setSourcePartition: (source: string) => void;
  setTargetPartition: (target: string) => void;
  setRequestedSizeGb: (gb: number) => void;
  runFeasibilitySimulation: () => Promise<void>;
}

const MOCK_DISKS: DiskLayout[] = [
  {
    disk_index: 0,
    name: "PhysicalDrive0 (NVMe Samsung 980 PRO 1TB)",
    total_bytes: BigInt(1000204886016),
    bus_type: "NVMe",
    layout_verified: true,
    is_estimated: false,
    partitions: [
      {
        partition_number: 1,
        drive_letter: null,
        label: "EFI System",
        filesystem: "FAT32",
        starting_offset: BigInt(1048576),
        length_bytes: BigInt(104857600),
        is_boot: true,
        is_system: false,
        is_recovery: false,
      },
      {
        partition_number: 2,
        drive_letter: null,
        label: "Microsoft Reserved (MSR)",
        filesystem: "RAW",
        starting_offset: BigInt(110100480),
        length_bytes: BigInt(16777216),
        is_boot: false,
        is_system: false,
        is_recovery: false,
      },
      {
        partition_number: 3,
        drive_letter: "C:",
        label: "Windows 11 OS",
        filesystem: "NTFS",
        starting_offset: BigInt(126877696),
        length_bytes: BigInt(429496729600), // 400 GB
        is_boot: false,
        is_system: true,
        is_recovery: false,
      },
      {
        partition_number: 4,
        drive_letter: null,
        label: "Windows RE Recovery",
        filesystem: "NTFS",
        starting_offset: BigInt(429623607296),
        length_bytes: BigInt(1073741824), // 1 GB
        is_boot: false,
        is_system: false,
        is_recovery: true,
      },
      {
        partition_number: 5,
        drive_letter: "D:",
        label: "Data & Projects",
        filesystem: "NTFS",
        starting_offset: BigInt(430697349120),
        length_bytes: BigInt(429496729600), // 400 GB
        is_boot: false,
        is_system: false,
        is_recovery: false,
      },
    ],
    unallocated_gaps: [
      {
        starting_offset: BigInt(860194078720),
        length_bytes: BigInt(140010807296), // ~130 GB unallocated at end
        precedes_partition_number: null,
      },
    ],
  },
];

const MOCK_PREFLIGHT: PartitionPreflightReport = {
  on_ac_power: true,
  battery_percent: 100,
  bitlocker_active: false,
  ntfs_dirty_bit_clear: true,
  pending_reboot: false,
  safe_for_analysis: true,
  warnings: [],
};

export const usePartitionStore = create<PartitionState>((set, get) => ({
  disks: [],
  selectedDiskIndex: 0,
  preflight: null,
  isLoading: false,
  error: null,

  sourcePartition: "D:",
  targetPartition: "C:",
  requestedSizeGb: 20,

  simulationResult: null,
  isSimulating: false,

  fetchLayoutsAndPreflight: async () => {
    set({ isLoading: true, error: null });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const [disks, preflight] = await Promise.all([
          invoke<DiskLayout[]>("get_disk_layouts"),
          invoke<PartitionPreflightReport>("get_preflight_report"),
        ]);
        set({ disks, preflight, isLoading: false });
      } else if (import.meta.env.DEV) {
        // Fallback for dev/Vitest browser previews only (A-34)
        set({
          disks: MOCK_DISKS,
          preflight: MOCK_PREFLIGHT,
          isLoading: false,
        });
      } else {
        set({ disks: [], preflight: null, isLoading: false });
      }
    } catch (err: unknown) {
      // Never mask a failed real disk read with fabricated sample data (A-34).
      const msg = formatIpcError(err);
      set({
        disks: [],
        preflight: null,
        error: msg,
        isLoading: false,
      });
    }
  },

  setSelectedDiskIndex: (index: number) => {
    set({ selectedDiskIndex: index, simulationResult: null });
  },

  setSourcePartition: (source: string) => {
    set({ sourcePartition: source, simulationResult: null });
  },

  setTargetPartition: (target: string) => {
    set({ targetPartition: target, simulationResult: null });
  },

  setRequestedSizeGb: (gb: number) => {
    set({ requestedSizeGb: gb, simulationResult: null });
  },

  runFeasibilitySimulation: async () => {
    const { selectedDiskIndex, sourcePartition, targetPartition, requestedSizeGb } = get();
    set({ isSimulating: true });
    try {
      const requestedBytes = BigInt(requestedSizeGb) * BigInt(1024 * 1024 * 1024);
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const result = await invoke<FeasibilityDryRunResult>("simulate_transfer_feasibility", {
          diskIndex: selectedDiskIndex,
          sourcePartition: sourcePartition || null,
          targetPartition,
          requestedBytes: Number(requestedBytes),
        });
        set({ simulationResult: result, isSimulating: false });
      } else if (import.meta.env.DEV) {
        // Mock simulation fallback for dev/Vitest previews only (A-34)
        const isTargetC = targetPartition.toUpperCase().startsWith("C");
        set({
          simulationResult: {
            source_partition: sourcePartition || null,
            target_partition: targetPartition,
            requested_bytes: requestedBytes,
            directly_adjacent: !isTargetC,
            adjacent_unallocated_bytes: isTargetC ? BigInt(0) : requestedBytes,
            intervening_partitions: isTargetC ? ["Recovery Partition #4", "D: (Data & Projects)"] : [],
            transfer_possible_without_relocation: !isTargetC,
            required_actions: isTargetC
              ? [
                  "Direct space transfer is IMPOSSIBLE without relocating data and partition boundaries",
                  "Windows Recovery or secondary partitions block contiguous unallocated expansion",
                  "Moving cluster blocks carries extreme data loss risk on power loss or kernel panic",
                  "Tier 2 cluster movement is strictly gated. Use a dedicated bootable WinPE image for partition shifts",
                ]
              : [
                  "Target partition has contiguous unallocated space to its right boundary",
                  "Non-destructive extension into adjacent unallocated space is theoretically supported (Tier 1)",
                  "Tier 1/2 write modifications remain intentionally gated for data protection",
                ],
            risk_assessment: isTargetC
              ? "CRITICAL RISK: Intervening partitions prevent contiguous expansion. Moving partitions requires raw sector cluster relocation which can result in unbootable system if interrupted."
              : "LOW (Read-only simulation): Contiguous expansion requires no cluster shifting. However, write modification is gated.",
          },
          isSimulating: false,
        });
      } else {
        set({
          simulationResult: null,
          error: "Disk analysis requires the desktop app runtime.",
          isSimulating: false,
        });
      }
    } catch (err: unknown) {
      const msg = formatIpcError(err);
      set({ error: msg, isSimulating: false });
    }
  },
}));
