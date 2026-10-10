import React, { useEffect, useState, useMemo } from "react";
import { usePortsStore, DEV_PORTS } from "../../store/portsStore";
import { useSettingsStore } from "../../store/settingsStore";
import {
  Radio,
  Search,
  RefreshCw,
  Skull,
  AlertTriangle,
  ShieldAlert,
  Server,
  Zap,
  CheckCircle2,
  XCircle,
  HelpCircle,
} from "lucide-react";

export const PortsView: React.FC = () => {
  const {
    sockets,
    loading,
    error,
    filter,
    searchQuery,
    killPreview,
    killLoading,
    killError,
    killSuccessMessage,
    setFilter,
    setSearchQuery,
    fetchSockets,
    previewKill,
    closeKillModal,
    executeKill,
  } = usePortsStore();

  const { settings, updateSetting } = useSettingsStore();
  const isEnabled = settings.enable_port_hunter;

  const [forceKill, setForceKill] = useState(false);
  const [treeKill, setTreeKill] = useState(false);

  useEffect(() => {
    if (isEnabled) {
      void fetchSockets();
      const interval = setInterval(() => {
        void fetchSockets();
      }, 3000);
      return () => clearInterval(interval);
    }
  }, [isEnabled, fetchSockets]);

  const filteredSockets = useMemo(() => {
    return sockets.filter((s) => {
      // Filter tab
      if (filter === "listening" && s.state !== "LISTEN") return false;
      if (filter === "established" && s.state !== "ESTABLISHED") return false;
      if (filter === "dev" && !DEV_PORTS.has(s.local_port)) return false;

      // Search query
      if (searchQuery.trim()) {
        const q = searchQuery.toLowerCase().trim();
        const portStr = s.local_port.toString();
        const pidStr = s.pid.toString();
        const name = s.process_name.toLowerCase();
        const state = s.state.toLowerCase();
        const addr = s.local_addr.toLowerCase();

        return (
          portStr.includes(q) ||
          pidStr.includes(q) ||
          name.includes(q) ||
          state.includes(q) ||
          addr.includes(q)
        );
      }
      return true;
    });
  }, [sockets, filter, searchQuery]);

  const stats = useMemo(() => {
    const total = sockets.length;
    const listening = sockets.filter((s) => s.state === "LISTEN").length;
    const dev = sockets.filter((s) => DEV_PORTS.has(s.local_port)).length;
    const zombies = sockets.filter((s) => DEV_PORTS.has(s.local_port) && s.pid !== 4).length;
    return { total, listening, dev, zombies };
  }, [sockets]);

  const handleConfirmKill = async () => {
    if (!killPreview) return;
    await executeKill(killPreview.plan_id, forceKill, treeKill);
  };

  if (!isEnabled) {
    return (
      <div className="flex flex-col items-center justify-center p-12 text-center max-w-lg mx-auto">
        <div className="w-14 h-14 rounded-full border border-luminex-border bg-luminex-surface flex items-center justify-center mb-4 text-luminex-textMuted">
          <Radio className="w-7 h-7" />
        </div>
        <h2 className="text-lg font-bold font-mono tracking-wider text-luminex-text mb-2">
          PORT HUNTER DISABLED
        </h2>
        <p className="text-xs text-luminex-textMuted mb-6 leading-relaxed">
          The Zombie Port &amp; Process Hunter module is currently stopped. Enable it to inspect
          active sockets, view memory usage, and terminate hanging developer processes.
        </p>
        <button
          onClick={() => void updateSetting("enable_port_hunter", "true")}
          className="px-5 py-2.5 rounded bg-luminex-accent text-black text-xs font-mono font-bold tracking-wider hover:opacity-90 transition-all shadow-[0_0_15px_var(--color-luminex-accentDim)]"
        >
          ENABLE PORT HUNTER
        </button>
      </div>
    );
  }

  return (
    <div className="p-6 space-y-6 max-w-7xl mx-auto">
      {/* Header and Controls */}
      <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
        <div>
          <div className="flex items-center space-x-2">
            <Radio className="w-5 h-5 text-luminex-accent animate-pulse" />
            <h2 className="text-base font-bold font-mono tracking-wider text-luminex-text">
              ZOMBIE PORT &amp; PROCESS HUNTER
            </h2>
          </div>
          <p className="text-xs text-luminex-textMuted mt-1">
            Real-time TCP/UDP socket audit • Enterprise process kill ladder with PID-reuse protection
          </p>
        </div>

        <div className="flex items-center space-x-3">
          <button
            onClick={() => void fetchSockets()}
            disabled={loading}
            className="flex items-center space-x-2 px-3 py-1.5 rounded border border-luminex-border bg-luminex-surface hover:border-luminex-accent text-xs font-mono transition-all text-luminex-text disabled:opacity-50"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            <span>REFRESH</span>
          </button>
        </div>
      </div>

      {/* KPI Cards */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
        <div className="p-4 rounded border border-luminex-border bg-luminex-surface">
          <div className="flex items-center justify-between text-xs text-luminex-textMuted font-mono mb-2">
            <span>TOTAL SOCKETS</span>
            <Server className="w-4 h-4 text-luminex-accent" />
          </div>
          <div className="text-2xl font-mono font-bold text-luminex-text">{stats.total}</div>
          <div className="text-[10px] text-luminex-textMuted mt-1">IPv4 &amp; IPv6 endpoints</div>
        </div>

        <div className="p-4 rounded border border-luminex-border bg-luminex-surface">
          <div className="flex items-center justify-between text-xs text-luminex-textMuted font-mono mb-2">
            <span>LISTENING PORTS</span>
            <Radio className="w-4 h-4 text-luminex-accent" />
          </div>
          <div className="text-2xl font-mono font-bold text-luminex-accent">{stats.listening}</div>
          <div className="text-[10px] text-luminex-textMuted mt-1">Accepting connections</div>
        </div>

        <div className="p-4 rounded border border-luminex-border bg-luminex-surface">
          <div className="flex items-center justify-between text-xs text-luminex-textMuted font-mono mb-2">
            <span>DEV SERVERS</span>
            <Zap className="w-4 h-4 text-luminex-accent" />
          </div>
          <div className="text-2xl font-mono font-bold text-luminex-text">{stats.dev}</div>
          <div className="text-[10px] text-luminex-textMuted mt-1">3000, 5173, 8080, etc.</div>
        </div>

        <div className="p-4 rounded border border-luminex-border bg-luminex-surface">
          <div className="flex items-center justify-between text-xs text-luminex-textMuted font-mono mb-2">
            <span>ZOMBIE CANDIDATES</span>
            <Skull className="w-4 h-4 text-orange-400" />
          </div>
          <div className="text-2xl font-mono font-bold text-orange-400">{stats.zombies}</div>
          <div className="text-[10px] text-luminex-textMuted mt-1">Killable dev processes</div>
        </div>
      </div>

      {/* Search and Filters Bar */}
      <div className="flex flex-col sm:flex-row items-center justify-between gap-4 p-3 rounded border border-luminex-border bg-luminex-surface">
        <div className="flex items-center space-x-1.5 w-full sm:w-auto">
          {(
            [
              { id: "all", label: "ALL PORTS" },
              { id: "listening", label: "LISTENING" },
              { id: "established", label: "ESTABLISHED" },
              { id: "dev", label: "DEV SERVERS" },
            ] as const
          ).map((tab) => (
            <button
              key={tab.id}
              onClick={() => setFilter(tab.id)}
              className={`px-3 py-1.5 rounded text-xs font-mono font-bold transition-all ${
                filter === tab.id
                  ? "bg-luminex-accent text-black shadow-[0_0_10px_var(--color-luminex-accentDim)]"
                  : "text-luminex-textMuted hover:text-luminex-text hover:bg-luminex-surface/60"
              }`}
            >
              {tab.label}
            </button>
          ))}
        </div>

        <div className="relative w-full sm:w-72">
          <Search className="w-3.5 h-3.5 absolute left-3 top-1/2 -translate-y-1/2 text-luminex-textMuted" />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Search port, PID, process name..."
            className="w-full pl-9 pr-3 py-1.5 rounded text-xs font-mono bg-luminex-bg border border-luminex-border text-luminex-text placeholder-luminex-textMuted/60 focus:border-luminex-accent outline-none transition-all"
          />
        </div>
      </div>

      {/* Sockets Table */}
      <div className="rounded border border-luminex-border bg-luminex-surface overflow-hidden">
        {error && (
          <div className="p-4 bg-red-950/40 border-b border-red-800 text-xs text-red-200 flex items-center space-x-2">
            <AlertTriangle className="w-4 h-4 text-red-400 shrink-0" />
            <span>Error loading socket table: {error}</span>
          </div>
        )}

        {loading && sockets.length === 0 ? (
          <div className="p-12 text-center text-luminex-textMuted font-mono text-xs animate-pulse">
            SCANNING SYSTEM SOCKET TABLE...
          </div>
        ) : filteredSockets.length === 0 ? (
          <div className="p-12 text-center text-luminex-textMuted font-mono text-xs">
            NO PORTS FOUND MATCHING CRITERIA
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-xs font-mono border-collapse">
              <thead>
                <tr className="border-b border-luminex-border bg-luminex-surface/60 text-luminex-textMuted">
                  <th className="py-2.5 px-4 font-normal">PORT</th>
                  <th className="py-2.5 px-4 font-normal">PROTOCOL</th>
                  <th className="py-2.5 px-4 font-normal">STATE</th>
                  <th className="py-2.5 px-4 font-normal">PROCESS</th>
                  <th className="py-2.5 px-4 font-normal">PID</th>
                  <th className="py-2.5 px-4 font-normal">MEMORY</th>
                  <th className="py-2.5 px-4 font-normal text-right">ACTION</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-luminex-border/40">
                {filteredSockets.map((s, idx) => {
                  const isDev = DEV_PORTS.has(s.local_port);
                  const isProtected = s.pid === 0 || s.pid === 4;

                  return (
                    <tr
                      key={`${s.protocol}-${s.local_port}-${s.pid}-${idx}`}
                      className="hover:bg-luminex-surface/80 transition-colors"
                    >
                      <td className="py-3 px-4 font-bold">
                        <span
                          className={
                            isDev
                              ? "text-luminex-accent text-sm"
                              : "text-luminex-text"
                          }
                        >
                          :{s.local_port}
                        </span>
                        <div className="text-[10px] text-luminex-textMuted font-normal">
                          {s.local_addr}
                        </div>
                      </td>

                      <td className="py-3 px-4">
                        <span className="px-2 py-0.5 rounded text-[10px] border border-luminex-border bg-luminex-bg text-luminex-textMuted">
                          {s.protocol.toUpperCase()}
                        </span>
                      </td>

                      <td className="py-3 px-4">
                        <span
                          className={`px-2 py-0.5 rounded text-[10px] font-bold ${
                            s.state === "LISTEN"
                              ? "bg-luminex-accentDim text-luminex-accent border border-luminex-accent/30"
                              : s.state === "ESTABLISHED"
                              ? "bg-blue-950/60 text-blue-400 border border-blue-800"
                              : "bg-luminex-surface text-luminex-textMuted border border-luminex-border"
                          }`}
                        >
                          {s.state}
                        </span>
                      </td>

                      <td className="py-3 px-4">
                        <div className="font-bold text-luminex-text">{s.process_name}</div>
                        {isProtected && (
                          <span className="text-[10px] text-amber-400">System Protected</span>
                        )}
                      </td>

                      <td className="py-3 px-4 text-luminex-textMuted">{s.pid}</td>

                      <td className="py-3 px-4 text-luminex-textMuted">
                        {s.memory_bytes > 0
                          ? `${(s.memory_bytes / 1024 / 1024).toFixed(1)} MB`
                          : "—"}
                      </td>

                      <td className="py-3 px-4 text-right">
                        {isProtected ? (
                          <span className="text-[10px] text-luminex-textMuted flex items-center justify-end space-x-1">
                            <ShieldAlert className="w-3.5 h-3.5 text-luminex-textMuted" />
                            <span>LOCKED</span>
                          </span>
                        ) : (
                          <button
                            onClick={() => void previewKill(s.pid)}
                            className="px-2.5 py-1 rounded border border-red-900 bg-red-950/40 hover:bg-red-900 text-red-200 text-xs font-mono transition-all flex items-center space-x-1.5 ml-auto"
                          >
                            <Skull className="w-3 h-3 text-red-400" />
                            <span>KILL</span>
                          </button>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {/* Kill Confirmation Modal */}
      {killPreview && (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200">
          <div className="max-w-lg w-full rounded border border-luminex-border bg-luminex-surface p-6 space-y-5 shadow-2xl">
            {/* Modal Header */}
            <div className="flex items-center justify-between border-b border-luminex-border pb-3">
              <div className="flex items-center space-x-2 text-red-400">
                <Skull className="w-5 h-5" />
                <h3 className="font-mono font-bold text-sm tracking-wider text-luminex-text">
                  PROCESS TERMINATION LADDER
                </h3>
              </div>
              <button
                onClick={closeKillModal}
                disabled={killLoading}
                className="text-luminex-textMuted hover:text-luminex-text text-sm font-mono"
              >
                ✕
              </button>
            </div>

            {/* Target Process Details */}
            <div className="p-3 rounded border border-luminex-border/80 bg-luminex-bg space-y-2 text-xs font-mono">
              <div className="flex justify-between">
                <span className="text-luminex-textMuted">TARGET PROCESS:</span>
                <span className="font-bold text-luminex-text">{killPreview.name}</span>
              </div>
              <div className="flex justify-between">
                <span className="text-luminex-textMuted">PROCESS ID (PID):</span>
                <span className="text-luminex-accent font-bold">{killPreview.pid}</span>
              </div>
              <div className="flex justify-between">
                <span className="text-luminex-textMuted">MEMORY WORKING SET:</span>
                <span>{(killPreview.memory_bytes / 1024 / 1024).toFixed(1)} MB</span>
              </div>
              <div className="flex justify-between">
                <span className="text-luminex-textMuted">PORTS OWNED:</span>
                <span className="text-luminex-accent">
                  {killPreview.ports.map((p) => `:${p}`).join(", ") || "None"}
                </span>
              </div>
              {killPreview.path && (
                <div className="text-[10px] text-luminex-textMuted truncate pt-1 border-t border-luminex-border/40">
                  {killPreview.path}
                </div>
              )}
            </div>

            {/* Redacted Command Line */}
            {killPreview.command_line && (
              <div className="space-y-1">
                <div className="text-[10px] font-mono text-luminex-textMuted flex items-center space-x-1">
                  <HelpCircle className="w-3 h-3" />
                  <span>COMMAND LINE (SECRETS REDACTED):</span>
                </div>
                <div className="p-2 rounded bg-black/60 border border-luminex-border text-[11px] font-mono text-luminex-textMuted break-all max-h-20 overflow-y-auto">
                  {killPreview.command_line}
                </div>
              </div>
            )}

            {/* Warning Alert if system service */}
            {killPreview.warning && (
              <div className="p-3 rounded bg-amber-950/40 border border-amber-800 text-xs text-amber-200 flex items-start space-x-2 font-mono">
                <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
                <span>{killPreview.warning}</span>
              </div>
            )}

            {/* Execution Options */}
            <div className="space-y-2 pt-2 border-t border-luminex-border/40 text-xs font-mono">
              <label className="flex items-center space-x-2 text-luminex-text cursor-pointer">
                <input
                  type="checkbox"
                  checked={treeKill}
                  onChange={(e) => setTreeKill(e.target.checked)}
                  className="rounded border-luminex-border bg-luminex-bg text-luminex-accent focus:ring-0"
                />
                <span>Terminate child processes (process tree)</span>
              </label>

              <label className="flex items-center space-x-2 text-luminex-text cursor-pointer">
                <input
                  type="checkbox"
                  checked={forceKill}
                  onChange={(e) => setForceKill(e.target.checked)}
                  className="rounded border-luminex-border bg-luminex-bg text-red-500 focus:ring-0"
                />
                <span>Force immediate termination (skip graceful WM_CLOSE)</span>
              </label>
            </div>

            {/* Status Messages */}
            {killError && (
              <div className="p-3 rounded bg-red-950/60 border border-red-800 text-xs text-red-300 flex items-center space-x-2 font-mono">
                <XCircle className="w-4 h-4 text-red-400 shrink-0" />
                <span>{killError}</span>
              </div>
            )}

            {killSuccessMessage && (
              <div className="p-3 rounded bg-emerald-950/60 border border-emerald-800 text-xs text-emerald-300 flex items-center space-x-2 font-mono">
                <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
                <span>{killSuccessMessage}</span>
              </div>
            )}

            {/* Action Buttons */}
            <div className="flex items-center justify-end space-x-3 pt-3 border-t border-luminex-border">
              <button
                onClick={closeKillModal}
                disabled={killLoading}
                className="px-4 py-2 rounded border border-luminex-border text-xs font-mono text-luminex-textMuted hover:text-luminex-text transition-all"
              >
                {killSuccessMessage ? "CLOSE" : "CANCEL"}
              </button>

              {!killSuccessMessage && (
                <button
                  onClick={() => void handleConfirmKill()}
                  disabled={killLoading}
                  className="px-4 py-2 rounded bg-red-600 hover:bg-red-500 text-white text-xs font-mono font-bold tracking-wider transition-all flex items-center space-x-2 disabled:opacity-50"
                >
                  {killLoading ? (
                    <>
                      <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                      <span>TERMINATING...</span>
                    </>
                  ) : (
                    <>
                      <Skull className="w-3.5 h-3.5" />
                      <span>CONFIRM TERMINATION</span>
                    </>
                  )}
                </button>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
