import { create } from "zustand";
import type { DailyFocus } from "../bindings/DailyFocus";
import type { DailyHubStatus } from "../bindings/DailyHubStatus";
import type { GoalsResponse } from "../bindings/GoalsResponse";
import type { VpnServer } from "../bindings/VpnServer";
import type { VpnServerInput } from "../bindings/VpnServerInput";
import { formatIpcError } from "../lib/ipcError";

const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function callIpc<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(command, args);
}

interface DailyHubState {
  status: DailyHubStatus | null;
  focus: DailyFocus | null;
  goals: GoalsResponse | null;
  servers: VpnServer[];
  loading: boolean;
  saving: boolean;
  probingServerId: string | null;
  focusLoaded: boolean;
  focusError: string | null;
  error: string | null;
  clearError: () => void;
  load: () => Promise<void>;
  saveToday: (text: string) => Promise<boolean>;
  toggleGoal: (lineIndex: number, expectedText: string) => Promise<boolean>;
  saveVpnServer: (input: VpnServerInput) => Promise<boolean>;
  probeVpnServer: (serverId: string) => Promise<boolean>;
}

export const useDailyHubStore = create<DailyHubState>((set, get) => ({
  status: null,
  focus: null,
  goals: null,
  servers: [],
  loading: false,
  saving: false,
  probingServerId: null,
  focusLoaded: false,
  focusError: null,
  error: null,

  clearError: () => set({ error: null }),

  load: async () => {
    if (!isTauri()) {
      set({
        error: "Desktop Tauri runtime required for Daily Hub.",
        focusLoaded: false,
        focusError: "Desktop Tauri runtime required for Daily Hub.",
      });
      return;
    }
    set({ loading: true, error: null, focusLoaded: false, focusError: null });
    const errors: string[] = [];
    const request = async <T>(command: string): Promise<T | null> => {
      try {
        return await callIpc<T>(command);
      } catch (error: unknown) {
        errors.push(formatIpcError(error));
        return null;
      }
    };
    const status = await request<DailyHubStatus>("get_daily_hub_status");
    let focusError: string | null = null;
    let focus: DailyFocus | null = null;
    try {
      focus = await callIpc<DailyFocus>("get_daily_focus");
    } catch (error: unknown) {
      focusError = formatIpcError(error);
      errors.push(focusError);
    }
    const goals = await request<GoalsResponse>("get_goals");
    const servers = await request<VpnServer[]>("list_vpn_servers");
    set({
      status,
      focus,
      goals,
      servers: servers ?? [],
      focusLoaded: focus !== null,
      focusError,
      error: errors.length ? errors.join("\n") : null,
      loading: false,
    });
  },

  saveToday: async (text) => {
    if (!get().focusLoaded || get().loading) {
      set({
        error: "Reload Today's plan before saving so no unsaved text is overwritten.",
      });
      return false;
    }
    set({ saving: true, error: null });
    try {
      if (!isTauri()) {
        set({ saving: false, error: "Desktop Tauri runtime required to save TODAY.md." });
        return false;
      }
      const focus = await callIpc<DailyFocus>("save_today", { text });
      set({ focus, saving: false, focusLoaded: true, focusError: null });
      return true;
    } catch (error: unknown) {
      set({ saving: false, error: formatIpcError(error) });
      return false;
    }
  },

  toggleGoal: async (lineIndex, expectedText) => {
    set({ error: null });
    try {
      if (!isTauri()) {
        set({ error: "Desktop Tauri runtime required to update GOALS.md." });
        return false;
      }
      const goals = await callIpc<GoalsResponse>("toggle_goal", { lineIndex, expectedText });
      set({ goals });
      return true;
    } catch (error: unknown) {
      set({ error: formatIpcError(error) });
      return false;
    }
  },

  saveVpnServer: async (input) => {
    set({ error: null });
    try {
      if (!isTauri()) {
        set({ error: "Desktop Tauri runtime required to save VPN profiles." });
        return false;
      }
      const server = await callIpc<VpnServer>("save_vpn_server", { input });
      set((state) => ({
        servers: state.servers.map((item) => (item.id === server.id ? server : item)),
      }));
      return true;
    } catch (error: unknown) {
      set({ error: formatIpcError(error) });
      return false;
    }
  },

  probeVpnServer: async (serverId) => {
    set({ probingServerId: serverId, error: null });
    try {
      if (!isTauri()) {
        set({
          probingServerId: null,
          error: "Desktop Tauri runtime required to probe VPN quota.",
        });
        return false;
      }
      const server = await callIpc<VpnServer>("probe_vpn_server", { serverId });
      set((state) => ({
        servers: state.servers.map((item) => (item.id === server.id ? server : item)),
        probingServerId: null,
      }));
      return true;
    } catch (error: unknown) {
      set({ probingServerId: null, error: formatIpcError(error) });
      return false;
    }
  },
}));
