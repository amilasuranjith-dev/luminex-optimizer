import { create } from "zustand";
import type { AiStudioConfig } from "../bindings/AiStudioConfig";
import type { AiStudioStatus } from "../bindings/AiStudioStatus";
import type { CompressedHooks } from "../bindings/CompressedHooks";
import type { ContextPreview } from "../bindings/ContextPreview";
import type { SaveDraftResult } from "../bindings/SaveDraftResult";
import type { StudioDraft } from "../bindings/StudioDraft";

export type StudioLanguage = "English" | "Singlish";
export type StudioPlatform = "All" | "LinkedIn" | "Social" | "Reel";
export type PipelineStage =
  | "idle"
  | "harvesting"
  | "compressing"
  | "drafting"
  | "done"
  | "error";

const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const formatIpcError = (err: unknown): string => {
  if (typeof err === "object" && err !== null && "message" in err) {
    return String((err as { message: unknown }).message);
  }
  return err instanceof Error ? err.message : String(err);
};

async function callIpc<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(command, args);
}

interface AiStudioState {
  status: AiStudioStatus | null;
  preview: ContextPreview | null;
  hooks: CompressedHooks | null;
  draft: StudioDraft | null;
  drafts: StudioDraft[];
  language: StudioLanguage;
  platform: StudioPlatform;
  stage: PipelineStage;
  loading: boolean;
  saving: boolean;
  error: string | null;
  lastSave: SaveDraftResult | null;
  clearError: () => void;
  setLanguage: (language: StudioLanguage) => void;
  setPlatform: (platform: StudioPlatform) => void;
  loadStatus: () => Promise<void>;
  saveConfig: (config: AiStudioConfig) => Promise<boolean>;
  saveGeminiKey: (apiKey: string) => Promise<boolean>;
  previewContext: (projects: string[]) => Promise<void>;
  runPipeline: (projects: string[]) => Promise<void>;
  saveDraft: (fileStem: string, content: string) => Promise<boolean>;
}

export const useAiStudioStore = create<AiStudioState>((set, get) => ({
  status: null,
  preview: null,
  hooks: null,
  draft: null,
  drafts: [],
  language: "Singlish",
  platform: "All",
  stage: "idle",
  loading: false,
  saving: false,
  error: null,
  lastSave: null,

  clearError: () => set({ error: null }),
  setLanguage: (language) => set({ language }),
  setPlatform: (platform) => set({ platform }),

  loadStatus: async () => {
    if (!isTauri()) {
      set({ error: "Desktop Tauri runtime required for AI Studio." });
      return;
    }
    set({ loading: true, error: null });
    try {
      // Sequential on purpose: concurrent dynamic imports of the IPC module race under test runners.
      const status = await callIpc<AiStudioStatus>("get_ai_studio_status");
      const drafts = await callIpc<StudioDraft[]>("list_ai_studio_drafts");
      set({ status, drafts, loading: false });
    } catch (e: unknown) {
      set({ error: formatIpcError(e), loading: false });
    }
  },

  saveConfig: async (config: AiStudioConfig) => {
    set({ error: null });
    try {
      if (!isTauri()) {
        set({ error: "Desktop Tauri runtime required to save settings." });
        return false;
      }
      await callIpc<AiStudioConfig>("save_ai_studio_config", { input: config });
      await get().loadStatus();
      return get().error === null;
    } catch (e: unknown) {
      set({ error: formatIpcError(e) });
      return false;
    }
  },

  saveGeminiKey: async (apiKey: string) => {
    set({ error: null });
    try {
      if (!isTauri()) {
        set({ error: "Desktop Tauri runtime required to store API keys." });
        return false;
      }
      const status = await callIpc<AiStudioStatus>("save_gemini_key", {
        input: { api_key: apiKey },
      });
      set({ status });
      return true;
    } catch (e: unknown) {
      set({ error: formatIpcError(e) });
      return false;
    }
  },

  previewContext: async (projects: string[]) => {
    set({ stage: "harvesting", error: null });
    try {
      if (!isTauri()) {
        set({ stage: "error", error: "Desktop Tauri runtime required for AI Studio." });
        return;
      }
      const preview = await callIpc<ContextPreview>("preview_ai_studio_context", { projects });
      set({ preview, stage: "idle" });
    } catch (e: unknown) {
      set({ stage: "error", error: formatIpcError(e) });
    }
  },

  runPipeline: async (projects: string[]) => {
    const { language, platform } = get();
    set({ stage: "compressing", error: null, hooks: null, draft: null, lastSave: null });
    try {
      if (!isTauri()) {
        set({ stage: "error", error: "Desktop Tauri runtime required for AI Studio." });
        return;
      }
      const hooks = await callIpc<CompressedHooks>("run_ai_studio_stage1", { projects });
      set({ hooks, stage: "drafting" });
      const draft = await callIpc<StudioDraft>("run_ai_studio_stage2", {
        input: { hooks: hooks.hooks, language, platform },
      });
      set((state) => ({
        draft,
        drafts: [draft, ...state.drafts.filter((d) => d.id !== draft.id)].slice(0, 50),
        stage: "done",
      }));
    } catch (e: unknown) {
      set({ stage: "error", error: formatIpcError(e) });
    }
  },

  saveDraft: async (fileStem: string, content: string) => {
    set({ saving: true, error: null });
    try {
      if (!isTauri()) {
        set({ saving: false, error: "Desktop Tauri runtime required to save drafts." });
        return false;
      }
      const lastSave = await callIpc<SaveDraftResult>("save_ai_studio_draft", {
        input: { file_stem: fileStem, content },
      });
      set({ lastSave, saving: false });
      return true;
    } catch (e: unknown) {
      set({ saving: false, error: formatIpcError(e) });
      return false;
    }
  },
}));
