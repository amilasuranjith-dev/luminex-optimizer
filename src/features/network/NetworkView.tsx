import { useShallow } from "zustand/react/shallow";
import React, { useEffect, useMemo } from "react";
import { useNetworkStore } from "../../store/networkStore";
import { useSettingsStore } from "../../store/settingsStore";
import { NeonAreaChart } from "../../components/charts";
import { Badge } from "../../components/ui/Badge";
import {
  Radio,
  ArrowDownCircle,
  ArrowUpCircle,
  ShieldCheck,
  PowerOff,
  AlertTriangle,
  Server,
  Network,
} from "lucide-react";
import type { AdapterClass } from "../../bindings/AdapterClass";

export const NetworkView: React.FC = () => {
  const { settings, updateSetting } = useSettingsStore(useShallow((s) => ({ settings: s.settings, updateSetting: s.updateSetting })));
  const {
    snapshot,
    history,
    dailyUsage,
    loading,
    error,
    fetchSnapshot,
    fetchHistory,
    fetchDailyUsage,
  } = useNetworkStore(useShallow((s) => ({ snapshot: s.snapshot, history: s.history, dailyUsage: s.dailyUsage, loading: s.loading, error: s.error, fetchSnapshot: s.fetchSnapshot, fetchHistory: s.fetchHistory, fetchDailyUsage: s.fetchDailyUsage })));

  useEffect(() => {
    if (settings.enable_network_radar) {
      void fetchSnapshot();
      void fetchHistory();
      void fetchDailyUsage();
      const interval = setInterval(() => {
        void fetchSnapshot();
      }, 1000);
      const usageInterval = setInterval(() => {
        void fetchDailyUsage();
      }, 10000);
      return () => {
        clearInterval(interval);
        clearInterval(usageInterval);
      };
    }
  }, [settings.enable_network_radar, fetchSnapshot, fetchHistory, fetchDailyUsage]);

  const formatRate = (bytesSec: number) => {
    if (bytesSec >= 1024 * 1024) {
      return `${(bytesSec / (1024 * 1024)).toFixed(2)} MB/s`;
    }
    if (bytesSec >= 1024) {
      return `${(bytesSec / 1024).toFixed(1)} KB/s`;
    }
    return `${bytesSec} B/s`;
  };

  const formatBytes = (bytes: number) => {
    if (bytes >= 1024 * 1024 * 1024) {
      return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
    }
    if (bytes >= 1024 * 1024) {
      return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    }
    return `${bytes} B`;
  };

  const classBadge = (cls: AdapterClass) => {
    switch (cls) {
      case "Physical":
        return { label: "WI-FI / ETHERNET", variant: "success" as const };
      case "VpnTunnel":
        return { label: "VPN CONNECTION", variant: "warning" as const };
      case "HostVirtual":
        return { label: "VIRTUAL CONNECTION", variant: "cyan" as const };
      case "Loopback":
        return { label: "THIS COMPUTER", variant: "secondary" as const };
      default:
        return { label: "UNKNOWN", variant: "secondary" as const };
    }
  };

  const throughputSeries = useMemo(() => {
    const bounded = history.slice(-60);
    return bounded.map((h, idx) => ({
      tick: `-${bounded.length - idx}s`,
      physDown: Number((h.physical_speed.down_bytes_sec / 1024).toFixed(1)),
      physUp: Number((h.physical_speed.up_bytes_sec / 1024).toFixed(1)),
      tunnelDown: Number((h.tunnel_speed.down_bytes_sec / 1024).toFixed(1)),
    }));
  }, [history]);

  return (
    <div className="space-y-6">
      {/* Header Banner */}
      <div className="hud-card p-5 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3">
          <div className="h-10 w-10 rounded-xl border border-emerald-400/35 bg-emerald-500/10 shadow-glow grid place-items-center">
            <Radio className="w-5 h-5 text-[#00ff88]" />
          </div>
          <div>
            <h2 className="text-base font-bold text-luminex-text tracking-tight">
              Internet Use
            </h2>
            <p className="text-xs text-luminex-textMuted mt-0.5">
              See how much data moves through your regular connection and VPN (secure connection).
              Each is shown separately so data is not counted twice.
            </p>
          </div>
        </div>
        <Badge variant="success" className="gap-1.5 py-1 px-3 numeric">
          <ShieldCheck className="w-3.5 h-3.5" />
          <span>DOUBLE COUNTING PREVENTED</span>
        </Badge>
      </div>

      {!settings.enable_network_radar ? (
        <div className="hud-card p-10 flex flex-col items-center justify-center text-center space-y-4">
          <PowerOff className="w-10 h-10 text-luminex-textMuted" />
          <div>
            <h3 className="text-sm font-bold text-luminex-text">
              Internet use tracking is turned off
            </h3>
            <p className="text-xs text-luminex-textMuted mt-1 max-w-md">
              Live tracking has stopped. Turn it on whenever you want to check your connection.
            </p>
          </div>
          <button
            onClick={() => void updateSetting("enable_network_radar", "true")}
            className="px-4 py-2 rounded-lg bg-[#00ff88] text-[#04110b] font-semibold text-xs hover:opacity-90 shadow-glow"
          >
            Turn on internet tracking
          </button>
        </div>
      ) : loading && !snapshot ? (
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          {[1, 2].map((i) => (
            <div key={i} className="hud-card p-6 space-y-4">
              <div className="h-4 w-32 skeleton rounded" />
              <div className="h-8 w-48 skeleton rounded" />
              <div className="h-24 w-full skeleton rounded" />
            </div>
          ))}
        </div>
      ) : (
        <div className="space-y-5">
          {error && (
            <div className="p-3.5 rounded-xl border border-red-500/40 bg-red-950/30 text-red-300 text-xs flex items-center gap-2">
              <AlertTriangle className="w-4 h-4 shrink-0" />
              <span>Some connection details are unavailable: {error}</span>
            </div>
          )}

          {/* Dual-Stream Speed Cards */}
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <div className="hud-card hud-card-interactive p-5">
              <div className="flex items-center justify-between mb-3">
                <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-[#00ff88]">
                  <Network className="w-4 h-4" />
                  <span>REGULAR CONNECTION</span>
                </div>
                <Badge variant="success">WI-FI / ETHERNET</Badge>
              </div>
              <p className="text-xs text-luminex-textMuted mb-4">
                Data sent through your Wi-Fi or network cable. Each transfer is counted once.
              </p>

              <div className="grid grid-cols-2 gap-3 numeric">
                <div className="p-3.5 rounded-xl border border-emerald-500/20 bg-[#05080d]/70">
                  <div className="flex items-center gap-1.5 text-luminex-textMuted text-[11px] mb-1">
                    <ArrowDownCircle className="w-3.5 h-3.5 text-[#00ff88]" />
                    <span>DOWNLOADING</span>
                  </div>
                  <div className="text-lg font-bold text-[#00ff88]">
                    {formatRate(snapshot?.physical_speed.down_bytes_sec ?? 0)}
                  </div>
                </div>

                <div className="p-3.5 rounded-xl border border-cyan-500/20 bg-[#05080d]/70">
                  <div className="flex items-center gap-1.5 text-luminex-textMuted text-[11px] mb-1">
                    <ArrowUpCircle className="w-3.5 h-3.5 text-cyan-400" />
                    <span>UPLOADING</span>
                  </div>
                  <div className="text-lg font-bold text-cyan-300">
                    {formatRate(snapshot?.physical_speed.up_bytes_sec ?? 0)}
                  </div>
                </div>
              </div>
            </div>

            <div className="hud-card hud-card-interactive p-5">
              <div className="flex items-center justify-between mb-3">
                <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-amber-400">
                  <Server className="w-4 h-4" />
                  <span>VPN CONNECTION</span>
                </div>
                <Badge variant="warning">SHOWN SEPARATELY</Badge>
              </div>
              <p className="text-xs text-luminex-textMuted mb-4">
                Data sent through your VPN. It is shown separately from your regular connection.
              </p>

              <div className="grid grid-cols-2 gap-3 numeric">
                <div className="p-3.5 rounded-xl border border-amber-500/20 bg-[#05080d]/70">
                  <div className="flex items-center gap-1.5 text-luminex-textMuted text-[11px] mb-1">
                    <ArrowDownCircle className="w-3.5 h-3.5 text-amber-400" />
                    <span>VPN DOWNLOAD</span>
                  </div>
                  <div className="text-lg font-bold text-amber-300">
                    {formatRate(snapshot?.tunnel_speed.down_bytes_sec ?? 0)}
                  </div>
                </div>

                <div className="p-3.5 rounded-xl border border-amber-500/20 bg-[#05080d]/70">
                  <div className="flex items-center gap-1.5 text-luminex-textMuted text-[11px] mb-1">
                    <ArrowUpCircle className="w-3.5 h-3.5 text-amber-300" />
                    <span>VPN UPLOAD</span>
                  </div>
                  <div className="text-lg font-bold text-amber-200">
                    {formatRate(snapshot?.tunnel_speed.up_bytes_sec ?? 0)}
                  </div>
                </div>
              </div>
            </div>
          </div>

          {/* 60-Second Dual-Stream Neon Area Chart */}
          <div className="hud-card p-5">
            <div className="flex flex-wrap items-center justify-between gap-2 mb-4">
              <div>
                <h3 className="text-sm font-semibold text-luminex-text">
                  Connection speed in the last minute (KB/s)
                </h3>
                <p className="text-[11px] text-luminex-textMuted">
                  Regular connection and VPN use are shown separately.
                </p>
              </div>
              <div className="flex items-center gap-3 text-[11px] text-luminex-textMuted">
                <span className="flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full bg-[#00ff88]" /> Regular download
                </span>
                <span className="flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full bg-[#06b6d4]" /> Regular upload
                </span>
                <span className="flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full bg-[#f59e0b]" /> VPN
                </span>
              </div>
            </div>
            <NeonAreaChart
              data={throughputSeries}
              xKey="tick"
              height={200}
              valueFormatter={(val) => `${Number(val).toFixed(1)} KB/s`}
              series={[
                { key: "physDown", label: "Regular download", color: "#00ff88" },
                { key: "physUp", label: "Regular upload", color: "#06b6d4" },
                { key: "tunnelDown", label: "VPN download", color: "#f59e0b" },
              ]}
            />
          </div>

          {/* Today's Transferred Data Summary */}
          {dailyUsage && (
            <div className="hud-card p-5 text-xs">
              <div className="flex items-center justify-between mb-3">
                <span className="font-bold text-luminex-text uppercase tracking-wider">
                  Today&apos;s data use ({dailyUsage.date})
                </span>
                <span className="text-[11px] text-luminex-textMuted numeric">
                </span>
              </div>
              <div className="grid grid-cols-2 md:grid-cols-4 gap-3 numeric">
                <div className="p-3 rounded-xl border border-emerald-500/15 bg-[#05080d]/60">
                  <div className="text-[10px] text-luminex-textMuted">REGULAR DOWNLOAD</div>
                  <div className="text-sm font-bold text-[#00ff88] mt-1">
                    {formatBytes(dailyUsage.physical_in_bytes)}
                  </div>
                </div>
                <div className="p-3 rounded-xl border border-cyan-500/15 bg-[#05080d]/60">
                  <div className="text-[10px] text-luminex-textMuted">REGULAR UPLOAD</div>
                  <div className="text-sm font-bold text-cyan-300 mt-1">
                    {formatBytes(dailyUsage.physical_out_bytes)}
                  </div>
                </div>
                <div className="p-3 rounded-xl border border-amber-500/15 bg-[#05080d]/60">
                  <div className="text-[10px] text-luminex-textMuted">VPN DOWNLOAD</div>
                  <div className="text-sm font-bold text-amber-300 mt-1">
                    {formatBytes(dailyUsage.tunnel_in_bytes)}
                  </div>
                </div>
                <div className="p-3 rounded-xl border border-amber-500/15 bg-[#05080d]/60">
                  <div className="text-[10px] text-luminex-textMuted">VPN UPLOAD</div>
                  <div className="text-sm font-bold text-amber-200 mt-1">
                    {formatBytes(dailyUsage.tunnel_out_bytes)}
                  </div>
                </div>
              </div>
            </div>
          )}

          {/* Detected Adapters Table */}
          <div className="hud-card p-5">
            <h3 className="text-xs font-bold text-[#00ff88] uppercase tracking-wider mb-3">
              Connections found ({snapshot?.adapters.length ?? 0})
            </h3>
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead>
                  <tr className="border-b border-emerald-500/20 text-luminex-textMuted text-[11px] uppercase">
                    <th className="pb-2.5">Connection</th>
                    <th className="pb-2.5">Details</th>
                    <th className="pb-2.5">Type</th>
                    <th className="pb-2.5">Status</th>
                    <th className="pb-2.5 text-right">Downloaded</th>
                    <th className="pb-2.5 text-right">Uploaded</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-emerald-500/10 text-[12px]">
                  {snapshot?.adapters.map((ad) => {
                    const badge = classBadge(ad.adapter_class);
                    return (
                      <tr key={ad.guid} className="hover:bg-luminex-panelHover/60">
                        <td className="py-2.5 font-semibold text-luminex-text">{ad.name}</td>
                        <td className="py-2.5 text-luminex-textMuted truncate max-w-xs">
                          {ad.description}
                        </td>
                        <td className="py-2.5">
                          <Badge variant={badge.variant}>{badge.label}</Badge>
                        </td>
                        <td className="py-2.5 numeric">
                          <span
                            className={
                              ad.oper_status === 1
                                ? "text-[#00ff88] font-bold"
                                : "text-luminex-textMuted"
                            }
                          >
                            {ad.oper_status === 1 ? "ON" : "OFF"}
                          </span>
                        </td>
                        <td className="py-2.5 text-right text-luminex-text numeric">
                          {formatBytes(ad.in_octets)}
                        </td>
                        <td className="py-2.5 text-right text-luminex-text numeric">
                          {formatBytes(ad.out_octets)}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
