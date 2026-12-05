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
        return { label: "PHYSICAL", variant: "success" as const };
      case "VpnTunnel":
        return { label: "VPN TUNNEL", variant: "warning" as const };
      case "HostVirtual":
        return { label: "HOST VIRTUAL", variant: "cyan" as const };
      case "Loopback":
        return { label: "LOOPBACK", variant: "secondary" as const };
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
              Network Radar &amp; Dual-Stream De-Duplication
            </h2>
            <p className="text-xs text-luminex-textMuted mt-0.5">
              Tracks actual physical NIC octets and isolates VPN tunnels (NetMod, WireGuard, OpenVPN)
              to eliminate double-counting.
            </p>
          </div>
        </div>
        <Badge variant="success" className="gap-1.5 py-1 px-3 numeric">
          <ShieldCheck className="w-3.5 h-3.5" />
          <span>DE-DUPLICATION ACTIVE</span>
        </Badge>
      </div>

      {!settings.enable_network_radar ? (
        <div className="hud-card p-10 flex flex-col items-center justify-center text-center space-y-4">
          <PowerOff className="w-10 h-10 text-luminex-textMuted" />
          <div>
            <h3 className="text-sm font-bold text-luminex-text">
              Network Radar is currently disabled
            </h3>
            <p className="text-xs text-luminex-textMuted mt-1 max-w-md">
              Adapter polling has been stopped and background CPU consumption is 0%.
            </p>
          </div>
          <button
            onClick={() => void updateSetting("enable_network_radar", "true")}
            className="px-4 py-2 rounded-lg bg-[#00ff88] text-[#04110b] font-semibold text-xs hover:opacity-90 shadow-glow"
          >
            Enable Network Radar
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
              <span>Network Radar degraded: {error}</span>
            </div>
          )}

          {/* Dual-Stream Speed Cards */}
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <div className="hud-card hud-card-interactive p-5">
              <div className="flex items-center justify-between mb-3">
                <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-[#00ff88]">
                  <Network className="w-4 h-4" />
                  <span>TRUE PHYSICAL BANDWIDTH</span>
                </div>
                <Badge variant="success">PRIMARY NIC</Badge>
              </div>
              <p className="text-xs text-luminex-textMuted mb-4">
                Ethernet &amp; Wi-Fi hardware adapters only. Split-tunnel and direct traffic counted once.
              </p>

              <div className="grid grid-cols-2 gap-3 numeric">
                <div className="p-3.5 rounded-xl border border-emerald-500/20 bg-[#05080d]/70">
                  <div className="flex items-center gap-1.5 text-luminex-textMuted text-[11px] mb-1">
                    <ArrowDownCircle className="w-3.5 h-3.5 text-[#00ff88]" />
                    <span>DOWNLOAD</span>
                  </div>
                  <div className="text-lg font-bold text-[#00ff88]">
                    {formatRate(snapshot?.physical_speed.down_bytes_sec ?? 0)}
                  </div>
                </div>

                <div className="p-3.5 rounded-xl border border-cyan-500/20 bg-[#05080d]/70">
                  <div className="flex items-center gap-1.5 text-luminex-textMuted text-[11px] mb-1">
                    <ArrowUpCircle className="w-3.5 h-3.5 text-cyan-400" />
                    <span>UPLOAD</span>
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
                  <span>TUNNEL / VPN STREAM</span>
                </div>
                <Badge variant="warning">ISOLATED</Badge>
              </div>
              <p className="text-xs text-luminex-textMuted mb-4">
                Encrypted tunnel interfaces (NetMod, Wintun, WireGuard). Isolated from physical totals.
              </p>

              <div className="grid grid-cols-2 gap-3 numeric">
                <div className="p-3.5 rounded-xl border border-amber-500/20 bg-[#05080d]/70">
                  <div className="flex items-center gap-1.5 text-luminex-textMuted text-[11px] mb-1">
                    <ArrowDownCircle className="w-3.5 h-3.5 text-amber-400" />
                    <span>TUNNEL IN</span>
                  </div>
                  <div className="text-lg font-bold text-amber-300">
                    {formatRate(snapshot?.tunnel_speed.down_bytes_sec ?? 0)}
                  </div>
                </div>

                <div className="p-3.5 rounded-xl border border-amber-500/20 bg-[#05080d]/70">
                  <div className="flex items-center gap-1.5 text-luminex-textMuted text-[11px] mb-1">
                    <ArrowUpCircle className="w-3.5 h-3.5 text-amber-300" />
                    <span>TUNNEL OUT</span>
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
                  60-Second Dual-Stream Throughput (KB/s)
                </h3>
                <p className="text-[11px] text-luminex-textMuted">
                  Physical Download vs. Physical Upload vs. Isolated VPN Tunnel
                </p>
              </div>
              <div className="flex items-center gap-3 text-[11px] text-luminex-textMuted">
                <span className="flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full bg-[#00ff88]" /> Physical Down
                </span>
                <span className="flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full bg-[#06b6d4]" /> Physical Up
                </span>
                <span className="flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full bg-[#f59e0b]" /> VPN Tunnel
                </span>
              </div>
            </div>
            <NeonAreaChart
              data={throughputSeries}
              xKey="tick"
              height={200}
              valueFormatter={(val) => `${Number(val).toFixed(1)} KB/s`}
              series={[
                { key: "physDown", label: "Physical Down", color: "#00ff88" },
                { key: "physUp", label: "Physical Up", color: "#06b6d4" },
                { key: "tunnelDown", label: "VPN Tunnel Down", color: "#f59e0b" },
              ]}
            />
          </div>

          {/* Today's Transferred Data Summary */}
          {dailyUsage && (
            <div className="hud-card p-5 text-xs">
              <div className="flex items-center justify-between mb-3">
                <span className="font-bold text-luminex-text uppercase tracking-wider">
                  Today&apos;s Total Usage Log ({dailyUsage.date})
                </span>
                <span className="text-[11px] text-luminex-textMuted numeric">
                  SQLite · network_daily_usage
                </span>
              </div>
              <div className="grid grid-cols-2 md:grid-cols-4 gap-3 numeric">
                <div className="p-3 rounded-xl border border-emerald-500/15 bg-[#05080d]/60">
                  <div className="text-[10px] text-luminex-textMuted">PHYSICAL DOWNLOAD</div>
                  <div className="text-sm font-bold text-[#00ff88] mt-1">
                    {formatBytes(dailyUsage.physical_in_bytes)}
                  </div>
                </div>
                <div className="p-3 rounded-xl border border-cyan-500/15 bg-[#05080d]/60">
                  <div className="text-[10px] text-luminex-textMuted">PHYSICAL UPLOAD</div>
                  <div className="text-sm font-bold text-cyan-300 mt-1">
                    {formatBytes(dailyUsage.physical_out_bytes)}
                  </div>
                </div>
                <div className="p-3 rounded-xl border border-amber-500/15 bg-[#05080d]/60">
                  <div className="text-[10px] text-luminex-textMuted">TUNNEL DOWNLOAD</div>
                  <div className="text-sm font-bold text-amber-300 mt-1">
                    {formatBytes(dailyUsage.tunnel_in_bytes)}
                  </div>
                </div>
                <div className="p-3 rounded-xl border border-amber-500/15 bg-[#05080d]/60">
                  <div className="text-[10px] text-luminex-textMuted">TUNNEL UPLOAD</div>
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
              Detected Network Interfaces ({snapshot?.adapters.length ?? 0})
            </h3>
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead>
                  <tr className="border-b border-emerald-500/20 text-luminex-textMuted text-[11px] uppercase">
                    <th className="pb-2.5">Adapter Name</th>
                    <th className="pb-2.5">Description</th>
                    <th className="pb-2.5">Classification</th>
                    <th className="pb-2.5">Status</th>
                    <th className="pb-2.5 text-right">Total In</th>
                    <th className="pb-2.5 text-right">Total Out</th>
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
                            {ad.oper_status === 1 ? "UP" : "DOWN"}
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
