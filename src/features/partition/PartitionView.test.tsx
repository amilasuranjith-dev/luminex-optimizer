import { beforeEach, describe, it, expect, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { PartitionView } from "./PartitionView";
import { usePartitionStore } from "../../store/partitionStore";
import type { DiskLayout } from "../../bindings/DiskLayout";
import type { PartitionPreflightReport } from "../../bindings/PartitionPreflightReport";

const unverifiedDisk: DiskLayout = {
  disk_index: 0,
  name: "PhysicalDrive0 (mounted volumes only)",
  total_bytes: BigInt(100 * 1024 * 1024 * 1024),
  bus_type: "Unknown",
  layout_verified: false,
  is_estimated: true,
  partitions: [
    {
      partition_number: 3,
      drive_letter: "C:",
      label: "OS",
      filesystem: "NTFS",
      starting_offset: BigInt(1048576),
      length_bytes: BigInt(99 * 1024 * 1024 * 1024),
      is_boot: false,
      is_system: true,
      is_recovery: false,
    },
  ],
  unallocated_gaps: [],
};

const unknownPreflight: PartitionPreflightReport = {
  on_ac_power: true,
  battery_percent: null,
  bitlocker_active: null,
  ntfs_dirty_bit_clear: null,
  pending_reboot: null,
  safe_for_analysis: true,
  warnings: [
    "BitLocker status unknown - elevation required to verify encryption state.",
    "NTFS dirty-bit status unknown - elevation required to read volume flags.",
    "Pending reboot status unknown (registry unreadable).",
  ],
};

describe("PartitionView honest preflight and layout state (A-05)", () => {
  beforeEach(() => {
    usePartitionStore.setState({
      disks: [unverifiedDisk],
      selectedDiskIndex: 0,
      preflight: unknownPreflight,
      isLoading: false,
      error: null,
      fetchLayoutsAndPreflight: vi.fn(async () => {}),
    });
  });

  it("shows the elevation banner and Unknown statuses instead of fabricated values", async () => {
    render(<PartitionView />);

    expect(
      await screen.findByText(/Elevation required for raw physical partition table/i)
    ).toBeInTheDocument();
    expect(screen.getAllByText("Unknown").length).toBeGreaterThanOrEqual(3);
    expect(screen.queryByText("Looks good")).not.toBeInTheDocument();
    expect(screen.queryByText("Check recommended")).not.toBeInTheDocument();
    expect(screen.queryByText("BitLocker off")).not.toBeInTheDocument();
    expect(screen.queryByText("No restart pending")).not.toBeInTheDocument();
    expect(screen.getByText("FREE SPACE UNKNOWN")).toBeInTheDocument();
  });
});
