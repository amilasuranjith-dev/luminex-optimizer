import { useShallow } from "zustand/react/shallow";
import React, { useEffect, useState } from "react";
import { useCleanerStore } from "../../store/cleanerStore";
import { useSettingsStore } from "../../store/settingsStore";
import type { CleanCategory } from "../../bindings/CleanCategory";
import {
  ShieldCheck,
  Trash2,
  Play,
  RotateCcw,
  CheckCircle2,
  AlertTriangle,
  History,
  HardDrive,
  FolderOpen,
  Globe,
  Code,
  Shield,
  Sparkles,
} from "lucide-react";

function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const k = 1024;
  const sizes = ["B", "KB", "MB", "GB", "TB"];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return `${(bytes / Math.pow(k, i)).toFixed(1)} ${sizes[i]}`;
}

const CATEGORY_META: Record<
  CleanCategory,
  {
    title: string;
    description: string;
    icon: React.ComponentType<{ className?: string }>;
    risk: "Safe" | "Moderate";
  }
> = {
  SystemJunk: {
    title: "System Junk",
    description: "Windows Temp, WER Crash Dumps, User Temp",
    icon: HardDrive,
    risk: "Safe",
  },
  BrowserCaches: {
    title: "Browser Caches",
    description: "Chrome, Edge, Brave disk cache files (in-use files safely skipped)",
    icon: Globe,
    risk: "Safe",
  },
  DevCaches: {
    title: "Developer Caches",
    description: "npm-cache, gradle transforms-3, pip cache (preserves credentials)",
    icon: Code,
    risk: "Moderate",
  },
  OemLeftovers: {
    title: "OEM Residues",
    description: "C:\\SWSetup and installer residual cache files",
    icon: FolderOpen,
    risk: "Moderate",
  },
};

export const CleanerView: React.FC = () => {
  const {
    selectedCategories,
    isScanning,
    scanError,
    previewPlan,
    selectedPaths,
    dryRun,
    isExecuting,
    executeError,
    lastReport,
    auditHistory,
    loadingAudit,
    toggleCategory,
    togglePathSelection,
    selectAllPaths,
    setDryRun,
    scanSelectedCategories,
    executeClean,
    fetchAuditHistory,
    clearReport,
  } = useCleanerStore(useShallow((s) => ({ selectedCategories: s.selectedCategories, isScanning: s.isScanning, scanError: s.scanError, previewPlan: s.previewPlan, selectedPaths: s.selectedPaths, dryRun: s.dryRun, isExecuting: s.isExecuting, executeError: s.executeError, lastReport: s.lastReport, auditHistory: s.auditHistory, loadingAudit: s.loadingAudit, toggleCategory: s.toggleCategory, togglePathSelection: s.togglePathSelection, selectAllPaths: s.selectAllPaths, setDryRun: s.setDryRun, scanSelectedCategories: s.scanSelectedCategories, executeClean: s.executeClean, fetchAuditHistory: s.fetchAuditHistory, clearReport: s.clearReport })));

  const { settings, updateSetting } = useSettingsStore(useShallow((s) => ({ settings: s.settings, updateSetting: s.updateSetting })));
  const isEnabled = settings.enable_cleaner;

  const [showConfirmModal, setShowConfirmModal] = useState(false);
  const [activeTab, setActiveTab] = useState<"cleaner" | "audit">("cleaner");

  useEffect(() => {
    if (isEnabled) {
      void fetchAuditHistory();
    }
  }, [isEnabled, fetchAuditHistory]);

  const totalSelectedBytes = React.useMemo(() => {
    if (!previewPlan) return 0;
    return previewPlan.candidates
      .filter((c) => selectedPaths.has(c.path))
      .reduce((sum, c) => sum + c.size_bytes, 0);
  }, [previewPlan, selectedPaths]);

  if (!isEnabled) {
    return (
      <div className="space-y-6">
        <div className="p-8 text-center bg-gray-900/60 rounded-xl border border-gray-800">
          <Shield className="w-12 h-12 text-gray-500 mx-auto mb-4" />
          <h2 className="text-xl font-bold text-gray-200 mb-2">System Cleaner is Disabled</h2>
          <p className="text-gray-400 max-w-md mx-auto mb-6 text-sm">
            The System Cleaner module is currently paused. Enable it to run disk space previews,
            safe simulation dry-runs, and system cache cleaning.
          </p>
          <button
            onClick={() => void updateSetting("enable_cleaner", "true")}
            className="px-6 py-2.5 bg-luminex-primary text-black font-semibold rounded-lg hover:bg-luminex-primary/90 transition shadow-lg shadow-luminex-primary/20"
          >
            Enable Cleaner Module
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      {/* Top Banner: Developer Shield Guarantee */}
      <div className="bg-gradient-to-r from-gray-900/90 via-gray-900/80 to-gray-900/90 p-4 rounded-xl border border-luminex-primary/30 shadow-lg relative overflow-hidden">
        <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
          <div className="flex items-start gap-3">
            <div className="p-2 rounded-lg bg-luminex-primary/10 border border-luminex-primary/20 text-luminex-primary shrink-0">
              <ShieldCheck className="w-6 h-6" />
            </div>
            <div>
              <h2 className="text-base font-bold text-gray-100 flex items-center gap-2">
                Developer Shield Active
                <span className="text-[10px] uppercase font-mono px-2 py-0.5 rounded-full bg-emerald-500/20 text-emerald-400 border border-emerald-500/30">
                  Protected
                </span>
              </h2>
              <p className="text-xs text-gray-400 mt-0.5 leading-relaxed">
                Hardware-enforced deny list protects{" "}
                <code className="text-gray-300 font-mono">.git</code>,{" "}
                <code className="text-gray-300 font-mono">.ssh</code>,{" "}
                <code className="text-gray-300 font-mono">.aws</code>,{" "}
                <code className="text-gray-300 font-mono">.azure</code>,{" "}
                <code className="text-gray-300 font-mono">.kube</code>,{" "}
                <code className="text-gray-300 font-mono">.env*</code>,{" "}
                Android SDKs, and VM images (<code className="text-gray-300 font-mono">.vhdx</code>).
              </p>
            </div>
          </div>
          <div className="flex items-center gap-2 self-start md:self-auto shrink-0">
            <button
              onClick={() => setActiveTab(activeTab === "cleaner" ? "audit" : "cleaner")}
              className={`flex items-center gap-2 px-3 py-1.5 rounded-lg text-xs font-medium border transition ${
                activeTab === "audit"
                  ? "bg-luminex-primary/20 border-luminex-primary text-luminex-primary"
                  : "bg-gray-800 border-gray-700 text-gray-300 hover:bg-gray-750"
              }`}
            >
              <History className="w-3.5 h-3.5" />
              Audit Log ({auditHistory.length})
            </button>
          </div>
        </div>
      </div>

      {activeTab === "audit" ? (
        /* Audit History View */
        <div className="bg-gray-900/60 rounded-xl border border-gray-800 p-5 space-y-4">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-sm font-bold text-gray-200">Cleaning Audit History</h3>
              <p className="text-xs text-gray-400">
                Immutable ledger of all dry-run previews and permanent operations.
              </p>
            </div>
            <button
              onClick={() => void fetchAuditHistory()}
              disabled={loadingAudit}
              className="flex items-center gap-1.5 px-3 py-1 bg-gray-800 hover:bg-gray-700 text-gray-300 text-xs rounded border border-gray-700 transition"
            >
              <RotateCcw className={`w-3 h-3 ${loadingAudit ? "animate-spin" : ""}`} />
              Refresh
            </button>
          </div>

          {auditHistory.length === 0 ? (
            <div className="text-center py-12 text-gray-500 text-xs">
              No audit records found yet. Run a preview or cleaning pass to record entries.
            </div>
          ) : (
            <div className="overflow-x-auto max-h-[500px]">
              <table className="w-full text-left text-xs text-gray-300">
                <thead className="bg-gray-950 text-gray-400 uppercase tracking-wider font-mono text-[10px] sticky top-0">
                  <tr>
                    <th className="py-2.5 px-3">Time</th>
                    <th className="py-2.5 px-3">Mode</th>
                    <th className="py-2.5 px-3">Category</th>
                    <th className="py-2.5 px-3">Path</th>
                    <th className="py-2.5 px-3 text-right">Freed</th>
                    <th className="py-2.5 px-3 text-center">Status</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-gray-800 font-mono">
                  {auditHistory.map((entry) => (
                    <tr key={entry.id} className="hover:bg-gray-850/50">
                      <td className="py-2 px-3 text-gray-400">
                        {new Date(entry.timestamp_ms).toLocaleTimeString()}
                      </td>
                      <td className="py-2 px-3">
                        <span
                          className={`px-1.5 py-0.5 rounded text-[10px] uppercase font-bold ${
                            entry.mode === "dry_run"
                              ? "bg-blue-500/10 text-blue-400 border border-blue-500/20"
                              : "bg-amber-500/10 text-amber-400 border border-amber-500/20"
                          }`}
                        >
                          {entry.mode}
                        </span>
                      </td>
                      <td className="py-2 px-3 text-gray-300">{entry.category}</td>
                      <td className="py-2 px-3 text-gray-400 truncate max-w-xs" title={entry.path}>
                        {entry.path}
                      </td>
                      <td className="py-2 px-3 text-right text-gray-200">
                        {formatBytes(entry.bytes_freed)}
                      </td>
                      <td className="py-2 px-3 text-center">
                        {entry.success ? (
                          <span className="text-emerald-400 font-bold">OK</span>
                        ) : (
                          <span className="text-red-400 font-bold">SKIPPED</span>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      ) : (
        /* Cleaner Scan & Execution View */
        <div className="space-y-6">
          {/* Last Execution Report Alert */}
          {lastReport && (
            <div className="p-4 rounded-xl border border-emerald-500/30 bg-emerald-950/20 flex items-start justify-between gap-4">
              <div className="flex items-start gap-3">
                <CheckCircle2 className="w-5 h-5 text-emerald-400 shrink-0 mt-0.5" />
                <div>
                  <h4 className="text-sm font-bold text-emerald-300">
                    {lastReport.dry_run ? "Dry-Run Simulation Complete" : "Clean Execution Succeeded"}
                  </h4>
                  <p className="text-xs text-gray-300 mt-1">
                    {lastReport.dry_run ? "Simulated reclaim of" : "Permanently freed"}{" "}
                    <strong className="text-white font-mono">{formatBytes(lastReport.freed_bytes)}</strong>{" "}
                    across <strong className="text-white">{lastReport.deleted_count}</strong> items.
                    {lastReport.skipped_count > 0 && (
                      <span className="text-amber-400 ml-2">
                        ({lastReport.skipped_count} locked or protected paths safely skipped)
                      </span>
                    )}
                  </p>
                </div>
              </div>
              <button
                onClick={clearReport}
                className="text-xs text-gray-400 hover:text-gray-200 underline"
              >
                Dismiss
              </button>
            </div>
          )}

          {/* Category Selection Grid */}
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4">
            {(Object.keys(CATEGORY_META) as CleanCategory[]).map((cat) => {
              const meta = CATEGORY_META[cat];
              const isSelected = selectedCategories.includes(cat);
              const Icon = meta.icon;

              return (
                <div
                  key={cat}
                  onClick={() => toggleCategory(cat)}
                  className={`p-4 rounded-xl border cursor-pointer transition-all duration-150 flex flex-col justify-between ${
                    isSelected
                      ? "bg-gray-850 border-luminex-primary/60 shadow-md shadow-luminex-primary/5"
                      : "bg-gray-900/40 border-gray-800 hover:border-gray-700 opacity-60"
                  }`}
                >
                  <div>
                    <div className="flex items-center justify-between mb-3">
                      <div className="p-2 rounded-lg bg-gray-800 text-gray-200">
                        <Icon className="w-5 h-5 text-luminex-primary" />
                      </div>
                      <input
                        type="checkbox"
                        checked={isSelected}
                        onChange={() => {}} // Controlled by parent div
                        className="rounded bg-gray-800 border-gray-700 text-luminex-primary focus:ring-0"
                      />
                    </div>
                    <h3 className="text-sm font-bold text-gray-100">{meta.title}</h3>
                    <p className="text-xs text-gray-400 mt-1 leading-relaxed">
                      {meta.description}
                    </p>
                  </div>
                  <div className="mt-4 pt-3 border-t border-gray-800 flex items-center justify-between text-[11px]">
                    <span className="text-gray-500 font-mono">Risk Level</span>
                    <span
                      className={`font-semibold px-2 py-0.5 rounded-full ${
                        meta.risk === "Safe"
                          ? "bg-emerald-500/10 text-emerald-400 border border-emerald-500/20"
                          : "bg-amber-500/10 text-amber-400 border border-amber-500/20"
                      }`}
                    >
                      {meta.risk}
                    </span>
                  </div>
                </div>
              );
            })}
          </div>

          {/* Scan Action Controls */}
          <div className="flex flex-col sm:flex-row items-center justify-between gap-4 p-4 bg-gray-900/60 rounded-xl border border-gray-800">
            <div className="text-xs text-gray-400">
              Selected categories:{" "}
              <strong className="text-gray-200 font-mono">{selectedCategories.length}</strong> of 4
            </div>
            <button
              onClick={() => void scanSelectedCategories()}
              disabled={isScanning || selectedCategories.length === 0}
              className="flex items-center gap-2 px-6 py-2.5 bg-luminex-primary text-black font-semibold rounded-lg hover:bg-luminex-primary/90 disabled:opacity-50 transition shadow-lg shadow-luminex-primary/20 text-xs tracking-wide uppercase"
            >
              <Play className={`w-3.5 h-3.5 fill-black ${isScanning ? "animate-spin" : ""}`} />
              {isScanning ? "Scanning Allowlisted Roots..." : "Scan Selected Roots"}
            </button>
          </div>

          {scanError && (
            <div className="p-3 text-xs bg-red-950/30 border border-red-500/30 text-red-400 rounded-lg flex items-center gap-2">
              <AlertTriangle className="w-4 h-4 shrink-0" />
              {scanError}
            </div>
          )}

          {/* Preview Plan Results */}
          {previewPlan && (
            <div className="space-y-4 bg-gray-900/60 rounded-xl border border-gray-800 p-5">
              <div className="flex flex-col md:flex-row md:items-center justify-between gap-4 pb-4 border-b border-gray-800">
                <div>
                  <div className="flex items-center gap-2">
                    <h3 className="text-sm font-bold text-gray-100">
                      Scan Results Preview
                    </h3>
                    <span className="text-[10px] font-mono px-2 py-0.5 rounded bg-gray-800 text-gray-400 border border-gray-700">
                      Plan ID: {previewPlan.plan_id}
                    </span>
                  </div>
                  <p className="text-xs text-gray-400 mt-1">
                    Found{" "}
                    <strong className="text-gray-200 font-mono">
                      {previewPlan.candidates.length}
                    </strong>{" "}
                    items totaling{" "}
                    <strong className="text-luminex-primary font-mono">
                      {formatBytes(previewPlan.total_bytes)}
                    </strong>
                    .
                  </p>
                </div>

                {/* Dry Run & Action Toggle */}
                <div className="flex flex-wrap items-center gap-3">
                  <div className="flex items-center gap-2 bg-gray-800/80 px-3 py-1.5 rounded-lg border border-gray-700">
                    <input
                      type="checkbox"
                      id="dryRunToggle"
                      checked={dryRun}
                      onChange={(e) => setDryRun(e.target.checked)}
                      className="rounded bg-gray-900 border-gray-600 text-luminex-primary focus:ring-0"
                    />
                    <label
                      htmlFor="dryRunToggle"
                      className="text-xs font-medium text-gray-200 cursor-pointer flex items-center gap-1.5"
                    >
                      <Sparkles className="w-3 h-3 text-cyan-400" />
                      Dry Run Simulation
                    </label>
                  </div>

                  <button
                    onClick={() => {
                      if (dryRun) {
                        void executeClean();
                      } else {
                        setShowConfirmModal(true);
                      }
                    }}
                    disabled={isExecuting || selectedPaths.size === 0}
                    className={`flex items-center gap-2 px-5 py-2 rounded-lg font-semibold text-xs transition shadow-lg ${
                      dryRun
                        ? "bg-cyan-500 hover:bg-cyan-400 text-black shadow-cyan-500/20"
                        : "bg-red-500 hover:bg-red-600 text-white shadow-red-500/20"
                    } disabled:opacity-50`}
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                    {isExecuting
                      ? "Cleaning..."
                      : dryRun
                      ? `Simulate Clean (${formatBytes(totalSelectedBytes)})`
                      : `Permanent Clean (${formatBytes(totalSelectedBytes)})`}
                  </button>
                </div>
              </div>

              {executeError && (
                <div className="p-3 text-xs bg-red-950/30 border border-red-500/30 text-red-400 rounded-lg flex items-center gap-2">
                  <AlertTriangle className="w-4 h-4 shrink-0" />
                  {executeError}
                </div>
              )}

              {/* Candidates Selection Header */}
              <div className="flex items-center justify-between text-xs text-gray-400 px-1">
                <div className="flex items-center gap-2">
                  <button
                    onClick={() => selectAllPaths(true)}
                    className="hover:text-gray-200 underline"
                  >
                    Select All
                  </button>
                  <span>•</span>
                  <button
                    onClick={() => selectAllPaths(false)}
                    className="hover:text-gray-200 underline"
                  >
                    Deselect All
                  </button>
                </div>
                <span>
                  Selected: {selectedPaths.size} of {previewPlan.candidates.length} (
                  {formatBytes(totalSelectedBytes)})
                </span>
              </div>

              {/* Candidates List Table */}
              <div className="overflow-x-auto max-h-[400px] border border-gray-800 rounded-lg">
                <table className="w-full text-left text-xs text-gray-300">
                  <thead className="bg-gray-950 text-gray-400 uppercase tracking-wider font-mono text-[10px] sticky top-0">
                    <tr>
                      <th className="py-2.5 px-3 w-10 text-center">
                        <input
                          type="checkbox"
                          checked={selectedPaths.size === previewPlan.candidates.length}
                          onChange={(e) => selectAllPaths(e.target.checked)}
                          className="rounded bg-gray-800 border-gray-700 text-luminex-primary focus:ring-0"
                        />
                      </th>
                      <th className="py-2.5 px-3">Path</th>
                      <th className="py-2.5 px-3">Category</th>
                      <th className="py-2.5 px-3">Risk</th>
                      <th className="py-2.5 px-3 text-right">Size</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-gray-800 font-mono">
                    {previewPlan.candidates.map((cand) => {
                      const isChecked = selectedPaths.has(cand.path);
                      return (
                        <tr
                          key={cand.path}
                          onClick={() => togglePathSelection(cand.path)}
                          className={`cursor-pointer transition ${
                            isChecked ? "bg-gray-850/60" : "opacity-60 hover:opacity-100"
                          }`}
                        >
                          <td className="py-2 px-3 text-center">
                            <input
                              type="checkbox"
                              checked={isChecked}
                              onChange={() => {}} // Controlled by row
                              className="rounded bg-gray-800 border-gray-700 text-luminex-primary focus:ring-0"
                            />
                          </td>
                          <td className="py-2 px-3 text-gray-300 truncate max-w-sm" title={cand.path}>
                            {cand.path}
                          </td>
                          <td className="py-2 px-3 text-gray-400">{cand.category}</td>
                          <td className="py-2 px-3">
                            <span
                              className={`px-1.5 py-0.5 rounded text-[10px] font-sans font-bold ${
                                cand.risk === "Safe"
                                  ? "bg-emerald-500/10 text-emerald-400 border border-emerald-500/20"
                                  : "bg-amber-500/10 text-amber-400 border border-amber-500/20"
                              }`}
                            >
                              {cand.risk}
                            </span>
                          </td>
                          <td className="py-2 px-3 text-right text-gray-100 font-bold">
                            {formatBytes(cand.size_bytes)}
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </div>
          )}
        </div>
      )}

      {/* Irreversible Clean Confirmation Modal */}
      {showConfirmModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4">
          <div className="bg-gray-900 border border-red-500/40 rounded-xl max-w-md w-full p-6 shadow-2xl space-y-4">
            <div className="flex items-center gap-3 text-red-400">
              <AlertTriangle className="w-6 h-6 shrink-0" />
              <h3 className="text-base font-bold text-gray-100">
                Confirm Permanent Deletion
              </h3>
            </div>
            <p className="text-xs text-gray-300 leading-relaxed">
              You are about to permanently delete{" "}
              <strong className="text-white font-mono">{selectedPaths.size}</strong> selected items
              totaling{" "}
              <strong className="text-red-400 font-mono">{formatBytes(totalSelectedBytes)}</strong>.
            </p>
            <div className="p-3 bg-red-950/20 border border-red-500/20 rounded-lg text-[11px] text-gray-400 leading-relaxed">
              Developer Shield active: sensitive repositories (.git), credentials, and VM images
              are guarded and will not be touched.
            </div>
            <div className="flex items-center justify-end gap-3 pt-2">
              <button
                onClick={() => setShowConfirmModal(false)}
                className="px-4 py-2 bg-gray-800 hover:bg-gray-700 text-gray-300 text-xs font-semibold rounded-lg transition"
              >
                Cancel
              </button>
              <button
                onClick={async () => {
                  setShowConfirmModal(false);
                  await executeClean();
                }}
                disabled={isExecuting}
                className="px-5 py-2 bg-red-600 hover:bg-red-500 text-white text-xs font-semibold rounded-lg transition shadow-lg shadow-red-600/30"
              >
                Permanently Clean
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
