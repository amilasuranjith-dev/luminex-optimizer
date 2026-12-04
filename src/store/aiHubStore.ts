import { create } from "zustand";
import type { ClaudeKeyInput } from "../bindings/ClaudeKeyInput";
import type { ClaudeKeyProfile } from "../bindings/ClaudeKeyProfile";
import type { ClaudeQuotaProbeResult } from "../bindings/ClaudeQuotaProbeResult";
import type { ClaudeSwitchResult } from "../bindings/ClaudeSwitchResult";

const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const formatIpcError = (err: unknown): string => {
  if (typeof err === "object" && err !== null && "message" in err) {
    return String((err as { message: unknown }).message);
  }
  return err instanceof Error ? err.message : String(err);
};

interface AiHubState {
  keys: ClaudeKeyProfile[];
  loading: boolean;
  probingKeyId: string | null;
  probingAll: boolean;
  switchingKeyId: string | null;
  error: string | null;
  lastSwitch: ClaudeSwitchResult | null;
  lastProbe: ClaudeQuotaProbeResult | null;
  loadKeys: () => Promise<void>;
  upsertKey: (input: ClaudeKeyInput) => Promise<boolean>;
  deleteKey: (keyId: string) => Promise<boolean>;
  probeKey: (keyId: string) => Promise<ClaudeQuotaProbeResult | null>;
  probeAllKeys: () => Promise<void>;
  activateKey: (keyId: string) => Promise<ClaudeSwitchResult | null>;
  autoSwitchHealthiest: () => Promise<ClaudeSwitchResult | null>;
  clearError: () => void;
}

export const useAiHubStore = create<AiHubState>((set, get) => ({
  keys: [],
  loading: false,
  probingKeyId: null,
  probingAll: false,
  switchingKeyId: null,
  error: null,
  lastSwitch: null,
  lastProbe: null,

  clearError: () => set({ error: null }),

  loadKeys: async () => {
    set({ loading: true, error: null });
    try {
      if (!isTauri()) {
        set({ loading: false });
        return;
      }
      const { invoke } = await import("@tauri-apps/api/core");
      const list = await invoke<ClaudeKeyProfile[]>("list_claude_keys");
      set({ keys: list, loading: false });
    } catch (e: unknown) {
      set({ error: formatIpcError(e), loading: false });
    }
  },

  upsertKey: async (input: ClaudeKeyInput) => {
    set({ error: null });
    try {
      if (!isTauri()) {
        set({ error: "Desktop Tauri runtime required to persist API keys." });
        return false;
      }
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke<ClaudeKeyProfile>("upsert_claude_key", { input });
      await get().loadKeys();
      return true;
    } catch (e: unknown) {
      set({ error: formatIpcError(e) });
      return false;
    }
  },

  deleteKey: async (keyId: string) => {
    set({ error: null });
    try {
      if (!isTauri()) {
        return false;
      }
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke<boolean>("delete_claude_key", { keyId });
      await get().loadKeys();
      return true;
    } catch (e: unknown) {
      set({ error: formatIpcError(e) });
      return false;
    }
  },

  probeKey: async (keyId: string) => {
    set({ probingKeyId: keyId, error: null });
    try {
      if (!isTauri()) {
        set({ probingKeyId: null, error: "Desktop Tauri runtime required for live quota probe." });
        return null;
      }
      const { invoke } = await import("@tauri-apps/api/core");
      const res = await invoke<ClaudeQuotaProbeResult>("check_api_key_quota", { keyId });
      set({ lastProbe: res, probingKeyId: null });
      await get().loadKeys();
      return res;
    } catch (e: unknown) {
      set({ error: formatIpcError(e), probingKeyId: null });
      return null;
    }
  },

  probeAllKeys: async () => {
    const currentKeys = get().keys;
    if (currentKeys.length === 0) return;
    set({ probingAll: true, error: null });
    for (const k of currentKeys) {
      await get().probeKey(k.id);
    }
    set({ probingAll: false });
  },

  activateKey: async (keyId: string) => {
    set({ switchingKeyId: keyId, error: null });
    try {
      if (!isTauri()) {
        set({ switchingKeyId: null, error: "Desktop Tauri runtime required to switch Claude settings.json." });
        return null;
      }
      const { invoke } = await import("@tauri-apps/api/core");
      const res = await invoke<ClaudeSwitchResult>("activate_claude_key", { keyId });
      set({ lastSwitch: res, switchingKeyId: null });
      await get().loadKeys();
      return res;
    } catch (e: unknown) {
      set({ error: formatIpcError(e), switchingKeyId: null });
      return null;
    }
  },

  autoSwitchHealthiest: async () => {
    set({ switchingKeyId: "__auto__", error: null });
    try {
      if (!isTauri()) {
        set({ switchingKeyId: null, error: "Desktop Tauri runtime required for auto-switch." });
        return null;
      }
      const { invoke } = await import("@tauri-apps/api/core");
      const res = await invoke<ClaudeSwitchResult>("auto_switch_healthiest_claude_key");
      set({ lastSwitch: res, switchingKeyId: null });
      await get().loadKeys();
      return res;
    } catch (e: unknown) {
      set({ error: formatIpcError(e), switchingKeyId: null });
      return null;
    }
  },
}));
