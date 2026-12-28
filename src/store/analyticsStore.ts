import { create } from "zustand";
import type { AnalyticsSummary } from "../bindings/AnalyticsSummary";
import type { NetworkTrendPoint } from "../bindings/NetworkTrendPoint";
import type { CleanerTrendPoint } from "../bindings/CleanerTrendPoint";
import type { SystemTrendPoint } from "../bindings/SystemTrendPoint";
import type { PruneResult } from "../bindings/PruneResult";
import { formatIpcError } from "../lib/ipcError";

interface AnalyticsState {
  summary: AnalyticsSummary | null;
  networkTrends: NetworkTrendPoint[];
  cleanerTrends: CleanerTrendPoint[];
  systemTrends: SystemTrendPoint[];
  timeRangeDays: number;
  isLoading: boolean;
  error: string | null;

  isPruning: boolean;
  pruneResult: PruneResult | null;
  pruneSuccessMessage: string | null;

  exporting: boolean;
  exportedContent: string | null;
  exportFormat: "json" | "csv";

  fetchAnalytics: (days?: number) => Promise<void>;
  setTimeRange: (days: number) => void;
  pruneRetention: (
    networkDays: number,
    cleanerDays: number,
    telemetryDays: number
  ) => Promise<boolean>;
  exportData: (format: "json" | "csv") => Promise<string | null>;
  clearPruneResult: () => void;
  clearExportedContent: () => void;
}

const MOCK_SUMMARY: AnalyticsSummary = {
  total_physical_bytes: 8589934592, // 8 GB
  total_tunnel_bytes: 6442450944, // 6 GB
  tunnel_overhead_ratio: 0.75,
  total_cleaned_bytes: 34359738368, // 32 GB
  total_clean_runs: 14,
  avg_cpu_percent: 18.4,
  avg_ram_percent: 54.2,
  avg_gpu_percent: 12.0,
  db_size_bytes: 2097152, // 2 MB
  total_network_days: 7,
};

const MOCK_NETWORK_TRENDS: NetworkTrendPoint[] = [
  { date: "2026-10-04", physical_rx: 1073741824, physical_tx: 268435456, tunnel_rx: 805306368, tunnel_tx: 201326592 },
  { date: "2026-10-05", physical_rx: 1342177280, physical_tx: 322122547, tunnel_rx: 1073741824, tunnel_tx: 268435456 },
  { date: "2026-10-06", physical_rx: 805306368, physical_tx: 161061273, tunnel_rx: 536870912, tunnel_tx: 134217728 },
  { date: "2026-10-07", physical_rx: 1610612736, physical_tx: 402653184, tunnel_rx: 1342177280, tunnel_tx: 322122547 },
  { date: "2026-10-08", physical_rx: 1207959552, physical_tx: 295279001, tunnel_rx: 939524096, tunnel_tx: 241591910 },
  { date: "2026-10-09", physical_rx: 1476395008, physical_tx: 348966092, tunnel_rx: 1181116006, tunnel_tx: 295279001 },
  { date: "2026-10-10", physical_rx: 1073741824, physical_tx: 241591910, tunnel_rx: 563714457, tunnel_tx: 187904819 },
];

const MOCK_CLEANER_TRENDS: CleanerTrendPoint[] = [
  { date: "2026-10-05", bytes_freed: 5368709120, run_count: 2, top_category: "DevCaches" },
  { date: "2026-10-07", bytes_freed: 12884901888, run_count: 4, top_category: "SystemJunk" },
  { date: "2026-10-09", bytes_freed: 8589934592, run_count: 3, top_category: "BrowserCaches" },
  { date: "2026-10-10", bytes_freed: 7516192768, run_count: 5, top_category: "DevCaches" },
];

const MOCK_SYSTEM_TRENDS: SystemTrendPoint[] = [
  { timestamp_ms: Date.now() - 3600000 * 6, cpu_percent: 14.2, ram_percent: 51.0, gpu_percent: 8.5 },
  { timestamp_ms: Date.now() - 3600000 * 5, cpu_percent: 22.8, ram_percent: 53.4, gpu_percent: 15.0 },
  { timestamp_ms: Date.now() - 3600000 * 4, cpu_percent: 35.1, ram_percent: 58.2, gpu_percent: 28.4 },
  { timestamp_ms: Date.now() - 3600000 * 3, cpu_percent: 18.9, ram_percent: 55.6, gpu_percent: 10.2 },
  { timestamp_ms: Date.now() - 3600000 * 2, cpu_percent: 12.4, ram_percent: 52.8, gpu_percent: 6.0 },
  { timestamp_ms: Date.now() - 3600000 * 1, cpu_percent: 16.5, ram_percent: 54.0, gpu_percent: 11.8 },
];

export const useAnalyticsStore = create<AnalyticsState>((set, get) => ({
  summary: null,
  networkTrends: [],
  cleanerTrends: [],
  systemTrends: [],
  timeRangeDays: 7,
  isLoading: false,
  error: null,

  isPruning: false,
  pruneResult: null,
  pruneSuccessMessage: null,

  exporting: false,
  exportedContent: null,
  exportFormat: "json",

  setTimeRange: (days: number) => {
    set({ timeRangeDays: days });
    void get().fetchAnalytics(days);
  },

  fetchAnalytics: async (days?: number) => {
    const range = days ?? get().timeRangeDays;
    set({ isLoading: true, error: null });

    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const [sum, net, clean, sys] = await Promise.all([
          invoke<AnalyticsSummary>("get_analytics_summary"),
          invoke<NetworkTrendPoint[]>("get_network_trends", { days: range }),
          invoke<CleanerTrendPoint[]>("get_cleaner_trends", { days: range }),
          invoke<SystemTrendPoint[]>("get_system_trends", { limit: 60 }),
        ]);

        set({
          summary: sum,
          networkTrends: net,
          cleanerTrends: clean,
          systemTrends: sys,
          isLoading: false,
        });
      } else if (import.meta.env.DEV) {
        // Fallback mock data for dev/test only (A-34)
        set({
          summary: MOCK_SUMMARY,
          networkTrends: MOCK_NETWORK_TRENDS,
          cleanerTrends: MOCK_CLEANER_TRENDS,
          systemTrends: MOCK_SYSTEM_TRENDS,
          isLoading: false,
        });
      } else {
        set({ isLoading: false });
      }
    } catch (err) {
      set({
        isLoading: false,
        error: formatIpcError(err),
      });
    }
  },

  pruneRetention: async (networkDays, cleanerDays, telemetryDays) => {
    set({ isPruning: true, error: null, pruneSuccessMessage: null });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const result = await invoke<PruneResult>("prune_analytics", {
          networkDays,
          cleanerDays,
          telemetryDays,
        });
        set({
          isPruning: false,
          pruneResult: result,
          pruneSuccessMessage: `Pruned ${result.network_rows_deleted} network records, ${result.cleaner_rows_deleted} audit records, and ${result.telemetry_rows_deleted} telemetry samples. SQLite file optimized.`,
        });
      } else if (import.meta.env.DEV) {
        const mockResult: PruneResult = {
          network_rows_deleted: 12,
          cleaner_rows_deleted: 45,
          telemetry_rows_deleted: 320,
          db_size_before_bytes: 4194304,
          db_size_after_bytes: 2097152,
        };
        set({
          isPruning: false,
          pruneResult: mockResult,
          pruneSuccessMessage: "Simulated prune: 377 rows deleted and SQLite vacuumed.",
        });
      } else {
        set({ isPruning: false });
        return false;
      }
      // Refresh summary
      await get().fetchAnalytics();
      return true;
    } catch (err) {
      set({
        isPruning: false,
        error: formatIpcError(err),
      });
      return false;
    }
  },

  exportData: async (format: "json" | "csv") => {
    set({ exporting: true, error: null, exportFormat: format });
    try {
      let content = "";
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        content = await invoke<string>("export_analytics", { format });
      } else if (import.meta.env.DEV) {
        if (format === "csv") {
          content = "date,physical_rx_bytes,physical_tx_bytes,tunnel_rx_bytes,tunnel_tx_bytes\r\n2026-10-10,1073741824,241591910,563714457,187904819\r\n";
        } else {
          content = JSON.stringify(
            {
              summary: get().summary ?? MOCK_SUMMARY,
              network_trends: get().networkTrends,
              cleaner_trends: get().cleanerTrends,
            },
            null,
            2
          );
        }
      } else {
        set({ exporting: false });
        return null;
      }
      set({ exporting: false, exportedContent: content });
      return content;
    } catch (err) {
      set({
        exporting: false,
        error: formatIpcError(err),
      });
      return null;
    }
  },

  clearPruneResult: () => set({ pruneResult: null, pruneSuccessMessage: null }),
  clearExportedContent: () => set({ exportedContent: null }),
}));
