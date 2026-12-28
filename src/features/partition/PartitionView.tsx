import { useShallow } from "zustand/react/shallow";
import React, { useEffect } from "react";
import { usePartitionStore } from "../../store/partitionStore";
import {
  HardDrive,
  ShieldAlert,
  Zap,
  Battery,
  AlertTriangle,
  CheckCircle2,
  XCircle,
  HelpCircle,
  RefreshCw,
  Cpu,
} from "lucide-react";

export const PartitionView: React.FC = () => {
  const {
    disks,
    selectedDiskIndex,
    preflight,
    isLoading,
    error,
    sourcePartition,
    targetPartition,
    requestedSizeGb,
    simulationResult,
    isSimulating,
    fetchLayoutsAndPreflight,
    setSelectedDiskIndex,
    setSourcePartition,
    setTargetPartition,
    setRequestedSizeGb,
    runFeasibilitySimulation,
  } = usePartitionStore(useShallow((s) => ({ disks: s.disks, selectedDiskIndex: s.selectedDiskIndex, preflight: s.preflight, isLoading: s.isLoading, error: s.error, sourcePartition: s.sourcePartition, targetPartition: s.targetPartition, requestedSizeGb: s.requestedSizeGb, simulationResult: s.simulationResult, isSimulating: s.isSimulating, fetchLayoutsAndPreflight: s.fetchLayoutsAndPreflight, setSelectedDiskIndex: s.setSelectedDiskIndex, setSourcePartition: s.setSourcePartition, setTargetPartition: s.setTargetPartition, setRequestedSizeGb: s.setRequestedSizeGb, runFeasibilitySimulation: s.runFeasibilitySimulation })));

  useEffect(() => {
    fetchLayoutsAndPreflight();
  }, [fetchLayoutsAndPreflight]);

  const selectedDisk = disks.find((d) => d.disk_index === selectedDiskIndex) ?? disks[0];

  const formatBytes = (bytes: bigint | number): string => {
    const b = Number(bytes);
    if (b >= 1024 * 1024 * 1024 * 1024) {
      return `${(b / (1024 * 1024 * 1024 * 1024)).toFixed(2)} TB`;
    }
    if (b >= 1024 * 1024 * 1024) {
      return `${(b / (1024 * 1024 * 1024)).toFixed(1)} GB`;
    }
    if (b >= 1024 * 1024) {
      return `${(b / (1024 * 1024)).toFixed(0)} MB`;
    }
    return `${b} B`;
  };

  if (isLoading && disks.length === 0) {
    return (
      <div className="flex flex-col items-center justify-center p-16 space-y-4 text-luminex-textMuted font-mono text-sm">
        <RefreshCw className="w-8 h-8 animate-spin text-luminex-accent" />
        <span>Checking your drives…</span>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      {/* Tier 0 Safety Banner */}
      <div className="p-4 rounded border border-luminex-accent/40 bg-luminex-accentDim/20 flex items-start space-x-3">
        <ShieldAlert className="w-5 h-5 text-luminex-accent shrink-0 mt-0.5" />
        <div className="space-y-1 text-xs font-mono">
          <div className="font-bold text-luminex-accent tracking-wide">
            DRIVE CHECK — VIEW ONLY
          </div>
          <div className="text-luminex-textMuted leading-relaxed">
            This page only reads drive information. It will not change, resize, or move anything.
          </div>
        </div>
      </div>

      {error && (
        <div className="p-3 bg-red-950/40 border border-red-500/50 rounded flex items-center space-x-3 text-red-300 text-xs font-mono">
          <AlertTriangle className="w-4 h-4 shrink-0 text-red-400" />
          <span className="flex-1">{error}</span>
          <button
            onClick={() => fetchLayoutsAndPreflight()}
            className="px-2 py-1 bg-red-900/60 hover:bg-red-800 rounded text-red-200"
          >
            Retry
          </button>
        </div>
      )}

      {/* Drive safety checks */}
      <div className="p-4 rounded border border-luminex-border bg-luminex-surface/40 space-y-3">
        <div className="flex items-center justify-between border-b border-luminex-border/50 pb-2">
          <div className="flex items-center space-x-2">
            <Zap className="w-4 h-4 text-luminex-accent" />
            <h3 className="text-xs font-mono font-bold text-luminex-text uppercase tracking-wider">
              Drive safety checks
            </h3>
          </div>
          <button
            onClick={() => fetchLayoutsAndPreflight()}
            className="text-[11px] font-mono text-luminex-accent hover:underline flex items-center space-x-1"
          >
            <RefreshCw className="w-3 h-3" />
            <span>Update checks</span>
          </button>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-3 text-xs font-mono">
          <div className="p-3 bg-luminex-surface/60 rounded border border-luminex-border/50 flex items-center space-x-3">
            {preflight?.on_ac_power ? (
              <CheckCircle2 className="w-5 h-5 text-emerald-400" />
            ) : (
              <AlertTriangle className="w-5 h-5 text-amber-400" />
            )}
            <div>
              <div className="text-luminex-textMuted text-[10px]">POWER</div>
              <div className="font-bold text-luminex-text">
                {preflight?.on_ac_power ? "Plugged in" : "Using battery"}
              </div>
            </div>
          </div>

          <div className="p-3 bg-luminex-surface/60 rounded border border-luminex-border/50 flex items-center space-x-3">
            <Battery className="w-5 h-5 text-luminex-accent" />
            <div>
              <div className="text-luminex-textMuted text-[10px]">BATTERY</div>
              <div className="font-bold text-luminex-text">
                {preflight?.battery_percent !== null && preflight?.battery_percent !== undefined
                  ? `${preflight.battery_percent}% Charged`
                  : "Not available"}
              </div>
            </div>
          </div>

          <div className="p-3 bg-luminex-surface/60 rounded border border-luminex-border/50 flex items-center space-x-3">
            {preflight?.ntfs_dirty_bit_clear === true ? (
              <CheckCircle2 className="w-5 h-5 text-emerald-400" />
            ) : preflight?.ntfs_dirty_bit_clear === false ? (
              <XCircle className="w-5 h-5 text-red-400" />
            ) : (
              <HelpCircle className="w-5 h-5 text-amber-400" />
            )}
            <div>
              <div className="text-luminex-textMuted text-[10px]">DRIVE HEALTH</div>
              <div className="font-bold text-luminex-text">
                {preflight?.ntfs_dirty_bit_clear === true
                  ? "Looks good"
                  : preflight?.ntfs_dirty_bit_clear === false
                    ? "Check recommended"
                    : "Unknown"}
              </div>
            </div>
          </div>

          <div className="p-3 bg-luminex-surface/60 rounded border border-luminex-border/50 flex items-center space-x-3">
            {preflight?.bitlocker_active === true ? (
              <AlertTriangle className="w-5 h-5 text-amber-400" />
            ) : preflight?.bitlocker_active === false ? (
              <CheckCircle2 className="w-5 h-5 text-emerald-400" />
            ) : (
              <HelpCircle className="w-5 h-5 text-amber-400" />
            )}
            <div>
              <div className="text-luminex-textMuted text-[10px]">ENCRYPTION</div>
              <div className="font-bold text-luminex-text">
                {preflight?.bitlocker_active === true
                  ? "BitLocker active"
                  : preflight?.bitlocker_active === false
                    ? "BitLocker off"
                    : "Unknown"}
              </div>
            </div>
          </div>

          <div className="p-3 bg-luminex-surface/60 rounded border border-luminex-border/50 flex items-center space-x-3">
            {preflight?.pending_reboot === true ? (
              <AlertTriangle className="w-5 h-5 text-amber-400" />
            ) : preflight?.pending_reboot === false ? (
              <CheckCircle2 className="w-5 h-5 text-emerald-400" />
            ) : (
              <HelpCircle className="w-5 h-5 text-amber-400" />
            )}
            <div>
              <div className="text-luminex-textMuted text-[10px]">RESTART</div>
              <div className="font-bold text-luminex-text">
                {preflight?.pending_reboot === true
                  ? "Restart needed"
                  : preflight?.pending_reboot === false
                    ? "No restart pending"
                    : "Unknown"}
              </div>
            </div>
          </div>

          <div className="p-3 bg-luminex-surface/60 rounded border border-luminex-border/50 flex items-center space-x-3">
            {preflight?.safe_for_analysis ? (
              <CheckCircle2 className="w-5 h-5 text-emerald-400" />
            ) : (
              <XCircle className="w-5 h-5 text-red-400" />
            )}
            <div>
              <div className="text-luminex-textMuted text-[10px]">SAFETY CHECK</div>
              <div className="font-bold text-luminex-accent">
                {preflight?.safe_for_analysis ? "Ready to view" : "Blocked"}
              </div>
            </div>
          </div>
        </div>

        {preflight?.warnings && preflight.warnings.length > 0 && (
          <div className="p-2 bg-amber-950/20 border border-amber-600/30 rounded text-amber-300 text-[11px] font-mono space-y-1">
            {preflight.warnings.map((w, idx) => (
              <div key={idx} className="flex items-center space-x-1.5">
                <AlertTriangle className="w-3.5 h-3.5 text-amber-400 shrink-0" />
                <span>{w}</span>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Drive layout */}
      {selectedDisk ? (
        <div className="p-4 rounded border border-luminex-border bg-luminex-surface/40 space-y-4">
          <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-2 border-b border-luminex-border/50 pb-2">
            <div className="flex items-center space-x-2">
              <HardDrive className="w-4 h-4 text-luminex-accent" />
              {disks.length > 1 ? (
                <select
                  value={selectedDisk.disk_index}
                  onChange={(e) => setSelectedDiskIndex(Number(e.target.value))}
                  className="bg-black/60 border border-luminex-border text-xs font-mono font-bold text-luminex-text rounded px-2 py-1 focus:outline-none focus:border-luminex-accent"
                >
                  {disks.map((d) => (
                    <option key={d.disk_index} value={d.disk_index}>
                      {d.name}
                    </option>
                  ))}
                </select>
              ) : (
                <h3 className="text-xs font-mono font-bold text-luminex-text uppercase tracking-wider">
                  {selectedDisk.name}
                </h3>
              )}
            </div>
            <div className="text-xs font-mono text-luminex-textMuted">
              Size: <span className="text-luminex-accent font-bold">{formatBytes(selectedDisk.total_bytes)}</span> • Connection:{" "}
              <span className="text-luminex-text">{selectedDisk.bus_type}</span>
            </div>
          </div>

          {!selectedDisk.layout_verified && (
            <div className="p-3 rounded border border-amber-600/40 bg-amber-950/30 text-amber-200 text-[11px] font-mono flex items-start gap-2">
              <ShieldAlert className="w-4 h-4 shrink-0 text-amber-400 mt-0.5" />
              <span>
                Elevation required for raw physical partition table (showing mounted volumes
                only; unallocated gaps unknown)
              </span>
            </div>
          )}

          {/* Disk Partition Bar */}
          <div className="space-y-2">
            <div className="text-[11px] font-mono text-luminex-textMuted flex items-center justify-between">
              <span>DRIVE SECTIONS AND FREE SPACE</span>
              <span>{selectedDisk.layout_verified ? "FREE SPACE GAPS" : "FREE SPACE UNKNOWN"}</span>
            </div>

            <div className="h-14 bg-black/60 rounded border border-luminex-border/80 flex p-1 space-x-1 overflow-x-auto">
              {selectedDisk.partitions.map((part) => {
                const totalBytes = Number(selectedDisk.total_bytes);
                const partBytes = Number(part.length_bytes);
                const pct = Math.max(8, Math.round((partBytes / totalBytes) * 100));

                let bgColor = "bg-blue-900/40 border-blue-500/40 text-blue-200";
                if (part.is_system) {
                  bgColor = "bg-luminex-accentDim/50 border-luminex-accent/70 text-luminex-accent";
                } else if (part.is_recovery) {
                  bgColor = "bg-amber-950/40 border-amber-600/50 text-amber-200";
                } else if (part.is_boot) {
                  bgColor = "bg-cyan-950/40 border-cyan-500/50 text-cyan-200";
                }

                return (
                  <div
                    key={part.partition_number}
                    style={{ flexGrow: pct, minWidth: "90px" }}
                    className={`h-full border rounded p-1.5 flex flex-col justify-between font-mono text-[10px] select-none transition-all ${bgColor}`}
                  >
                    <div className="flex items-center justify-between font-bold truncate">
                      <span>{part.drive_letter ? `${part.drive_letter}` : `#${part.partition_number}`}</span>
                      <span className="text-[9px] opacity-75">{part.filesystem}</span>
                    </div>
                    <div className="truncate text-[9px] opacity-80">{part.label}</div>
                    <div className="text-[9px] opacity-75">{formatBytes(part.length_bytes)}</div>
                  </div>
                );
              })}

              {selectedDisk.unallocated_gaps.map((gap, idx) => (
                <div
                  key={`gap-${idx}`}
                  style={{ flexGrow: 15, minWidth: "110px" }}
                  className="h-full border border-dashed border-purple-500/50 bg-purple-950/20 rounded p-1.5 flex flex-col justify-between font-mono text-[10px] text-purple-300"
                >
                  <div className="font-bold flex items-center space-x-1">
                    <span>FREE SPACE</span>
                  </div>
                  <div className="text-[9px] text-purple-400">Available space</div>
                  <div className="text-[9px] font-bold">{formatBytes(gap.length_bytes)}</div>
                </div>
              ))}
            </div>
          </div>

          {/* Partition Table Detailed Listing */}
          <div className="overflow-x-auto">
            <table className="w-full text-left font-mono text-xs">
              <thead>
                <tr className="border-b border-luminex-border/40 text-[10px] text-luminex-textMuted">
                  <th className="py-1.5 px-2">#</th>
                  <th className="py-1.5 px-2">DRIVE</th>
                  <th className="py-1.5 px-2">NAME</th>
                  <th className="py-1.5 px-2">FILE SYSTEM</th>
                  <th className="py-1.5 px-2">SIZE</th>
                  <th className="py-1.5 px-2">PURPOSE</th>
                  <th className="py-1.5 px-2">START POSITION</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-luminex-border/20">
                {selectedDisk.partitions.map((p) => (
                  <tr key={p.partition_number} className="hover:bg-luminex-surface/60 text-luminex-text">
                    <td className="py-1.5 px-2">{p.partition_number}</td>
                    <td className="py-1.5 px-2 font-bold text-luminex-accent">{p.drive_letter ?? "—"}</td>
                    <td className="py-1.5 px-2 text-luminex-textMuted">{p.label}</td>
                    <td className="py-1.5 px-2">{p.filesystem}</td>
                    <td className="py-1.5 px-2">{formatBytes(p.length_bytes)}</td>
                    <td className="py-1.5 px-2">
                      <div className="flex space-x-1">
                        {p.is_system && (
                          <span className="text-[9px] px-1 bg-luminex-accentDim text-luminex-accent rounded">
                            OS
                          </span>
                        )}
                        {p.is_boot && (
                          <span className="text-[9px] px-1 bg-cyan-950 text-cyan-300 rounded">Starts Windows</span>
                        )}
                        {p.is_recovery && (
                          <span className="text-[9px] px-1 bg-amber-950 text-amber-300 rounded">Recovery</span>
                        )}
                      </div>
                    </td>
                    <td className="py-1.5 px-2 text-[10px] text-luminex-textMuted font-mono">
                      {formatBytes(p.starting_offset)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      ) : (
        <div className="p-8 border border-luminex-border rounded bg-luminex-surface/20 text-center font-mono text-xs text-luminex-textMuted">
          No drive sections found.
        </div>
      )}

      {/* Check whether space could be moved */}
      <div className="p-4 rounded border border-luminex-border bg-luminex-surface/40 space-y-4">
        <div className="flex items-center space-x-2 border-b border-luminex-border/50 pb-2">
          <Cpu className="w-4 h-4 text-luminex-accent" />
          <h3 className="text-xs font-mono font-bold text-luminex-text uppercase tracking-wider">
            Check whether space can be moved
          </h3>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-4 text-xs font-mono">
          <div>
            <label className="block text-luminex-textMuted text-[10px] mb-1">DRIVE TO FREE SPACE FROM</label>
            <input
              type="text"
              value={sourcePartition}
              onChange={(e) => setSourcePartition(e.target.value)}
              placeholder="D:"
              className="w-full bg-black/60 border border-luminex-border rounded px-3 py-2 text-luminex-text focus:outline-none focus:border-luminex-accent"
            />
            <span className="text-[10px] text-luminex-textMuted mt-1 block">
              The drive that may have extra space
            </span>
          </div>

          <div>
            <label className="block text-luminex-textMuted text-[10px] mb-1">DRIVE TO ADD SPACE TO</label>
            <input
              type="text"
              value={targetPartition}
              onChange={(e) => setTargetPartition(e.target.value)}
              placeholder="C:"
              className="w-full bg-black/60 border border-luminex-border rounded px-3 py-2 text-luminex-text focus:outline-none focus:border-luminex-accent"
            />
            <span className="text-[10px] text-luminex-textMuted mt-1 block">
              The drive that needs more space
            </span>
          </div>

          <div>
            <label className="block text-luminex-textMuted text-[10px] mb-1">SPACE TO CHECK (GB)</label>
            <input
              type="number"
              min="1"
              max="500"
              value={requestedSizeGb}
              onChange={(e) => setRequestedSizeGb(Number(e.target.value))}
              className="w-full bg-black/60 border border-luminex-border rounded px-3 py-2 text-luminex-text focus:outline-none focus:border-luminex-accent"
            />
            <span className="text-[10px] text-luminex-textMuted mt-1 block">
              Amount of space to check
            </span>
          </div>
        </div>

        <div className="flex justify-end">
          <button
            onClick={() => runFeasibilitySimulation()}
            disabled={isSimulating}
            className="px-4 py-2 bg-luminex-accent text-black font-mono text-xs font-bold rounded hover:opacity-90 disabled:opacity-50 flex items-center space-x-2 transition-all"
          >
            {isSimulating ? (
              <RefreshCw className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <HelpCircle className="w-3.5 h-3.5" />
            )}
            <span>Check if space can be moved</span>
          </button>
        </div>

        {/* Simulation Result Presentation */}
        {simulationResult && (
          <div className="mt-4 p-4 rounded border border-luminex-border bg-black/50 space-y-3 font-mono text-xs">
            <div className="flex items-center justify-between border-b border-luminex-border/40 pb-2">
              <div className="flex items-center space-x-2">
                {simulationResult.transfer_possible_without_relocation ? (
                  <CheckCircle2 className="w-5 h-5 text-emerald-400" />
                ) : (
                  <XCircle className="w-5 h-5 text-red-400" />
                )}
                <span className="font-bold text-luminex-text">
                  Space can be added to {simulationResult.target_partition}:{" "}
                  {simulationResult.transfer_possible_without_relocation ? "POSSIBLE" : "NOT POSSIBLE"}
                </span>
              </div>
              <span
                className={`text-[10px] px-2 py-0.5 rounded font-bold ${
                  simulationResult.directly_adjacent
                    ? "bg-emerald-950 text-emerald-300 border border-emerald-600/50"
                    : "bg-red-950 text-red-300 border border-red-600/50"
                }`}
              >
                {simulationResult.directly_adjacent ? "SPACE IS NEXT TO THE DRIVE" : "OTHER SECTIONS IN THE WAY"}
              </span>
            </div>

            <div className="p-3 bg-luminex-surface/50 rounded border border-luminex-border/50 space-y-1">
              <div className="text-[10px] text-luminex-textMuted uppercase font-bold">Things to know:</div>
              <div
                className={`text-xs ${
                  simulationResult.risk_assessment.includes("CRITICAL")
                    ? "text-red-400 font-bold"
                    : "text-luminex-accent"
                }`}
              >
                {simulationResult.risk_assessment}
              </div>
            </div>

            {simulationResult.intervening_partitions.length > 0 && (
              <div className="space-y-1">
                <div className="text-[10px] text-amber-400 font-bold uppercase">
                  Other drive sections in the way:
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {simulationResult.intervening_partitions.map((name, i) => (
                    <span
                      key={i}
                      className="px-2 py-0.5 bg-amber-950/40 border border-amber-600/40 text-amber-200 text-[10px] rounded"
                    >
                      {name}
                    </span>
                  ))}
                </div>
              </div>
            )}

            <div className="space-y-1">
              <div className="text-[10px] text-luminex-textMuted uppercase font-bold">What the check found:</div>
              <ul className="space-y-1 text-[11px] text-luminex-textMuted list-disc pl-4">
                {simulationResult.required_actions.map((act, i) => (
                  <li key={i}>{act}</li>
                ))}
              </ul>
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
