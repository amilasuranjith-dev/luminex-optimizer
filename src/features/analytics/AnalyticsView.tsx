import { useShallow } from "zustand/react/shallow";
import React, { useEffect, useState } from "react";
import {
  BarChart3,
  Calendar,
  Download,
  Trash2,
  HardDrive,
  Cpu,
  Layers,
  ArrowUpRight,
  ShieldAlert,
  CheckCircle2,
  Copy,
  AlertTriangle,
  RefreshCw,
  Clock,
  Sparkles,
} from "lucide-react";
import { useAnalyticsStore } from "../../store/analyticsStore";
import { useSettingsStore } from "../../store/settingsStore";

function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const k = 1024;
  const sizes = ["B", "KB", "MB", "GB", "TB"];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  const val = bytes / Math.pow(k, i);
  return `${val.toFixed(i > 1 ? 2 : 0)} ${sizes[i] ?? "B"}`;
}

export const AnalyticsView: React.FC = () => {
  const {
    summary,
    networkTrends,
    cleanerTrends,
    systemTrends,
    timeRangeDays,
    isLoading,
    error,
    isPruning,
    pruneSuccessMessage,
    exporting,
    exportedContent,
    exportFormat,
    fetchAnalytics,
    setTimeRange,
    pruneRetention,
    exportData,
    clearPruneResult,
    clearExportedContent,
  } = useAnalyticsStore(useShallow((s) => ({ summary: s.summary, networkTrends: s.networkTrends, cleanerTrends: s.cleanerTrends, systemTrends: s.systemTrends, timeRangeDays: s.timeRangeDays, isLoading: s.isLoading, error: s.error, isPruning: s.isPruning, pruneSuccessMessage: s.pruneSuccessMessage, exporting: s.exporting, exportedContent: s.exportedContent, exportFormat: s.exportFormat, fetchAnalytics: s.fetchAnalytics, setTimeRange: s.setTimeRange, pruneRetention: s.pruneRetention, exportData: s.exportData, clearPruneResult: s.clearPruneResult, clearExportedContent: s.clearExportedContent })));

  const { settings, updateSetting } = useSettingsStore(useShallow((s) => ({ settings: s.settings, updateSetting: s.updateSetting })));
  const [showPruneModal, setShowPruneModal] = useState(false);
  const [showExportModal, setShowExportModal] = useState(false);
  const [copySuccess, setCopySuccess] = useState(false);

  // Prune parameters
  const [pruneNetDays, setPruneNetDays] = useState(90);
  const [pruneCleanDays, setPruneCleanDays] = useState(180);
  const [pruneTelemDays, setPruneTelemDays] = useState(30);

  useEffect(() => {
    void fetchAnalytics();
  }, [fetchAnalytics]);

  const isModuleDisabled = settings && !settings.enable_analytics;

  const handlePruneConfirm = async () => {
    const ok = await pruneRetention(pruneNetDays, pruneCleanDays, pruneTelemDays);
    if (ok) {
      setShowPruneModal(false);
    }
  };

  const handleExport = async (format: "json" | "csv") => {
    await exportData(format);
    setShowExportModal(true);
  };

  const copyToClipboard = async () => {
    if (exportedContent) {
      try {
        await navigator.clipboard.writeText(exportedContent);
        setCopySuccess(true);
        setTimeout(() => setCopySuccess(false), 2000);
      } catch {
        // Fallback
      }
    }
  };

  const downloadExportFile = () => {
    if (!exportedContent) return;
    const blob = new Blob([exportedContent], {
      type: exportFormat === "csv" ? "text/csv;charset=utf-8;" : "application/json;charset=utf-8;",
    });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.setAttribute("download", `luminex_analytics_${Date.now()}.${exportFormat}`);
    document.body.appendChild(link);
    link.click();
    document.body.removeChild(link);
  };

  if (isModuleDisabled) {
    return (
      <div className="p-8 max-w-4xl mx-auto">
        <div className="p-8 border border-luminex-border/60 bg-luminex-surface/40 rounded-xl flex flex-col items-center text-center space-y-4">
          <div className="p-4 rounded-full bg-luminex-border/30 text-luminex-textMuted">
            <BarChart3 className="w-10 h-10" />
          </div>
          <h2 className="text-xl font-mono font-bold text-luminex-text">
            Analytics Module Disabled
          </h2>
          <p className="text-sm text-luminex-textMuted max-w-md">
            Historical rollup logging and database telemetry aggregation are currently disabled in settings to preserve CPU cycles and disk writes.
          </p>
          <button
            onClick={() => void updateSetting("enable_analytics", "true")}
            className="px-5 py-2.5 bg-luminex-accent text-black font-mono font-semibold rounded-lg hover:bg-luminex-accent/90 transition-all text-sm"
          >
            Enable Analytics Engine
          </button>
        </div>
      </div>
    );
  }

  // Calculate SVG scales for network trends
  const maxNetBytes = Math.max(
    ...networkTrends.map((t) => Math.max(t.physical_rx + t.physical_tx, t.tunnel_rx + t.tunnel_tx)),
    1024 * 1024
  );

  const netWidth = 720;
  const netHeight = 200;
  const padBottom = 25;
  const padTop = 15;
  const usableHeight = netHeight - padBottom - padTop;

  const pointsPhysical = networkTrends.map((t, idx) => {
    const total = t.physical_rx + t.physical_tx;
    const x = networkTrends.length > 1 ? (idx / (networkTrends.length - 1)) * (netWidth - 40) + 20 : 20;
    const y = netHeight - padBottom - (total / maxNetBytes) * usableHeight;
    return { x, y, date: t.date, total };
  });

  const pointsTunnel = networkTrends.map((t, idx) => {
    const total = t.tunnel_rx + t.tunnel_tx;
    const x = networkTrends.length > 1 ? (idx / (networkTrends.length - 1)) * (netWidth - 40) + 20 : 20;
    const y = netHeight - padBottom - (total / maxNetBytes) * usableHeight;
    return { x, y, date: t.date, total };
  });

  const physicalPath = pointsPhysical.length > 0
    ? `M ${pointsPhysical.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(" L ")}`
    : "";

  const tunnelPath = pointsTunnel.length > 0
    ? `M ${pointsTunnel.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(" L ")}`
    : "";

  // Cleaner max bytes for bars
  const maxCleanerBytes = Math.max(...cleanerTrends.map((c) => c.bytes_freed), 1024 * 1024);

  return (
    <div className="space-y-6 max-w-7xl mx-auto pb-12">
      {/* Header Bar */}
      <div className="flex flex-col md:flex-row md:items-center justify-between gap-4 pb-4 border-b border-luminex-border/40">
        <div>
          <div className="flex items-center space-x-3">
            <h1 className="text-xl font-mono font-bold text-luminex-text tracking-wide flex items-center space-x-2">
              <BarChart3 className="w-5 h-5 text-luminex-accent" />
              <span>Analytics & Intelligence Studio</span>
            </h1>
            <span className="px-2 py-0.5 rounded text-[10px] font-mono bg-luminex-accentDim border border-luminex-accent/30 text-luminex-accent">
              SQLITE RETENTION SAFE
            </span>
          </div>
          <p className="text-xs text-luminex-textMuted mt-1">
            Historical bandwidth telemetry, VPN tunnel overhead ratios, and disk reclamation lifetime metrics.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {/* Time range buttons */}
          <div className="flex bg-luminex-surface border border-luminex-border rounded-lg p-0.5 text-xs font-mono">
            {[7, 14, 30, 90].map((days) => (
              <button
                key={days}
                onClick={() => setTimeRange(days)}
                className={`px-3 py-1.5 rounded transition-all ${
                  timeRangeDays === days
                    ? "bg-luminex-accent text-black font-semibold shadow-sm"
                    : "text-luminex-textMuted hover:text-luminex-text"
                }`}
              >
                {days}D
              </button>
            ))}
          </div>

          {/* Prune button */}
          <button
            onClick={() => setShowPruneModal(true)}
            className="flex items-center space-x-1.5 px-3 py-1.5 bg-luminex-surface hover:bg-luminex-border/40 border border-luminex-border text-luminex-text rounded-lg text-xs font-mono transition-all"
            title="Prune aged records to limit database size"
          >
            <Trash2 className="w-3.5 h-3.5 text-luminex-accent" />
            <span>Prune DB</span>
          </button>

          {/* Export buttons */}
          <button
            onClick={() => void handleExport("csv")}
            disabled={exporting}
            className="flex items-center space-x-1.5 px-3 py-1.5 bg-luminex-surface hover:bg-luminex-border/40 border border-luminex-border text-luminex-text rounded-lg text-xs font-mono transition-all"
          >
            <Download className="w-3.5 h-3.5 text-luminex-accent" />
            <span>CSV</span>
          </button>
          <button
            onClick={() => void handleExport("json")}
            disabled={exporting}
            className="flex items-center space-x-1.5 px-3 py-1.5 bg-luminex-surface hover:bg-luminex-border/40 border border-luminex-border text-luminex-text rounded-lg text-xs font-mono transition-all"
          >
            <Download className="w-3.5 h-3.5 text-luminex-accent" />
            <span>JSON</span>
          </button>

          {/* Refresh button */}
          <button
            onClick={() => void fetchAnalytics()}
            disabled={isLoading}
            className="p-1.5 bg-luminex-surface hover:bg-luminex-border/40 border border-luminex-border text-luminex-text rounded-lg text-xs transition-all"
            title="Refresh analytics data"
          >
            <RefreshCw className={`w-4 h-4 ${isLoading ? "animate-spin text-luminex-accent" : ""}`} />
          </button>
        </div>
      </div>

      {/* Error or Success notification */}
      {error && (
        <div className="p-3 bg-red-950/40 border border-red-500/40 rounded-lg flex items-center space-x-3 text-xs text-red-200">
          <AlertTriangle className="w-4 h-4 text-red-400 shrink-0" />
          <span>{error}</span>
        </div>
      )}

      {pruneSuccessMessage && (
        <div className="p-3 bg-emerald-950/40 border border-emerald-500/40 rounded-lg flex items-center justify-between text-xs text-emerald-200">
          <div className="flex items-center space-x-2">
            <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
            <span>{pruneSuccessMessage}</span>
          </div>
          <button
            onClick={clearPruneResult}
            className="text-emerald-400 hover:text-white underline text-[11px]"
          >
            Dismiss
          </button>
        </div>
      )}

      {/* KPI Cards */}
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-5 gap-4 font-mono">
        {/* Card 1: Reclaimed Storage */}
        <div className="p-4 bg-luminex-surface/60 border border-luminex-border/50 rounded-xl relative overflow-hidden group hover:border-luminex-accent/50 transition-all">
          <div className="flex items-center justify-between text-xs text-luminex-textMuted mb-2">
            <span>Storage Reclaimed</span>
            <HardDrive className="w-4 h-4 text-luminex-accent" />
          </div>
          <div className="text-xl font-bold text-luminex-text">
            {formatBytes(summary?.total_cleaned_bytes ?? 0)}
          </div>
          <div className="text-[11px] text-luminex-textMuted mt-1 flex items-center space-x-1">
            <span className="text-luminex-accent font-semibold">{summary?.total_clean_runs ?? 0}</span>
            <span>lifetime sweeps</span>
          </div>
        </div>

        {/* Card 2: True Physical Traffic */}
        <div className="p-4 bg-luminex-surface/60 border border-luminex-border/50 rounded-xl relative overflow-hidden group hover:border-luminex-accent/50 transition-all">
          <div className="flex items-center justify-between text-xs text-luminex-textMuted mb-2">
            <span>Physical Wire Traffic</span>
            <ArrowUpRight className="w-4 h-4 text-luminex-accent" />
          </div>
          <div className="text-xl font-bold text-luminex-text">
            {formatBytes(summary?.total_physical_bytes ?? 0)}
          </div>
          <div className="text-[11px] text-luminex-textMuted mt-1">
            Real ISP wire bytes
          </div>
        </div>

        {/* Card 3: Tunnel Overhead */}
        <div className="p-4 bg-luminex-surface/60 border border-luminex-border/50 rounded-xl relative overflow-hidden group hover:border-luminex-accent/50 transition-all">
          <div className="flex items-center justify-between text-xs text-luminex-textMuted mb-2">
            <span>Tunnel Overhead</span>
            <Layers className="w-4 h-4 text-luminex-accent" />
          </div>
          <div className="text-xl font-bold text-luminex-text flex items-baseline space-x-1">
            <span>{(summary?.tunnel_overhead_ratio ?? 0).toFixed(2)}x</span>
          </div>
          <div className="text-[11px] text-luminex-textMuted mt-1">
            {formatBytes(summary?.total_tunnel_bytes ?? 0)} VPN data
          </div>
        </div>

        {/* Card 4: System Average Load */}
        <div className="p-4 bg-luminex-surface/60 border border-luminex-border/50 rounded-xl relative overflow-hidden group hover:border-luminex-accent/50 transition-all">
          <div className="flex items-center justify-between text-xs text-luminex-textMuted mb-2">
            <span>Average Pressure</span>
            <Cpu className="w-4 h-4 text-luminex-accent" />
          </div>
          <div className="text-xl font-bold text-luminex-text">
            {(summary?.avg_cpu_percent ?? 0).toFixed(1)}% / {(summary?.avg_ram_percent ?? 0).toFixed(1)}%
          </div>
          <div className="text-[11px] text-luminex-textMuted mt-1">
            CPU / RAM historical load
          </div>
        </div>

        {/* Card 5: Database Footprint */}
        <div className="p-4 bg-luminex-surface/60 border border-luminex-border/50 rounded-xl relative overflow-hidden group hover:border-luminex-accent/50 transition-all">
          <div className="flex items-center justify-between text-xs text-luminex-textMuted mb-2">
            <span>SQLite Footprint</span>
            <Sparkles className="w-4 h-4 text-luminex-accent" />
          </div>
          <div className="text-xl font-bold text-luminex-text">
            {formatBytes(summary?.db_size_bytes ?? 0)}
          </div>
          <div className="text-[11px] text-luminex-textMuted mt-1 flex items-center space-x-1">
            <span>{summary?.total_network_days ?? 0} tracked days</span>
          </div>
        </div>
      </div>

      {/* Main Historical Chart: Network Bandwidth Trend */}
      <div className="p-5 bg-luminex-surface/50 border border-luminex-border/60 rounded-xl space-y-4">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-mono font-bold text-luminex-text flex items-center space-x-2">
              <Calendar className="w-4 h-4 text-luminex-accent" />
              <span>Bandwidth Historical Trajectory ({timeRangeDays} Days Window)</span>
            </h3>
            <p className="text-[11px] text-luminex-textMuted mt-0.5">
              Strict isolation of Physical Adapter Data vs Encapsulated VPN/Tunnel Data. Eliminates NetMod & WireGuard double-counting.
            </p>
          </div>

          <div className="flex items-center space-x-4 text-xs font-mono">
            <div className="flex items-center space-x-1.5">
              <span className="w-3 h-3 rounded-full bg-luminex-accent shadow-[0_0_8px_rgba(0,255,102,0.4)]" />
              <span className="text-luminex-text font-medium">Physical Wire</span>
            </div>
            <div className="flex items-center space-x-1.5">
              <span className="w-3 h-3 rounded-full bg-cyan-400 shadow-[0_0_8px_rgba(34,211,238,0.4)]" />
              <span className="text-luminex-text font-medium">Tunnel Encapsulated</span>
            </div>
          </div>
        </div>

        {/* SVG Chart */}
        <div className="w-full overflow-x-auto">
          {networkTrends.length === 0 ? (
            <div className="h-44 flex flex-col items-center justify-center text-luminex-textMuted text-xs font-mono space-y-2">
              <Clock className="w-8 h-8 opacity-40" />
              <span>No network samples recorded yet for this window. Data records daily at midnight or upon sampler ticks.</span>
            </div>
          ) : (
            <div className="min-w-[680px]">
              <svg viewBox={`0 0 ${netWidth} ${netHeight}`} className="w-full h-52">
                {/* Background grid lines */}
                {[0.25, 0.5, 0.75, 1.0].map((ratio) => {
                  const y = netHeight - padBottom - ratio * usableHeight;
                  const labelVal = maxNetBytes * ratio;
                  return (
                    <g key={ratio}>
                      <line
                        x1="20"
                        y1={y}
                        x2={netWidth - 20}
                        y2={y}
                        stroke="rgba(255,255,255,0.06)"
                        strokeDasharray="4 4"
                      />
                      <text
                        x="22"
                        y={y - 4}
                        fill="rgba(255,255,255,0.3)"
                        fontSize="9"
                        fontFamily="monospace"
                      >
                        {formatBytes(labelVal)}
                      </text>
                    </g>
                  );
                })}

                {/* Tunnel line */}
                {tunnelPath && (
                  <path
                    d={tunnelPath}
                    fill="none"
                    stroke="#22d3ee"
                    strokeWidth="2.5"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                  />
                )}

                {/* Physical line */}
                {physicalPath && (
                  <path
                    d={physicalPath}
                    fill="none"
                    stroke="var(--color-glow, #00FF66)"
                    strokeWidth="2.5"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                  />
                )}

                {/* Data points */}
                {pointsPhysical.map((pt, i) => (
                  <circle
                    key={`p-${i}`}
                    cx={pt.x}
                    cy={pt.y}
                    r="4"
                    fill="#070A08"
                    stroke="var(--color-glow, #00FF66)"
                    strokeWidth="2"
                  />
                ))}

                {pointsTunnel.map((pt, i) => (
                  <circle
                    key={`t-${i}`}
                    cx={pt.x}
                    cy={pt.y}
                    r="3.5"
                    fill="#070A08"
                    stroke="#22d3ee"
                    strokeWidth="2"
                  />
                ))}

                {/* Date axis labels */}
                {pointsPhysical.map((pt, i) => (
                  <text
                    key={`d-${i}`}
                    x={pt.x}
                    y={netHeight - 6}
                    textAnchor="middle"
                    fill="rgba(255,255,255,0.4)"
                    fontSize="9"
                    fontFamily="monospace"
                  >
                    {pt.date.slice(5)}
                  </text>
                ))}
              </svg>
            </div>
          )}
        </div>
      </div>

      {/* Two Column Grid: Cleaner Reclamation + System Utilization */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        {/* Cleaner Reclamation Chart */}
        <div className="p-5 bg-luminex-surface/50 border border-luminex-border/60 rounded-xl space-y-4">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-mono font-bold text-luminex-text flex items-center space-x-2">
              <HardDrive className="w-4 h-4 text-luminex-accent" />
              <span>Cleaner Reclamation Timeline</span>
            </h3>
            <span className="text-[11px] font-mono text-luminex-textMuted">
              {cleanerTrends.length} audit entries
            </span>
          </div>

          {cleanerTrends.length === 0 ? (
            <div className="h-44 flex flex-col items-center justify-center text-luminex-textMuted text-xs font-mono space-y-2">
              <Clock className="w-8 h-8 opacity-40" />
              <span>No disk clean sweeps recorded yet. Run a cleaner scan & execute to populate audit metrics.</span>
            </div>
          ) : (
            <div className="space-y-3 font-mono">
              {cleanerTrends.map((c, i) => {
                const widthPct = Math.min(100, Math.max(8, (c.bytes_freed / maxCleanerBytes) * 100));
                return (
                  <div key={i} className="space-y-1">
                    <div className="flex items-center justify-between text-xs">
                      <div className="flex items-center space-x-2">
                        <span className="text-luminex-text">{c.date}</span>
                        <span className="px-1.5 py-0.2 rounded text-[10px] bg-luminex-border/40 text-luminex-textMuted">
                          {c.top_category}
                        </span>
                      </div>
                      <span className="text-luminex-accent font-semibold">{formatBytes(c.bytes_freed)}</span>
                    </div>
                    <div className="w-full bg-luminex-border/30 h-2 rounded-full overflow-hidden">
                      <div
                        className="bg-luminex-accent h-full rounded-full transition-all duration-500"
                        style={{ width: `${widthPct}%` }}
                      />
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* System Load Rollup */}
        <div className="p-5 bg-luminex-surface/50 border border-luminex-border/60 rounded-xl space-y-4">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-mono font-bold text-luminex-text flex items-center space-x-2">
              <Cpu className="w-4 h-4 text-luminex-accent" />
              <span>Periodic System Pressure Rollup</span>
            </h3>
            <span className="text-[11px] font-mono text-luminex-textMuted">
              {systemTrends.length} rollups recorded
            </span>
          </div>

          {systemTrends.length === 0 ? (
            <div className="h-44 flex flex-col items-center justify-center text-luminex-textMuted text-xs font-mono space-y-2">
              <Clock className="w-8 h-8 opacity-40" />
              <span>No telemetry sample rollups recorded yet. The background supervisor samples periodic loads every 60s.</span>
            </div>
          ) : (
            <div className="space-y-3 font-mono">
              {systemTrends.slice(-5).map((s, idx) => (
                <div
                  key={idx}
                  className="p-2.5 rounded-lg bg-luminex-surface border border-luminex-border/30 flex items-center justify-between text-xs"
                >
                  <div className="flex items-center space-x-3">
                    <span className="text-luminex-textMuted text-[11px]">
                      {new Date(s.timestamp_ms).toLocaleTimeString()}
                    </span>
                    <span className="text-luminex-text font-semibold">
                      CPU: {s.cpu_percent.toFixed(1)}%
                    </span>
                  </div>
                  <div className="flex items-center space-x-4">
                    <span className="text-luminex-text font-semibold">
                      RAM: {s.ram_percent.toFixed(1)}%
                    </span>
                    <span className="text-luminex-accent font-semibold">
                      GPU: {s.gpu_percent.toFixed(1)}%
                    </span>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>

      {/* Pruning Confirmation Modal */}
      {showPruneModal && (
        <div className="fixed inset-0 bg-black/80 backdrop-blur-sm z-50 flex items-center justify-center p-4">
          <div className="bg-luminex-bg border border-luminex-border rounded-xl max-w-md w-full p-6 space-y-5 font-mono shadow-2xl">
            <div className="flex items-center space-x-3 text-amber-400">
              <ShieldAlert className="w-6 h-6" />
              <h3 className="text-base font-bold text-luminex-text">
                Prune Database Retention
              </h3>
            </div>

            <p className="text-xs text-luminex-textMuted">
              Delete aged historical records to keep your local SQLite database compact and fast. Luminex will automatically execute a VACUUM to reclaim physical disk blocks.
            </p>

            <div className="space-y-3 text-xs">
              <div>
                <label className="text-luminex-text block mb-1">
                  Keep Network Daily Data For:
                </label>
                <select
                  value={pruneNetDays}
                  onChange={(e) => setPruneNetDays(Number(e.target.value))}
                  className="w-full bg-luminex-surface border border-luminex-border rounded p-2 text-luminex-text"
                >
                  <option value={30}>30 Days</option>
                  <option value={60}>60 Days</option>
                  <option value={90}>90 Days (Recommended)</option>
                  <option value={180}>180 Days</option>
                </select>
              </div>

              <div>
                <label className="text-luminex-text block mb-1">
                  Keep Cleaner Audit Records For:
                </label>
                <select
                  value={pruneCleanDays}
                  onChange={(e) => setPruneCleanDays(Number(e.target.value))}
                  className="w-full bg-luminex-surface border border-luminex-border rounded p-2 text-luminex-text"
                >
                  <option value={60}>60 Days</option>
                  <option value={90}>90 Days</option>
                  <option value={180}>180 Days (Recommended)</option>
                  <option value={365}>365 Days</option>
                </select>
              </div>

              <div>
                <label className="text-luminex-text block mb-1">
                  Keep Periodic Telemetry Rollups For:
                </label>
                <select
                  value={pruneTelemDays}
                  onChange={(e) => setPruneTelemDays(Number(e.target.value))}
                  className="w-full bg-luminex-surface border border-luminex-border rounded p-2 text-luminex-text"
                >
                  <option value={7}>7 Days</option>
                  <option value={14}>14 Days</option>
                  <option value={30}>30 Days (Recommended)</option>
                </select>
              </div>
            </div>

            <div className="flex items-center justify-end space-x-3 pt-2">
              <button
                onClick={() => setShowPruneModal(false)}
                disabled={isPruning}
                className="px-4 py-2 bg-luminex-surface border border-luminex-border text-luminex-text text-xs rounded hover:bg-luminex-border/40 transition-all"
              >
                Cancel
              </button>
              <button
                onClick={() => void handlePruneConfirm()}
                disabled={isPruning}
                className="px-4 py-2 bg-amber-500 hover:bg-amber-600 text-black font-semibold text-xs rounded transition-all flex items-center space-x-1.5"
              >
                {isPruning ? <RefreshCw className="w-3.5 h-3.5 animate-spin" /> : <Trash2 className="w-3.5 h-3.5" />}
                <span>{isPruning ? "Pruning & Vacuuming..." : "Execute Prune"}</span>
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Export Modal */}
      {showExportModal && (
        <div className="fixed inset-0 bg-black/80 backdrop-blur-sm z-50 flex items-center justify-center p-4">
          <div className="bg-luminex-bg border border-luminex-border rounded-xl max-w-2xl w-full p-6 space-y-4 font-mono shadow-2xl">
            <div className="flex items-center justify-between">
              <div className="flex items-center space-x-2">
                <Download className="w-5 h-5 text-luminex-accent" />
                <h3 className="text-base font-bold text-luminex-text">
                  Export Analytics ({exportFormat.toUpperCase()})
                </h3>
              </div>
              <button
                onClick={() => {
                  setShowExportModal(false);
                  clearExportedContent();
                }}
                className="text-luminex-textMuted hover:text-white text-xs"
              >
                ✕ Close
              </button>
            </div>

            <textarea
              readOnly
              value={exportedContent ?? ""}
              rows={12}
              className="w-full bg-luminex-surface border border-luminex-border rounded-lg p-3 text-xs text-luminex-text font-mono resize-none focus:outline-none"
            />

            <div className="flex items-center justify-between text-xs">
              <span className="text-luminex-textMuted">
                {exportedContent?.length ?? 0} characters generated
              </span>
              <div className="flex items-center space-x-2">
                <button
                  onClick={() => void copyToClipboard()}
                  className="flex items-center space-x-1.5 px-3 py-2 bg-luminex-surface border border-luminex-border text-luminex-text rounded hover:bg-luminex-border/40 transition-all"
                >
                  {copySuccess ? <CheckCircle2 className="w-3.5 h-3.5 text-emerald-400" /> : <Copy className="w-3.5 h-3.5" />}
                  <span>{copySuccess ? "Copied!" : "Copy to Clipboard"}</span>
                </button>
                <button
                  onClick={downloadExportFile}
                  className="flex items-center space-x-1.5 px-4 py-2 bg-luminex-accent text-black font-semibold rounded hover:bg-luminex-accent/90 transition-all"
                >
                  <Download className="w-3.5 h-3.5" />
                  <span>Download File</span>
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
