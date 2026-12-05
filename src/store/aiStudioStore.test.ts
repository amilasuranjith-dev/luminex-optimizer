import { beforeEach, afterEach, describe, it, expect, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({
  invoke: invokeMock,
}));

import { useAiStudioStore } from "./aiStudioStore";
import type { AiStudioStatus } from "../bindings/AiStudioStatus";
import type { StudioDraft } from "../bindings/StudioDraft";

const statusFixture: AiStudioStatus = {
  has_gemini_key: true,
  gemini_key_masked: "AIzaS...1234",
  active_claude_label: "KodeKloud #1",
  active_claude_key_masked: "sk-kk...9999",
  config: {
    learning_vault_path: "C:\\Users\\hp\\learning-vault",
    gemini_model: "gemini-2.0-flash",
    projects: [],
    career_hub_root: "E:\\Projects\\PERSONAL\\CAREER-HUB",
  },
};

const draftFixture: StudioDraft = {
  id: 7,
  created_at_ms: 1700000000000,
  language: "Singlish",
  platform: "All",
  hooks: "- hook",
  linkedin: "LinkedIn body",
  social: "Caption body",
  reel: "Reel body",
  claude_model: "claude-haiku-5-5",
};

const initialState = useAiStudioStore.getState();

beforeEach(() => {
  invokeMock.mockReset();
  (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
  useAiStudioStore.setState({ ...initialState, status: null, preview: null, hooks: null, draft: null, drafts: [], stage: "idle", loading: false, saving: false, error: null, lastSave: null });
});

afterEach(() => {
  delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
});

describe("aiStudioStore (S13)", () => {
  it("loads status and history through the status and drafts commands", async () => {
    invokeMock.mockImplementation(async (command: string) => {
      if (command === "get_ai_studio_status") return statusFixture;
      if (command === "list_ai_studio_drafts") return [draftFixture];
      throw new Error(`unexpected ${command}`);
    });
    await useAiStudioStore.getState().loadStatus();
    const state = useAiStudioStore.getState();
    expect(state.status?.gemini_key_masked).toBe("AIzaS...1234");
    expect(state.drafts).toHaveLength(1);
    expect(state.loading).toBe(false);
    expect(state.error).toBeNull();
  });

  it("surfaces an IPC failure as a visible error and stops loading", async () => {
    invokeMock.mockRejectedValue({ code: "MODULE_ERROR_AI_STUDIO", message: "AI Studio module is disabled in Settings" });
    await useAiStudioStore.getState().loadStatus();
    const state = useAiStudioStore.getState();
    expect(state.error).toBe("AI Studio module is disabled in Settings");
    expect(state.loading).toBe(false);
  });

  it("runs Stage 1 then Stage 2 and records the new draft at the head of history", async () => {
    invokeMock.mockImplementation(async (command: string) => {
      if (command === "run_ai_studio_stage1") {
        return { hooks: "- hook", gemini_model: "gemini-2.0-flash", source_count: 3, source_bytes: 1200 };
      }
      if (command === "run_ai_studio_stage2") return draftFixture;
      throw new Error(`unexpected ${command}`);
    });
    await useAiStudioStore.getState().runPipeline([]);
    const state = useAiStudioStore.getState();
    expect(state.stage).toBe("done");
    expect(state.draft?.id).toBe(7);
    expect(state.drafts[0]?.id).toBe(7);
    const stage2Call = invokeMock.mock.calls.find((c) => c[0] === "run_ai_studio_stage2");
    expect(stage2Call?.[1]).toEqual({ input: { hooks: "- hook", language: "Singlish", platform: "All" } });
  });

  it.each([
    ["422", "Claude rejected the request (HTTP 422). For Claude this usually means the key budget is exhausted"],
    ["401", "Gemini rejected the API key (HTTP 401)"],
    ["timeout", "Request timed out after 30s"],
  ])("moves the pipeline to error on a %s fault and keeps the message", async (_label, message) => {
    invokeMock.mockRejectedValue({ code: "MODULE_ERROR_AI_STUDIO", message });
    await useAiStudioStore.getState().runPipeline([]);
    const state = useAiStudioStore.getState();
    expect(state.stage).toBe("error");
    expect(state.error).toBe(message);
    expect(state.draft).toBeNull();
  });

  it("stores the Gemini key and keeps only the masked value in state", async () => {
    invokeMock.mockResolvedValue(statusFixture);
    const ok = await useAiStudioStore.getState().saveGeminiKey("AIzaSyTESTKEY-0000-1234");
    expect(ok).toBe(true);
    const serialized = JSON.stringify(useAiStudioStore.getState());
    expect(serialized).not.toContain("AIzaSyTESTKEY-0000-1234");
    expect(useAiStudioStore.getState().status?.gemini_key_masked).toBe("AIzaS...1234");
  });

  it("reports a missing desktop runtime instead of calling IPC", async () => {
    delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
    await useAiStudioStore.getState().loadStatus();
    expect(invokeMock).not.toHaveBeenCalled();
    expect(useAiStudioStore.getState().error).toMatch(/Desktop Tauri runtime required/);
  });

  it("saves a draft and returns the stored file name", async () => {
    invokeMock.mockResolvedValue({ file_name: "linkedin-1700000000000.md", saved_path: "E:\\x\\posts\\linkedin-1700000000000.md" });
    const ok = await useAiStudioStore.getState().saveDraft("linkedin", "body");
    expect(ok).toBe(true);
    expect(useAiStudioStore.getState().lastSave?.file_name).toBe("linkedin-1700000000000.md");
    expect(useAiStudioStore.getState().saving).toBe(false);
  });
});
