import { create } from "zustand";
import type { NetworkSnapshot } from "../bindings/NetworkSnapshot";
import type { DailyNetworkUsage } from "../bindings/DailyNetworkUsage";
import { formatIpcError } from "../lib/ipcError";

interface NetworkState {
  snapshot: NetworkSnapshot | null;
  history: NetworkSnapshot[];
  dailyUsage: DailyNetworkUsage | null;
  loading: boolean;
  error: string | null;
  fetchSnapshot: () => Promise<void>;
  fetchHistory: () => Promise<void>;
  fetchDailyUsage: () => Promise<void>;
}

const localDateIso = (): string => {
  const now = new Date();
  const y = now.getFullYear();
  const m = String(now.getMonth() + 1).padStart(2, "0");
  const d = String(now.getDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
};

export const useNetworkStore = create<NetworkState>((set) => ({
  snapshot: null,
  history: [],
  dailyUsage: null,
  loading: true,
  error: null,

  fetchSnapshot: async () => {
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const snap = await invoke<NetworkSnapshot | null>("get_network_snapshot");
        if (snap) {
          set((state) => ({
            snapshot: snap,
            history: [...state.history.slice(-59), snap],
            loading: false,
            error: null,
          }));
        }
      } else if (import.meta.env.DEV) {
        // Fallback for Vitest and browser dev only (A-34)
        const fallback: NetworkSnapshot = {
          physical_speed: {
            down_bytes_sec: 4_250_000, // 4.25 MB/s
            up_bytes_sec: 850_000,     // 850 KB/s
          },
          tunnel_speed: {
            down_bytes_sec: 4_200_000, // 4.20 MB/s (VPN tunnel)
            up_bytes_sec: 830_000,
          },
          adapters: [
            {
              guid: "{1111-2222-3333}",
              name: "Wi-Fi",
              description: "Intel Wi-Fi 6 AX201",
              adapter_class: "Physical",
              if_type: 71,
              oper_status: 1,
              in_octets: 15_420_000_000,
              out_octets: 3_120_000_000,
              speed_bps: 866_000_000,
            },
            {
              guid: "{4444-5555-6666}",
              name: "NetMod-VPN",
              description: "Wintun Userspace Tunnel",
              adapter_class: "VpnTunnel",
              if_type: 53,
              oper_status: 1,
              in_octets: 14_800_000_000,
              out_octets: 2_950_000_000,
              speed_bps: 100_000_000,
            },
          ],
          timestamp_ms: Date.now(),
        };
        set((state) => ({
          snapshot: fallback,
          history: [...state.history.slice(-59), fallback],
          loading: false,
          error: null,
        }));
      } else {
        set({ loading: false });
      }
    } catch (err) {
      set({ error: formatIpcError(err), loading: false });
    }
  },

  fetchHistory: async () => {
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const hist = await invoke<NetworkSnapshot[]>("get_network_history");
        set({ history: hist });
      }
    } catch {
      // Ignored
    }
  },

  fetchDailyUsage: async () => {
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const today = localDateIso();
        const usage = await invoke<DailyNetworkUsage | null>("get_daily_network_usage", {
          date: today,
        });
        set({ dailyUsage: usage });
      } else if (import.meta.env.DEV) {
        const today = localDateIso();
        set({
          dailyUsage: {
            date: today,
            physical_in_bytes: 8_450_000_000,
            physical_out_bytes: 1_220_000_000,
            tunnel_in_bytes: 7_980_000_000,
            tunnel_out_bytes: 1_180_000_000,
            last_updated_ms: Date.now(),
          },
        });
      }
    } catch {
      // Ignored
    }
  },
}));
