import { useShallow } from "zustand/react/shallow";
import React, { useEffect, useState } from "react";
import { useDevToolsStore } from "../../store/devToolsStore";
import { useSettingsStore } from "../../store/settingsStore";
import { StorageDonutChart } from "../../components/charts";
import {
  artifactKindLabel,
  groupArtifactsByKind,
  sortArtifactsForDisplay,
} from "./artifactGroups";
import {
  Wrench,
  Trash2,
  FileText,
  Globe,
  Zap,
  CheckCircle2,
  AlertTriangle,
  RotateCcw,
  Sparkles,
  ArrowRight,
  Shield,
  Layers,
  Plus,
} from "lucide-react";

function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const k = 1024;
  const sizes = ["B", "KB", "MB", "GB", "TB"];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return `${(bytes / Math.pow(k, i)).toFixed(1)} ${sizes[i]}`;
}

export const DevToolsView: React.FC = () => {
  const {
    activeSubTab,
    setActiveSubTab,

    // node_modules
    modules,
    scanningModules,
    cleaningModules,
    modulesError,
    selectedModules,
    dryRunModules,
    stalenessDays,
    lastSweepReport,
    scanArtifacts,
    setStalenessDays,
    toggleModuleSelection,
    selectAllModules,
    setDryRunModules,
    cleanSelectedArtifacts,

    // PATH doctor
    pathReport,
    loadingPath,
    pathError,
    applyingPath,
    pathSuccessMessage,
    diagnosePath,
    applyPathClean,
    rollbackPath,

    // Hosts
    hostsProfiles,
    hostsError,
    fetchHostsProfiles,
    toggleProfileActive,
    addHostsRule,
    removeHostsRule,
    addNewProfile,

    // Throttle
    throttleStatus,
    loadingThrottle,
    fetchThrottleStatus,
  } = useDevToolsStore(useShallow((s) => ({ activeSubTab: s.activeSubTab, setActiveSubTab: s.setActiveSubTab, modules: s.modules, scanningModules: s.scanningModules, cleaningModules: s.cleaningModules, modulesError: s.modulesError, selectedModules: s.selectedModules, dryRunModules: s.dryRunModules, stalenessDays: s.stalenessDays, lastSweepReport: s.lastSweepReport, scanArtifacts: s.scanArtifacts, setStalenessDays: s.setStalenessDays, toggleModuleSelection: s.toggleModuleSelection, selectAllModules: s.selectAllModules, setDryRunModules: s.setDryRunModules, cleanSelectedArtifacts: s.cleanSelectedArtifacts, pathReport: s.pathReport, loadingPath: s.loadingPath, pathError: s.pathError, applyingPath: s.applyingPath, pathSuccessMessage: s.pathSuccessMessage, diagnosePath: s.diagnosePath, applyPathClean: s.applyPathClean, rollbackPath: s.rollbackPath, hostsProfiles: s.hostsProfiles, hostsError: s.hostsError, fetchHostsProfiles: s.fetchHostsProfiles, toggleProfileActive: s.toggleProfileActive, addHostsRule: s.addHostsRule, removeHostsRule: s.removeHostsRule, addNewProfile: s.addNewProfile, throttleStatus: s.throttleStatus, loadingThrottle: s.loadingThrottle, fetchThrottleStatus: s.fetchThrottleStatus })));

  const { settings, updateSetting } = useSettingsStore(useShallow((s) => ({ settings: s.settings, updateSetting: s.updateSetting })));
  const isEnabled = settings.enable_dev_toolkit;

  const [confirmSweepDelete, setConfirmSweepDelete] = useState(false);
  const [newProfileName, setNewProfileName] = useState("");
  const [newIp, setNewIp] = useState("127.0.0.1");
  const [newHostname, setNewHostname] = useState("");
  const [selectedProfileForNewRule, setSelectedProfileForNewRule] = useState("");

  useEffect(() => {
    if (isEnabled) {
      if (activeSubTab === "modules" && modules.length === 0) {
        void scanArtifacts(stalenessDays);
      } else if (activeSubTab === "path" && !pathReport) {
        void diagnosePath();
      } else if (activeSubTab === "hosts" && hostsProfiles.length === 0) {
        void fetchHostsProfiles();
      } else if (activeSubTab === "throttle") {
        void fetchThrottleStatus();
      }
    }
  }, [isEnabled, activeSubTab, scanArtifacts, diagnosePath, fetchHostsProfiles, fetchThrottleStatus, modules.length, pathReport, hostsProfiles.length, stalenessDays]);

  if (!isEnabled) {
    return (
      <div className="space-y-6">
        <div className="p-8 text-center bg-gray-900/60 rounded-xl border border-gray-800">
          <Wrench className="w-12 h-12 text-gray-500 mx-auto mb-4" />
          <h2 className="text-xl font-bold text-gray-200 mb-2">Project tools are turned off</h2>
          <p className="text-gray-400 max-w-md mx-auto mb-6 text-sm">
            Turn them on to remove unused project files, check app paths, manage website address
            groups, and see whether your PC slows down while building projects.
          </p>
          <button
            onClick={() => void updateSetting("enable_dev_toolkit", "true")}
            className="px-6 py-2.5 bg-luminex-primary text-black font-semibold rounded-lg hover:bg-luminex-primary/90 transition shadow-lg shadow-luminex-primary/20 text-xs uppercase tracking-wider"
          >
            Turn on project tools
          </button>
        </div>
      </div>
    );
  }

  const totalSelectedModulesBytes = modules
    .filter((m) => selectedModules.has(m.artifact_id))
    .reduce((sum, m) => sum + m.size_bytes, 0);

  return (
    <div className="space-y-6">
      {/* Sub-tab Switcher Header */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 border-b border-gray-800 pb-4">
        <div>
          <h2 className="text-lg font-bold text-gray-100 flex items-center gap-2">
            <Wrench className="w-5 h-5 text-luminex-primary" />
            Project tools
          </h2>
          <p className="text-xs text-gray-400 mt-0.5">
            Clean up project files, check app paths, manage website address groups, and view build speed.
          </p>
        </div>

        <div className="flex items-center gap-1 bg-gray-900 p-1 rounded-xl border border-gray-800 text-xs">
          <button
            onClick={() => {
              setActiveSubTab("modules");
              if (modules.length === 0) void scanArtifacts(stalenessDays);
            }}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg transition font-medium ${
              activeSubTab === "modules"
                ? "bg-luminex-primary text-black font-bold shadow-md shadow-luminex-primary/20"
                : "text-gray-400 hover:text-gray-200"
            }`}
          >
            <Trash2 className="w-3.5 h-3.5" />
            Project files
          </button>
          <button
            onClick={() => {
              setActiveSubTab("path");
              if (!pathReport) void diagnosePath();
            }}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg transition font-medium ${
              activeSubTab === "path"
                ? "bg-luminex-primary text-black font-bold shadow-md shadow-luminex-primary/20"
                : "text-gray-400 hover:text-gray-200"
            }`}
          >
            <FileText className="w-3.5 h-3.5" />
            App paths
          </button>
          <button
            onClick={() => {
              setActiveSubTab("hosts");
              if (hostsProfiles.length === 0) void fetchHostsProfiles();
            }}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg transition font-medium ${
              activeSubTab === "hosts"
                ? "bg-luminex-primary text-black font-bold shadow-md shadow-luminex-primary/20"
                : "text-gray-400 hover:text-gray-200"
            }`}
          >
            <Globe className="w-3.5 h-3.5" />
            Website groups
          </button>
          <button
            onClick={() => {
              setActiveSubTab("throttle");
              void fetchThrottleStatus();
            }}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg transition font-medium ${
              activeSubTab === "throttle"
                ? "bg-luminex-primary text-black font-bold shadow-md shadow-luminex-primary/20"
                : "text-gray-400 hover:text-gray-200"
            }`}
          >
            <Zap className="w-3.5 h-3.5" />
            Build speed
          </button>
        </div>
      </div>

      {/* =================================================================== */}
      {/* 1. node_modules Sweeper Sub-view                                     */}
      {/* =================================================================== */}
      {activeSubTab === "modules" && (
        <div className="space-y-6">
          {/* Controls Bar */}
          <div className="p-4 bg-gray-900/60 rounded-xl border border-gray-800 flex flex-col md:flex-row md:items-center justify-between gap-4">
            <div className="flex flex-wrap items-center gap-4 text-xs text-gray-300">
              <div className="flex items-center gap-2">
                <span>Unused for at least:</span>
                <input
                  type="number"
                  min="7"
                  max="365"
                  value={stalenessDays}
                  onChange={(e) => setStalenessDays(Number(e.target.value))}
                  className="w-16 px-2 py-1 bg-gray-800 border border-gray-700 rounded text-center text-luminex-primary font-mono text-xs focus:ring-0"
                />
                <span className="text-gray-400">days</span>
              </div>
              <span className="text-gray-600 hidden md:inline">|</span>
              <div className="text-gray-400">
                Found: <strong className="text-gray-100 font-mono">{modules.length}</strong> projects
              </div>
            </div>

            <div className="flex items-center gap-3">
              <button
                onClick={() => void scanArtifacts(stalenessDays)}
                disabled={scanningModules}
                className="flex items-center gap-1.5 px-4 py-2 bg-gray-800 hover:bg-gray-750 text-gray-200 text-xs rounded-lg border border-gray-700 transition"
              >
                <RotateCcw className={`w-3.5 h-3.5 ${scanningModules ? "animate-spin" : ""}`} />
                {scanningModules ? "Checking…" : "Check again"}
              </button>

              <div className="flex items-center gap-2 bg-gray-800/80 px-3 py-1.5 rounded-lg border border-gray-700">
                <input
                  type="checkbox"
                  id="sweepDryRun"
                  checked={dryRunModules}
                  onChange={(e) => setDryRunModules(e.target.checked)}
                  className="rounded bg-gray-900 border-gray-600 text-luminex-primary focus:ring-0"
                />
                <label
                  htmlFor="sweepDryRun"
                  className="text-xs text-gray-200 cursor-pointer flex items-center gap-1"
                >
                  <Sparkles className="w-3 h-3 text-cyan-400" />
                  Preview first
                </label>
              </div>

              <button
                onClick={() => {
                  if (dryRunModules) {
                    void cleanSelectedArtifacts();
                  } else {
                    setConfirmSweepDelete(true);
                  }
                }}
                disabled={cleaningModules || selectedModules.size === 0}
                className={`flex items-center gap-2 px-5 py-2 rounded-lg font-semibold text-xs transition shadow-lg ${
                  dryRunModules
                    ? "bg-cyan-500 hover:bg-cyan-400 text-black shadow-cyan-500/20"
                    : "bg-red-500 hover:bg-red-600 text-white shadow-red-500/20"
                } disabled:opacity-50`}
              >
                <Trash2 className="w-3.5 h-3.5" />
                {cleaningModules
                  ? "Cleaning…"
                  : dryRunModules
                  ? `Preview removal (${formatBytes(totalSelectedModulesBytes)})`
                  : `Delete project files (${formatBytes(totalSelectedModulesBytes)})`}
              </button>
            </div>
          </div>

          {modulesError && (
            <div className="p-3 text-xs bg-red-950/30 border border-red-500/30 text-red-400 rounded-lg flex items-center gap-2">
              <AlertTriangle className="w-4 h-4 shrink-0" />
              {modulesError}
            </div>
          )}

          {lastSweepReport && (
            <div className="p-4 rounded-xl border border-emerald-500/30 bg-emerald-950/20 flex items-start gap-3">
              <CheckCircle2 className="w-5 h-5 text-emerald-400 shrink-0 mt-0.5" />
              <div>
                <h4 className="text-sm font-bold text-emerald-300">
                  {lastSweepReport.dry_run ? "Preview complete" : "Cleanup complete"}
                </h4>
                <p className="text-xs text-gray-300 mt-1">
                  Saved{" "}
                  <strong className="text-white font-mono">{formatBytes(lastSweepReport.freed_bytes)}</strong>{" "}
                  across <strong className="text-white">{lastSweepReport.deleted_count}</strong> project
                  folders.
                </p>
              </div>
            </div>
          )}

          {/* Modules Table */}
          <div className="bg-gray-900/60 rounded-xl border border-gray-800 p-5 space-y-4">
            <div className="flex items-center justify-between text-xs text-gray-400">
              <div className="flex items-center gap-2">
                <button
                  onClick={() => selectAllModules(true)}
                  className="hover:text-gray-200 underline"
                >
                  Select All
                </button>
                <span>•</span>
                <button
                  onClick={() => selectAllModules(false)}
                  className="hover:text-gray-200 underline"
                >
                  Deselect All
                </button>
              </div>
              <span>
                Selected: {selectedModules.size} of {modules.length} (
                {formatBytes(totalSelectedModulesBytes)})
              </span>
            </div>

            {modules.length > 0 && (
              <div className="grid grid-cols-1 md:grid-cols-[220px_1fr] gap-4 items-center">
                <StorageDonutChart
                  data={groupArtifactsByKind(modules)}
                  centerValue={formatBytes(modules.reduce((sum, m) => sum + m.size_bytes, 0))}
                  centerLabel="Space to free"
                />
                <ul className="text-xs text-gray-300 space-y-1 font-mono">
                  {groupArtifactsByKind(modules).map((slice) => (
                    <li key={slice.name} className="flex justify-between gap-3">
                      <span>
                        {slice.name} ({slice.count})
                      </span>
                      <span className="text-gray-100 font-bold">{formatBytes(slice.value)}</span>
                    </li>
                  ))}
                </ul>
              </div>
            )}

            {modules.length === 0 ? (
              <div className="text-center py-12 text-gray-500 text-xs">
                {scanningModules
                  ? "Looking for unused project files…"
                  : "No unused project files found. Your folders are up to date!"
                }
              </div>
            ) : (
              <div className="overflow-x-auto max-h-[450px] border border-gray-800 rounded-lg">
                <table className="w-full text-left text-xs text-gray-300">
                  <thead className="bg-gray-950 text-gray-400 uppercase tracking-wider font-mono text-[10px] sticky top-0">
                    <tr>
                      <th className="py-2.5 px-3 w-10 text-center">
                        <input
                          type="checkbox"
                          checked={selectedModules.size === modules.length}
                          onChange={(e) => selectAllModules(e.target.checked)}
                          className="rounded bg-gray-800 border-gray-700 text-luminex-primary focus:ring-0"
                        />
                      </th>
                      <th className="py-2.5 px-3">Project folder</th>
                      <th className="py-2.5 px-3">File type</th>
                      <th className="py-2.5 px-3">Last used</th>
                      <th className="py-2.5 px-3 text-right">Size</th>
                      <th className="py-2.5 px-3">File location</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-gray-800 font-mono">
                    {sortArtifactsForDisplay(modules).map((m) => {
                      const isChecked = selectedModules.has(m.artifact_id);
                      return (
                        <tr
                          key={m.artifact_id}
                          onClick={() => toggleModuleSelection(m.artifact_id)}
                          className={`cursor-pointer transition ${
                            isChecked ? "bg-gray-850/60" : "opacity-60 hover:opacity-100"
                          }`}
                        >
                          <td className="py-2 px-3 text-center">
                            <input
                              type="checkbox"
                              checked={isChecked}
                              onChange={() => {}}
                              className="rounded bg-gray-800 border-gray-700 text-luminex-primary focus:ring-0"
                            />
                          </td>
                          <td className="py-2 px-3 text-gray-200 truncate max-w-sm" title={m.project_path}>
                            {m.project_path}
                          </td>
                          <td className="py-2 px-3">
                            <span className="px-2 py-0.5 rounded text-[10px] font-sans font-bold bg-blue-500/10 text-blue-400 border border-blue-500/20 uppercase">
                              {artifactKindLabel(m.kind)}
                            </span>
                          </td>
                          <td className="py-2 px-3 text-amber-400 font-bold">
                            {m.days_idle} days
                          </td>
                          <td className="py-2 px-3 text-right text-gray-100 font-bold">
                            {formatBytes(m.size_bytes)}
                          </td>
                          <td className="py-2 px-3 text-gray-400 font-mono text-[11px]">
                            <code className="block truncate max-w-xs" title={m.artifact_path}>{m.artifact_path}</code>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )}
          </div>

          {confirmSweepDelete && (
            <div
              className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4"
              role="presentation"
            >
              <div
                role="dialog"
                aria-modal="true"
                aria-labelledby="confirm-sweep-delete-title"
                className="w-full max-w-md rounded-xl border border-red-500/40 bg-[#0b1220] p-6 shadow-2xl"
              >
                <div className="flex items-start gap-3">
                  <AlertTriangle className="mt-0.5 h-5 w-5 shrink-0 text-red-400" />
                  <div>
                    <h3
                      id="confirm-sweep-delete-title"
                      className="text-sm font-bold text-gray-100"
                    >
                      Delete selected project files permanently?
                    </h3>
                    <p className="mt-2 text-xs text-gray-300">
                      This will permanently delete{" "}
                      <strong className="text-white">{selectedModules.size}</strong> selected
                      folder{selectedModules.size === 1 ? "" : "s"} (
                      <strong className="text-white font-mono">
                        {formatBytes(totalSelectedModulesBytes)}
                      </strong>
                      ). This cannot be undone.
                    </p>
                  </div>
                </div>
                <div className="mt-5 flex justify-end gap-2">
                  <button
                    type="button"
                    onClick={() => setConfirmSweepDelete(false)}
                    className="rounded-lg border border-gray-700 bg-gray-800 px-4 py-2 text-xs text-gray-200 hover:bg-gray-700"
                  >
                    Cancel
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      setConfirmSweepDelete(false);
                      void cleanSelectedArtifacts(true);
                    }}
                    className="rounded-lg bg-red-500 px-4 py-2 text-xs font-semibold text-white hover:bg-red-600"
                  >
                    Delete permanently
                  </button>
                </div>
              </div>
            </div>
          )}
        </div>
      )}

      {/* =================================================================== */}
      {/* 2. PATH Doctor Sub-view                                              */}
      {/* =================================================================== */}
      {activeSubTab === "path" && (
        <div className="space-y-6">
          {/* Top Banner & Stats */}
          <div className="bg-gray-900/60 rounded-xl border border-gray-800 p-5 space-y-4">
            <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
              <div>
                <h3 className="text-sm font-bold text-gray-100 flex items-center gap-2">
                  <FileText className="w-4 h-4 text-luminex-primary" />
                  App path check
                </h3>
                <p className="text-xs text-gray-400 mt-1">
                  Your current settings are saved before changes, so you can undo them. Shortcuts
                  such as <code className="text-gray-300 font-mono">%USERPROFILE%</code> are kept
                  intact.
                </p>
              </div>

              <div className="flex items-center gap-3">
                <button
                  onClick={() => void diagnosePath()}
                  disabled={loadingPath}
                  className="flex items-center gap-1.5 px-3 py-1.5 bg-gray-800 hover:bg-gray-750 text-gray-200 text-xs rounded-lg border border-gray-700 transition"
                >
                  <RotateCcw className={`w-3.5 h-3.5 ${loadingPath ? "animate-spin" : ""}`} />
                  Check paths
                </button>
                <button
                  onClick={() => void rollbackPath()}
                  disabled={applyingPath || !pathReport?.backup_available}
                  className="flex items-center gap-1.5 px-3 py-1.5 bg-gray-800 hover:bg-gray-750 text-amber-300 text-xs rounded-lg border border-amber-500/30 transition disabled:opacity-40"
                >
                  <RotateCcw className="w-3.5 h-3.5" />
                  Undo changes
                </button>
                <button
                  onClick={() => void applyPathClean()}
                  disabled={applyingPath || !pathReport || (pathReport.missing_count === 0 && pathReport.duplicate_count === 0)}
                  className="flex items-center gap-1.5 px-4 py-1.5 bg-luminex-primary hover:bg-luminex-primary/90 text-black font-semibold text-xs rounded-lg transition disabled:opacity-40 shadow-lg shadow-luminex-primary/20"
                >
                  <Sparkles className="w-3.5 h-3.5" />
                  Fix paths
                </button>
              </div>
            </div>

            {pathSuccessMessage && (
              <div className="p-3 text-xs bg-emerald-950/30 border border-emerald-500/30 text-emerald-300 rounded-lg flex items-center gap-2">
                <CheckCircle2 className="w-4 h-4 shrink-0" />
                {pathSuccessMessage}
              </div>
            )}

            {pathError && (
              <div className="p-3 text-xs bg-red-950/30 border border-red-500/30 text-red-400 rounded-lg flex items-center gap-2">
                <AlertTriangle className="w-4 h-4 shrink-0" />
                {pathError}
              </div>
            )}

            {/* Metric Pills */}
            {pathReport && (
              <div className="grid grid-cols-2 md:grid-cols-4 gap-3 pt-2">
                <div className="p-3 rounded-lg bg-gray-950 border border-gray-800">
                  <span className="text-[10px] text-gray-500 uppercase font-mono">Paths checked</span>
                  <p className="text-lg font-bold text-gray-200 mt-0.5">{pathReport.total_count}</p>
                </div>
                <div className="p-3 rounded-lg bg-gray-950 border border-gray-800">
                  <span className="text-[10px] text-gray-500 uppercase font-mono">Missing paths</span>
                  <p className={`text-lg font-bold mt-0.5 ${pathReport.missing_count > 0 ? "text-red-400" : "text-emerald-400"}`}>
                    {pathReport.missing_count}
                  </p>
                </div>
                <div className="p-3 rounded-lg bg-gray-950 border border-gray-800">
                  <span className="text-[10px] text-gray-500 uppercase font-mono">Duplicates</span>
                  <p className={`text-lg font-bold mt-0.5 ${pathReport.duplicate_count > 0 ? "text-amber-400" : "text-emerald-400"}`}>
                    {pathReport.duplicate_count}
                  </p>
                </div>
                <div className="p-3 rounded-lg bg-gray-950 border border-gray-800">
                  <span className="text-[10px] text-gray-500 uppercase font-mono">Program conflicts</span>
                  <p className="text-lg font-bold text-cyan-400 mt-0.5">
                    {pathReport.shadowed.length}
                  </p>
                </div>
              </div>
            )}
          </div>

          {/* Shadowed Binaries Alert Card */}
          {pathReport && pathReport.shadowed.length > 0 && (
            <div className="p-4 bg-gray-900/80 rounded-xl border border-cyan-500/30 space-y-3">
              <h4 className="text-xs font-bold text-cyan-300 uppercase tracking-wider flex items-center gap-2">
                <Layers className="w-4 h-4 text-cyan-400" />
                Program name conflicts
              </h4>
              <p className="text-xs text-gray-400">
                More than one version of a program was found. The first location listed is the one
                your computer uses.
              </p>
              <div className="space-y-2">
                {pathReport.shadowed.map((s) => (
                  <div key={s.binary_name} className="p-2.5 rounded bg-gray-950 border border-gray-800 text-xs font-mono">
                    <span className="text-luminex-primary font-bold">{s.binary_name}</span>:
                    <div className="mt-1 text-gray-300 flex items-center gap-1.5">
                      <span className="text-emerald-400 font-bold">[USED]</span> {s.primary_path}
                    </div>
                    {s.shadowed_paths.map((p) => (
                      <div key={p} className="mt-0.5 text-gray-500 flex items-center gap-1.5 pl-4">
                        <ArrowRight className="w-3 h-3" />
                        <span>[ALSO FOUND]</span> {p}
                      </div>
                    ))}
                  </div>
                ))}
              </div>
            </div>
          )}

          {/* Entries Table */}
          {pathReport && (
            <div className="overflow-x-auto max-h-[400px] border border-gray-800 rounded-xl bg-gray-900/60">
              <table className="w-full text-left text-xs text-gray-300">
                <thead className="bg-gray-950 text-gray-400 uppercase tracking-wider font-mono text-[10px] sticky top-0">
                  <tr>
                    <th className="py-2.5 px-3">#</th>
                    <th className="py-2.5 px-3">Saved path</th>
                    <th className="py-2.5 px-3">Full path</th>
                    <th className="py-2.5 px-3 text-center">Status</th>
                    <th className="py-2.5 px-3 text-center">Shortcut</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-gray-800 font-mono">
                  {pathReport.entries.map((entry, idx) => (
                    <tr key={`${entry.raw}-${idx}`} className="hover:bg-gray-850/50">
                      <td className="py-2 px-3 text-gray-500">{idx + 1}</td>
                      <td className="py-2 px-3 text-gray-200">{entry.raw}</td>
                      <td className="py-2 px-3 text-gray-400 truncate max-w-sm" title={entry.expanded}>
                        {entry.expanded}
                      </td>
                      <td className="py-2 px-3 text-center">
                        {!entry.exists ? (
                          <span className="px-1.5 py-0.5 rounded text-[10px] font-sans font-bold bg-red-500/10 text-red-400 border border-red-500/20">
                            Missing
                          </span>
                        ) : entry.is_duplicate ? (
                          <span className="px-1.5 py-0.5 rounded text-[10px] font-sans font-bold bg-amber-500/10 text-amber-400 border border-amber-500/20">
                            Repeated
                          </span>
                        ) : (
                          <span className="px-1.5 py-0.5 rounded text-[10px] font-sans font-bold bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
                            Found
                          </span>
                        )}
                      </td>
                      <td className="py-2 px-3 text-center">
                        {entry.contains_vars ? (
                          <span className="text-cyan-400 font-bold">Uses a shortcut</span>
                        ) : (
                          <span className="text-gray-600">—</span>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      )}

      {/* =================================================================== */}
      {/* 3. Hosts Switcher Sub-view                                           */}
      {/* =================================================================== */}
      {activeSubTab === "hosts" && (
        <div className="space-y-6">
          {/* Safety Guarantee Banner */}
          <div className="p-4 bg-gray-900/60 rounded-xl border border-gray-800 flex items-start justify-between gap-4">
            <div className="flex items-start gap-3">
              <Shield className="w-5 h-5 text-luminex-primary shrink-0 mt-0.5" />
              <div>
                <h4 className="text-sm font-bold text-gray-200">
                  Website address groups
                </h4>
                <p className="text-xs text-gray-400 mt-1">
                  Only the addresses in this group are changed. Your other website entries and VPN
                  settings stay as they are.
                </p>
              </div>
            </div>

            <div className="flex items-center gap-2">
              <input
                type="text"
                placeholder="New group name..."
                value={newProfileName}
                onChange={(e) => setNewProfileName(e.target.value)}
                className="px-3 py-1.5 bg-gray-800 border border-gray-700 rounded-lg text-xs text-gray-200 placeholder-gray-500 focus:ring-0"
              />
              <button
                onClick={() => {
                  if (newProfileName.trim()) {
                    void addNewProfile(newProfileName);
                    setNewProfileName("");
                  }
                }}
                disabled={!newProfileName.trim()}
                className="flex items-center gap-1 px-3 py-1.5 bg-luminex-primary text-black font-semibold text-xs rounded-lg transition disabled:opacity-50"
              >
                <Plus className="w-3.5 h-3.5" />
                Add group
              </button>
            </div>
          </div>

          {hostsError && (
            <div className="p-3 text-xs bg-red-950/30 border border-red-500/30 text-red-400 rounded-lg flex items-center gap-2">
              <AlertTriangle className="w-4 h-4 shrink-0" />
              {hostsError}
            </div>
          )}

          {/* Profiles Grid */}
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            {hostsProfiles.map((prof) => (
              <div
                key={prof.name}
                className="p-4 rounded-xl border border-gray-800 bg-gray-900/60 space-y-3 flex flex-col justify-between"
              >
                <div>
                  <div className="flex items-center justify-between pb-2 border-b border-gray-800">
                    <span className="text-sm font-bold text-gray-100 flex items-center gap-2">
                      <Globe className="w-4 h-4 text-luminex-primary" />
                      {prof.name}
                    </span>
                    <button
                      onClick={() => void toggleProfileActive(prof.name)}
                      className={`px-3 py-1 rounded text-xs font-semibold transition ${
                        prof.enabled
                          ? "bg-emerald-500/20 text-emerald-400 border border-emerald-500/30"
                          : "bg-gray-800 text-gray-400 border border-gray-700 hover:text-gray-200"
                      }`}
                    >
                      {prof.enabled ? "ON" : "OFF"}
                    </button>
                  </div>

                  {/* Rules list */}
                  <div className="space-y-1.5 pt-2 max-h-40 overflow-y-auto">
                    {prof.rules.length === 0 ? (
                      <div className="text-xs text-gray-500 py-4 text-center">
                        No website addresses in this group yet.
                      </div>
                    ) : (
                      prof.rules.map((rule) => (
                        <div
                          key={rule.hostname}
                          className="flex items-center justify-between p-2 rounded bg-gray-950 border border-gray-800 text-xs font-mono"
                        >
                          <div className="flex items-center gap-2">
                            <span className="text-luminex-primary">{rule.ip}</span>
                            <span className="text-gray-300">{rule.hostname}</span>
                          </div>
                          <button
                            onClick={() => void removeHostsRule(prof.name, rule.hostname)}
                            className="text-gray-500 hover:text-red-400 text-xs px-1"
                          >
                            ×
                          </button>
                        </div>
                      ))
                    )}
                  </div>
                </div>

                {/* Inline add rule form */}
                <div className="pt-2 border-t border-gray-800 flex items-center gap-2 text-xs">
                  <input
                    type="text"
                    placeholder="IP address"
                    value={selectedProfileForNewRule === prof.name ? newIp : "127.0.0.1"}
                    onChange={(e) => {
                      setSelectedProfileForNewRule(prof.name);
                      setNewIp(e.target.value);
                    }}
                    className="w-24 px-2 py-1 bg-gray-800 border border-gray-700 rounded text-gray-200 font-mono text-[11px]"
                  />
                  <input
                    type="text"
                    placeholder="Website name"
                    value={selectedProfileForNewRule === prof.name ? newHostname : ""}
                    onChange={(e) => {
                      setSelectedProfileForNewRule(prof.name);
                      setNewHostname(e.target.value);
                    }}
                    className="flex-1 px-2 py-1 bg-gray-800 border border-gray-700 rounded text-gray-200 font-mono text-[11px]"
                  />
                  <button
                    onClick={() => {
                      if (newHostname.trim()) {
                        void addHostsRule(prof.name, newIp.trim() || "127.0.0.1", newHostname.trim());
                        setNewHostname("");
                      }
                    }}
                    className="px-2.5 py-1 bg-gray-750 hover:bg-gray-700 text-gray-200 rounded font-semibold text-[11px]"
                  >
                    Add
                  </button>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* =================================================================== */}
      {/* 4. Build Throttle Guard Sub-view                                     */}
      {/* =================================================================== */}
      {activeSubTab === "throttle" && (
        <div className="space-y-6">
          <div className="p-6 bg-gray-900/60 rounded-xl border border-gray-800 space-y-6">
            <div className="flex items-center justify-between">
              <div>
                <h3 className="text-base font-bold text-gray-100 flex items-center gap-2">
                  <Zap className="w-5 h-5 text-luminex-primary" />
                  Build speed
                </h3>
                <p className="text-xs text-gray-400 mt-1">
                  Checks which project is being built and whether your PC has slowed down to stay cool.
                </p>
              </div>
              <button
                onClick={() => void fetchThrottleStatus()}
                disabled={loadingThrottle}
                className="flex items-center gap-1.5 px-3 py-1.5 bg-gray-800 hover:bg-gray-700 text-gray-200 text-xs rounded-lg border border-gray-700 transition"
              >
                <RotateCcw className={`w-3.5 h-3.5 ${loadingThrottle ? "animate-spin" : ""}`} />
                Check Now
              </button>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
              <div className="p-4 rounded-xl bg-gray-950 border border-gray-800">
                <span className="text-[10px] text-gray-500 uppercase font-mono">Project being built</span>
                <p className="text-base font-bold text-luminex-primary mt-1 font-mono">
                  {throttleStatus?.active_build_tool ?? "Nothing is being built"}
                </p>
              </div>

              <div className="p-4 rounded-xl bg-gray-950 border border-gray-800">
                <span className="text-[10px] text-gray-500 uppercase font-mono">Processor speed</span>
                <p className="text-base font-bold text-gray-200 mt-1 font-mono">
                  {throttleStatus?.cpu_frequency_percent != null
                    ? `${throttleStatus.cpu_frequency_percent.toFixed(1)}% of Max`
                    : "Unavailable"}
                </p>
              </div>

              <div className="p-4 rounded-xl bg-gray-950 border border-gray-800">
                <span className="text-[10px] text-gray-500 uppercase font-mono">PC speed</span>
                <p
                  className={`text-base font-bold mt-1 ${
                    throttleStatus?.is_throttled ? "text-amber-400" : "text-emerald-400"
                  }`}
                >
                  {throttleStatus?.is_throttled ? "Slowed to stay cool" : "Normal"}
                </p>
              </div>
            </div>

            {throttleStatus?.throttle_reason && (
              <div className="p-3 text-xs bg-amber-950/20 border border-amber-500/30 text-amber-300 rounded-lg flex items-center gap-2">
                <AlertTriangle className="w-4 h-4 shrink-0" />
                {throttleStatus.throttle_reason}
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
};
