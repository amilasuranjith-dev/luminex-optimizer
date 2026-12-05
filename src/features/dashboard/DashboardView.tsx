import { useShallow } from "zustand/react/shallow";
import React, { useEffect, useMemo } from "react";
import { RadialGaugeMeter, NeonAreaChart } from "../../components/charts";
import { useTelemetryStore } from "../../store/telemetryStore";
import { useSettingsStore } from "../../store/settingsStore";
import { Badge } from "../../components/ui/Badge";
import {
  Activity,
  Cpu,
  Flame,
  Gauge,
  MemoryStick,
  PowerOff,
  AlertTriangle,
} from "lucide-react";

export const DashboardView: React.FC = () => {
  const { settings, updateSetting } = useSettingsStore(useShallow((s) => ({ settings: s.settings, updateSetting: s.updateSetting })));
  const { snapshot, history, loading, error, fetchSnapshot, fetchHistory } = useTelemetryStore(useShallow((s) => ({ snapshot: s.snapshot, history: s.history, loading: s.loading, error: s.error, fetchSnapshot: s.fetchSnapshot, fetchHistory: s.fetchHistory })));

  useEffect(() => {
    if (settings.enable_telemetry) {
      void fetchSnapshot();
      void fetchHistory();
      const interval = setInterval(() => {
        void fetchSnapshot();
      }, 1000);
      return () => clearInterval(interval);
    }
  }, [settings.enable_telemetry, fetchSnapshot, fetchHistory]);

  const formatGb = (bytes: number) => (bytes / (1024 * 1024 * 1024)).toFixed(1);

  const areaData = useMemo(() => {
    const bounded = history.slice(-60);
    return bounded.map((h, idx) => ({
      tick: `-${bounded.length - idx}s`,
      cpu: Math.round(h.cpu_memory.cpu_usage_pct * 10) / 10,
      ram: Math.round(h.cpu_memory.ram_usage_pct * 10) / 10,
      gpu: Math.round(h.gpu.engine_usage_pct * 10) / 10,
    }));
  }, [history]);

  const cpuPct = snapshot ? Math.round(snapshot.cpu_memory.cpu_usage_pct) : 0;
  const ramPct = snapshot ? Math.round(snapshot.cpu_memory.ram_usage_pct) : 0;
  const gpuPct = snapshot ? Math.round(snapshot.gpu.engine_usage_pct) : 0;
  const cpuTemp = snapshot?.thermals.cpu_temp_celsius ?? null;
  const gpuTemp = snapshot?.thermals.gpu_temp_celsius ?? null;

  return (
    <div className="space-y-6">
      {/* HUD Top Header */}
      <div className="hud-card p-5 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3">
          <div className="h-10 w-10 rounded-xl border border-emerald-400/35 bg-emerald-500/10 shadow-glow grid place-items-center">
            <Gauge className="w-5 h-5 text-[#00ff88]" aria-hidden="true" />
          </div>
          <div>
            <h2 className="text-base font-bold tracking-tight text-luminex-text">
              Hardware Telemetry HUD
            </h2>
            <p className="text-xs text-luminex-textMuted">
              Live 1s native Rust sensor feed · CPU, RAM, GPU &amp; Thermal monitors
            </p>
          </div>
        </div>
        <div className="flex items-center gap-2">
          <Badge variant={settings.enable_telemetry ? "success" : "secondary"}>
            {settings.enable_telemetry ? "LIVE 1Hz STREAM" : "SAMPLER STOPPED"}
          </Badge>
          {snapshot && (
            <Badge variant="cyan" className="numeric">
              {snapshot.gpu.vendor} ({snapshot.gpu.source})
            </Badge>
          )}
        </div>
      </div>

      {/* Telemetry Kill-Switch Disabled State */}
      {!settings.enable_telemetry ? (
        <div className="hud-card p-10 flex flex-col items-center justify-center text-center space-y-4">
          <PowerOff className="w-10 h-10 text-luminex-textMuted" />
          <div>
            <h3 className="text-sm font-bold text-luminex-text">
              Hardware telemetry is disabled
            </h3>
            <p className="text-xs text-luminex-textMuted mt-1 max-w-md">
              The telemetry sampler thread has been stopped and all channel resources released.
              Background CPU consumption is 0%.
            </p>
          </div>
          <button
            onClick={() => void updateSetting("enable_telemetry", "true")}
            className="px-4 py-2 rounded-lg bg-[#00ff88] text-[#04110b] font-semibold text-xs hover:opacity-90 shadow-glow"
          >
            Enable telemetry
          </button>
        </div>
      ) : loading && !snapshot ? (
        /* Loading Skeleton State */
        <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
          {[1, 2, 3].map((i) => (
            <div
              key={i}
              className="hud-card p-6 flex flex-col items-center space-y-3"
            >
              <div className="w-32 h-32 rounded-full skeleton" />
              <div className="h-4 w-28 skeleton rounded" />
              <div className="h-3 w-20 skeleton rounded" />
            </div>
          ))}
        </div>
      ) : (
        <div className="space-y-5">
          {error && (
            <div className="p-3.5 rounded-xl border border-red-500/40 bg-red-950/30 text-red-300 text-xs flex items-center gap-2">
              <AlertTriangle className="w-4 h-4 shrink-0" />
              <span>Telemetry degraded: {error}</span>
            </div>
          )}

          {/* Primary Bento Grid — 3 Gaming Speedometer Gauges */}
          <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
            <div className="hud-card hud-card-interactive p-5 flex flex-col items-center">
              <div className="w-full flex items-center justify-between mb-2">
                <span className="text-xs font-semibold uppercase tracking-wider text-luminex-textMuted flex items-center gap-1.5">
                  <Cpu className="w-3.5 h-3.5 text-[#00ff88]" />
                  CPU utilization
                </span>
                <Badge variant="success" className="numeric">
                  1s poll
                </Badge>
              </div>
              <RadialGaugeMeter
                value={cpuPct}
                label="CPU Load"
                sublabel="Processor"
                accentColor="#00ff88"
              />
            </div>

            <div className="hud-card hud-card-interactive p-5 flex flex-col items-center">
              <div className="w-full flex items-center justify-between mb-2">
                <span className="text-xs font-semibold uppercase tracking-wider text-luminex-textMuted flex items-center gap-1.5">
                  <MemoryStick className="w-3.5 h-3.5 text-[#10b981]" />
                  System memory
                </span>
                <span className="text-[11px] text-luminex-textMuted numeric">
                  {formatGb(snapshot?.cpu_memory.ram_used_bytes ?? 0)} /{" "}
                  {formatGb(snapshot?.cpu_memory.ram_total_bytes ?? 0)} GB
                </span>
              </div>
              <RadialGaugeMeter
                value={ramPct}
                label="RAM Used"
                sublabel={`${formatGb(snapshot?.cpu_memory.ram_used_bytes ?? 0)} GB`}
                accentColor="#10b981"
              />
            </div>

            <div className="hud-card hud-card-interactive p-5 flex flex-col items-center">
              <div className="w-full flex items-center justify-between mb-2">
                <span className="text-xs font-semibold uppercase tracking-wider text-luminex-textMuted flex items-center gap-1.5">
                  <Activity className="w-3.5 h-3.5 text-[#06b6d4]" />
                  GPU usage
                </span>
                <span className="text-[11px] text-cyan-300 numeric">
                  {snapshot?.gpu.source ?? "PDH"}
                </span>
              </div>
              <RadialGaugeMeter
                value={gpuPct}
                label="GPU Engine"
                sublabel={snapshot?.gpu.vendor ?? "Display"}
                accentColor="#06b6d4"
              />
            </div>
          </div>

          {/* 60-Second Real-Time Telemetry Area Chart + Thermal Gauges */}
          <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
            <div className="hud-card p-5 lg:col-span-2">
              <div className="flex items-center justify-between mb-4">
                <div>
                  <h3 className="text-sm font-semibold text-luminex-text">
                    60-Second System Load Telemetry
                  </h3>
                  <p className="text-[11px] text-luminex-textMuted">
                    Bounded 60-point ring buffer · hover for exact per-second percentages
                  </p>
                </div>
                <div className="flex items-center gap-3 text-[11px] text-luminex-textMuted">
                  <span className="flex items-center gap-1.5">
                    <span className="h-2 w-2 rounded-full bg-[#00ff88]" /> CPU
                  </span>
                  <span className="flex items-center gap-1.5">
                    <span className="h-2 w-2 rounded-full bg-[#10b981]" /> RAM
                  </span>
                  <span className="flex items-center gap-1.5">
                    <span className="h-2 w-2 rounded-full bg-[#06b6d4]" /> GPU
                  </span>
                </div>
              </div>
              <NeonAreaChart
                data={areaData}
                xKey="tick"
                yDomain={[0, 100]}
                height={210}
                valueFormatter={(val) => `${Number(val).toFixed(1)}%`}
                series={[
                  { key: "cpu", label: "CPU Load", color: "#00ff88" },
                  { key: "ram", label: "RAM Used", color: "#10b981" },
                  { key: "gpu", label: "GPU Engine", color: "#06b6d4" },
                ]}
              />
            </div>

            {/* Hardware Temperatures Card */}
            <div className="hud-card p-5 flex flex-col justify-between">
              <div className="mb-3">
                <div className="flex items-center gap-2 text-sm font-semibold text-luminex-text">
                  <Flame className="w-4 h-4 text-[#00ff88]" />
                  <span>Hardware temperatures</span>
                </div>
                <p className="text-[11px] text-luminex-textMuted mt-0.5">
                  Honest sensor labelling · no fabricated readings or kernel drivers
                </p>
              </div>

              <div className="grid grid-cols-2 gap-2">
                <div className="flex flex-col items-center rounded-xl border border-emerald-500/15 bg-[#05080d]/60 p-2">
                  <RadialGaugeMeter
                    value={cpuTemp}
                    max={105}
                    unit="°C"
                    label="CPU Temp"
                    sublabel={snapshot?.thermals.cpu_temp_label ?? "Unavailable"}
                    accentColor="#00ff88"
                    size={126}
                  />
                </div>
                <div className="flex flex-col items-center rounded-xl border border-emerald-500/15 bg-[#05080d]/60 p-2">
                  <RadialGaugeMeter
                    value={gpuTemp}
                    max={100}
                    unit="°C"
                    label="GPU Temp"
                    sublabel={snapshot?.thermals.gpu_temp_label ?? "Unavailable"}
                    accentColor="#06b6d4"
                    size={126}
                  />
                </div>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
