import { create } from "zustand";
import type { TelemetrySnapshot } from "../bindings/TelemetrySnapshot";
import { formatIpcError } from "../lib/ipcError";

interface TelemetryState {
  snapshot: TelemetrySnapshot | null;
  history: TelemetrySnapshot[];
  loading: boolean;
  error: string | null;
  fetchSnapshot: () => Promise<void>;
  fetchHistory: () => Promise<void>;
}

export const useTelemetryStore = create<TelemetryState>((set) => ({
  snapshot: null,
  history: [],
  loading: true,
  error: null,

  fetchSnapshot: async () => {
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const snap = await invoke<TelemetrySnapshot | null>("get_telemetry_snapshot");
        if (snap) {
          set((state) => ({
            snapshot: snap,
            history: [...state.history.slice(-59), snap],
            loading: false,
            error: null,
          }));
        }
      } else if (import.meta.env.DEV) {
        // Fallback for Vitest and browser previews only (A-34)
        const fallback: TelemetrySnapshot = {
          cpu_memory: {
            cpu_usage_pct: 22.4,
            ram_used_bytes: 8.5 * 1024 * 1024 * 1024,
            ram_total_bytes: 32 * 1024 * 1024 * 1024,
            ram_usage_pct: 26.5,
          },
          gpu: {
            engine_usage_pct: 14.2,
            memory_used_bytes: 2.1 * 1024 * 1024 * 1024,
            memory_total_bytes: 8 * 1024 * 1024 * 1024,
            vendor: "NVIDIA RTX 4080 (Simulation)",
            source: "NVML",
          },
          thermals: {
            cpu_temp_celsius: 48.0,
            cpu_temp_label: "ACPI zone (approximate)",
            gpu_temp_celsius: 52.0,
            gpu_temp_label: "NVML Die",
          },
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
        const hist = await invoke<TelemetrySnapshot[]>("get_telemetry_history");
        set({ history: hist });
      }
    } catch {
      // Ignored in test fallback
    }
  },
}));
