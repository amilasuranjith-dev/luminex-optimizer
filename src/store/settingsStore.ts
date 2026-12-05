import { create } from "zustand";
import type { AppSettings } from "../bindings/AppSettings";

interface SettingsState {
  settings: AppSettings;
  loading: boolean;
  error: string | null;
  loadSettings: () => Promise<void>;
  updateSetting: (key: string, value: string) => Promise<void>;
}

const defaultSettings: AppSettings = {
  theme: "luminex-emerald",
  start_in_tray: false,
  enable_telemetry: true,
  enable_network_radar: true,
  enable_port_hunter: true,
  enable_cleaner: true,
  enable_dev_toolkit: true,
  enable_analytics: true,
  enable_partitioner: false,
  enable_ai_hub: true,
  enable_ai_studio: true,
  enable_daily_hub: true,
  enable_dummy_test: true,
};

export const useSettingsStore = create<SettingsState>((set) => ({
  settings: defaultSettings,
  loading: false,
  error: null,
  loadSettings: async () => {
    set({ loading: true, error: null });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const loaded = await invoke<AppSettings>("get_settings");
        set({ settings: loaded, loading: false });
      } else {
        set({ settings: defaultSettings, loading: false });
      }
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      set({ error: msg, loading: false });
    }
  },
  updateSetting: async (key: string, value: string) => {
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke("update_setting", { key, value });
      }
      set((state) => {
        const updated = { ...state.settings };
        if (key === "theme") updated.theme = value;
        if (key === "start_in_tray") updated.start_in_tray = value === "true";
        if (key === "enable_telemetry") updated.enable_telemetry = value === "true";
        if (key === "enable_network_radar") updated.enable_network_radar = value === "true";
        if (key === "enable_port_hunter") updated.enable_port_hunter = value === "true";
        if (key === "enable_cleaner") updated.enable_cleaner = value === "true";
        if (key === "enable_dev_toolkit") updated.enable_dev_toolkit = value === "true";
        if (key === "enable_analytics") updated.enable_analytics = value === "true";
        if (key === "enable_partitioner") updated.enable_partitioner = value === "true";
        if (key === "enable_ai_hub") updated.enable_ai_hub = value === "true";
        if (key === "enable_ai_studio") updated.enable_ai_studio = value === "true";
        if (key === "enable_daily_hub") updated.enable_daily_hub = value === "true";
        if (key === "enable_dummy_test") updated.enable_dummy_test = value === "true";
        return { settings: updated };
      });
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      set({ error: msg });
    }
  },
}));
