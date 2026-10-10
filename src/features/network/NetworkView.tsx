import React, { useEffect } from "react";
import { useNetworkStore } from "../../store/networkStore";
import { useSettingsStore } from "../../store/settingsStore";
import { Sparkline } from "../../components/Sparkline";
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
  const { settings, updateSetting } = useSettingsStore();
  const {
    snapshot,
    history,
    dailyUsage,
    loading,
    error,
    fetchSnapshot,
    fetchHistory,
    fetchDailyUsage,
  } = useNetworkStore();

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
        return {
          label: "PHYSICAL",
          color: "border-luminex-accent text-luminex-accent bg-luminex-accent/10",
        };
      case "VpnTunnel":
        return {
          label: "VPN TUNNEL",
          color: "border-luminex-neonOrange text-luminex-neonOrange bg-luminex-neonOrange/10",
        };
      case "HostVirtual":
        return {
          label: "HOST VIRTUAL",
          color: "border-blue-400 text-blue-400 bg-blue-950/20",
        };
      case "Loopback":
        return {
          label: "LOOPBACK",
          color: "border-zinc-500 text-zinc-400 bg-zinc-900/30",
        };
      default:
        return {
          label: "UNKNOWN",
          color: "border-zinc-500 text-zinc-400 bg-zinc-900/30",
        };
    }
  };

  const physDownHistory = history.map(
    (h) => h.physical_speed.down_bytes_sec / (1024 * 1024)
  );
  const physUpHistory = history.map(
    (h) => h.physical_speed.up_bytes_sec / (1024 * 1024)
  );
  const tunDownHistory = history.map(
    (h) => h.tunnel_speed.down_bytes_sec / (1024 * 1024)
  );

  return (
    <div className="space-y-6">
      {/* Header Banner */}
      <div className="p-4 rounded-lg border border-luminex-border bg-luminex-surface/60 flex items-center justify-between">
        <div className="flex items-center space-x-3">
          <Radio className="w-5 h-5 text-luminex-accent animate-pulse" />
          <div>
            <h2 className="font-mono text-sm font-bold text-luminex-text">
              NETWORK RADAR & DUAL-STREAM DE-DUPLICATION
            </h2>
            <p className="font-mono text-[11px] text-luminex-textMuted mt-0.5">
              Tracks actual physical adapter octets and isolates VPN tunnels (NetMod, WireGuard, OpenVPN)
              to prevent double-counting.
            </p>
          </div>
        </div>
        <div className="flex items-center space-x-2 px-3 py-1 rounded border border-luminex-accent/40 bg-luminex-accent/10 text-luminex-accent font-mono text-xs font-bold">
          <ShieldCheck className="w-4 h-4" />
          <span>DE-DUPLICATION ACTIVE</span>
        </div>
      </div>

      {!settings.enable_network_radar ? (
        /* Disabled Kill Switch State */
        <div className="p-8 rounded-lg border border-luminex-border bg-luminex-surface/40 flex flex-col items-center justify-center text-center space-y-4">
          <PowerOff className="w-10 h-10 text-luminex-textMuted" />
          <div>
            <h3 className="font-mono text-sm font-bold text-luminex-text">
              NETWORK RADAR IS CURRENTLY DISABLED
            </h3>
            <p className="font-mono text-xs text-luminex-textMuted mt-1 max-w-md">
              Adapter polling has been stopped and background CPU consumption is 0%.
            </p>
          </div>
          <button
            onClick={() => void updateSetting("enable_network_radar", "true")}
            className="px-4 py-2 rounded bg-luminex-accent text-black font-mono font-bold text-xs hover:opacity-90 transition-opacity"
          >
            ENABLE NETWORK RADAR
          </button>
        </div>
      ) : loading && !snapshot ? (
        /* Loading Skeleton State */
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          {[1, 2].map((i) => (
            <div
              key={i}
              className="p-6 rounded-lg border border-luminex-border bg-luminex-surface/40 animate-pulse space-y-4"
            >
              <div className="h-4 w-32 bg-luminex-border/30 rounded" />
              <div className="h-8 w-48 bg-luminex-border/40 rounded" />
              <div className="h-16 w-full bg-luminex-border/20 rounded" />
            </div>
          ))}
        </div>
      ) : (
        /* Active Dual-Stream Bandwidth Cards */
        <div className="space-y-6">
          {error && (
            <div className="p-3 rounded border border-red-500/40 bg-red-950/20 text-red-400 font-mono text-xs flex items-center space-x-2">
              <AlertTriangle className="w-4 h-4 shrink-0" />
              <span>Network Radar degraded: {error}</span>
            </div>
          )}

          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            {/* Stream 1: True Physical Bandwidth */}
            <div className="p-5 rounded-lg border border-luminex-border bg-luminex-surface/60">
              <div className="flex items-center justify-between mb-3">
                <div className="flex items-center space-x-2 text-xs font-mono text-luminex-accent font-bold">
                  <Network className="w-4 h-4" />
                  <span>TRUE PHYSICAL BANDWIDTH</span>
                </div>
                <span className="text-[10px] font-mono px-2 py-0.5 rounded border border-luminex-accent/50 text-luminex-accent">
                  PRIMARY INTERNET
                </span>
              </div>
              <p className="text-[11px] font-mono text-luminex-textMuted mb-4">
                Ethernet & Wi-Fi hardware NICs only. Split-tunnel and direct traffic counted once.
              </p>

              <div className="grid grid-cols-2 gap-4 mb-4 font-mono">
                <div className="p-3 rounded border border-luminex-border/40 bg-black/40">
                  <div className="flex items-center space-x-1.5 text-luminex-textMuted text-xs mb-1">
                    <ArrowDownCircle className="w-3.5 h-3.5 text-luminex-accent" />
                    <span>DOWNLOAD</span>
                  </div>
                  <div className="text-lg font-bold text-luminex-accent">
                    {formatRate(snapshot?.physical_speed.down_bytes_sec ?? 0)}
                  </div>
                </div>

                <div className="p-3 rounded border border-luminex-border/40 bg-black/40">
                  <div className="flex items-center space-x-1.5 text-luminex-textMuted text-xs mb-1">
                    <ArrowUpCircle className="w-3.5 h-3.5 text-luminex-neonOrange" />
                    <span>UPLOAD</span>
                  </div>
                  <div className="text-lg font-bold text-luminex-neonOrange">
                    {formatRate(snapshot?.physical_speed.up_bytes_sec ?? 0)}
                  </div>
                </div>
              </div>

              <div className="grid grid-cols-2 gap-2">
                <div className="flex flex-col items-center">
                  <span className="text-[10px] font-mono text-luminex-textMuted mb-1 self-start">
                    60s DOWNLOAD
                  </span>
                  <Sparkline data={physDownHistory} width={160} height={36} />
                </div>
                <div className="flex flex-col items-center">
                  <span className="text-[10px] font-mono text-luminex-textMuted mb-1 self-start">
                    60s UPLOAD
                  </span>
                  <Sparkline
                    data={physUpHistory}
                    color="var(--luminex-neonOrange)"
                    width={160}
                    height={36}
                  />
                </div>
              </div>
            </div>

            {/* Stream 2: Tunnel / VPN Stream */}
            <div className="p-5 rounded-lg border border-luminex-border bg-luminex-surface/60">
              <div className="flex items-center justify-between mb-3">
                <div className="flex items-center space-x-2 text-xs font-mono text-luminex-neonOrange font-bold">
                  <Server className="w-4 h-4" />
                  <span>TUNNEL / VPN STREAM</span>
                </div>
                <span className="text-[10px] font-mono px-2 py-0.5 rounded border border-luminex-neonOrange/50 text-luminex-neonOrange">
                  ISOLATED (NOT SUMMED)
                </span>
              </div>
              <p className="text-[11px] font-mono text-luminex-textMuted mb-4">
                Encrypted tunnel interfaces (NetMod, Wintun, WireGuard). Shown for verification.
              </p>

              <div className="grid grid-cols-2 gap-4 mb-4 font-mono">
                <div className="p-3 rounded border border-luminex-border/40 bg-black/40">
                  <div className="flex items-center space-x-1.5 text-luminex-textMuted text-xs mb-1">
                    <ArrowDownCircle className="w-3.5 h-3.5 text-luminex-neonOrange" />
                    <span>TUNNEL IN</span>
                  </div>
                  <div className="text-lg font-bold text-luminex-neonOrange">
                    {formatRate(snapshot?.tunnel_speed.down_bytes_sec ?? 0)}
                  </div>
                </div>

                <div className="p-3 rounded border border-luminex-border/40 bg-black/40">
                  <div className="flex items-center space-x-1.5 text-luminex-textMuted text-xs mb-1">
                    <ArrowUpCircle className="w-3.5 h-3.5 text-yellow-400" />
                    <span>TUNNEL OUT</span>
                  </div>
                  <div className="text-lg font-bold text-yellow-400">
                    {formatRate(snapshot?.tunnel_speed.up_bytes_sec ?? 0)}
                  </div>
                </div>
              </div>

              <div className="flex flex-col items-center">
                <span className="text-[10px] font-mono text-luminex-textMuted mb-1 self-start">
                  60s TUNNEL TRAFFIC SPEED
                </span>
                <Sparkline
                  data={tunDownHistory}
                  color="var(--luminex-neonOrange)"
                  width={340}
                  height={40}
                />
              </div>
            </div>
          </div>

          {/* Today's Transferred Data Summary */}
          {dailyUsage && (
            <div className="p-4 rounded-lg border border-luminex-border bg-luminex-surface/60 font-mono text-xs">
              <div className="flex items-center justify-between mb-3 text-luminex-text font-bold">
                <span>TODAY&apos;S TOTAL USAGE LOG ({dailyUsage.date})</span>
                <span className="text-[11px] text-luminex-textMuted font-normal">
                  Persisted to SQLite (network_daily_usage)
                </span>
              </div>
              <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
                <div className="p-2.5 rounded border border-luminex-border/40 bg-black/40">
                  <div className="text-[10px] text-luminex-textMuted">PHYSICAL DOWNLOAD</div>
                  <div className="text-sm font-bold text-luminex-accent mt-0.5">
                    {formatBytes(dailyUsage.physical_in_bytes)}
                  </div>
                </div>
                <div className="p-2.5 rounded border border-luminex-border/40 bg-black/40">
                  <div className="text-[10px] text-luminex-textMuted">PHYSICAL UPLOAD</div>
                  <div className="text-sm font-bold text-luminex-accent mt-0.5">
                    {formatBytes(dailyUsage.physical_out_bytes)}
                  </div>
                </div>
                <div className="p-2.5 rounded border border-luminex-border/40 bg-black/40">
                  <div className="text-[10px] text-luminex-textMuted">TUNNEL DOWNLOAD</div>
                  <div className="text-sm font-bold text-luminex-neonOrange mt-0.5">
                    {formatBytes(dailyUsage.tunnel_in_bytes)}
                  </div>
                </div>
                <div className="p-2.5 rounded border border-luminex-border/40 bg-black/40">
                  <div className="text-[10px] text-luminex-textMuted">TUNNEL UPLOAD</div>
                  <div className="text-sm font-bold text-luminex-neonOrange mt-0.5">
                    {formatBytes(dailyUsage.tunnel_out_bytes)}
                  </div>
                </div>
              </div>
            </div>
          )}

          {/* Detected Adapters Table */}
          <div className="p-4 rounded-lg border border-luminex-border bg-luminex-surface/60">
            <h3 className="font-mono text-xs font-bold text-luminex-accent mb-3 tracking-wider">
              DETECTED NETWORK INTERFACES ({snapshot?.adapters.length ?? 0})
            </h3>
            <div className="overflow-x-auto">
              <table className="w-full text-left font-mono text-xs">
                <thead>
                  <tr className="border-b border-luminex-border/50 text-luminex-textMuted text-[11px]">
                    <th className="pb-2">ADAPTER NAME</th>
                    <th className="pb-2">DESCRIPTION</th>
                    <th className="pb-2">CLASSIFICATION</th>
                    <th className="pb-2">STATUS</th>
                    <th className="pb-2 text-right">TOTAL IN</th>
                    <th className="pb-2 text-right">TOTAL OUT</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-luminex-border/20 text-[11px]">
                  {snapshot?.adapters.map((ad) => {
                    const badge = classBadge(ad.adapter_class);
                    return (
                      <tr key={ad.guid} className="hover:bg-luminex-surface/80">
                        <td className="py-2.5 font-bold text-luminex-text">{ad.name}</td>
                        <td className="py-2.5 text-luminex-textMuted truncate max-w-xs">
                          {ad.description}
                        </td>
                        <td className="py-2.5">
                          <span
                            className={`px-2 py-0.5 rounded border text-[10px] font-bold ${badge.color}`}
                          >
                            {badge.label}
                          </span>
                        </td>
                        <td className="py-2.5">
                          <span
                            className={
                              ad.oper_status === 1
                                ? "text-luminex-accent font-bold"
                                : "text-luminex-textMuted"
                            }
                          >
                            {ad.oper_status === 1 ? "UP" : "DOWN"}
                          </span>
                        </td>
                        <td className="py-2.5 text-right text-luminex-text">
                          {formatBytes(ad.in_octets)}
                        </td>
                        <td className="py-2.5 text-right text-luminex-text">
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
