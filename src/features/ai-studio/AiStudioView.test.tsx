import { beforeEach, describe, it, expect, vi } from "vitest";
import { act, render, screen, fireEvent } from "@testing-library/react";

const invokeMock = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({
  invoke: invokeMock,
}));

import { AiStudioView } from "./AiStudioView";
import { useAiStudioStore } from "../../store/aiStudioStore";
import { useSettingsStore } from "../../store/settingsStore";
import type { AiStudioStatus } from "../../bindings/AiStudioStatus";
import type { StudioDraft } from "../../bindings/StudioDraft";

const statusFixture: AiStudioStatus = {
  has_gemini_key: true,
  gemini_key_masked: "AIzaS...1234",
  active_claude_label: "KodeKloud #1",
  active_claude_key_masked: "sk-kk...9999",
  config: {
    learning_vault_path: "C:\\Users\\example\\learning-vault",
    gemini_model: "gemini-3.6-flash",
    projects: [],
    career_hub_root: "D:\\Workspace\\career-hub",
  },
};

const draftFixture: StudioDraft = {
  id: 1,
  created_at_ms: 1700000000000,
  language: "English",
  platform: "All",
  hooks: "- hook",
  linkedin: "LinkedIn draft text here",
  social: "Caption text here",
  reel: "Reel script here",
  claude_model: "claude-haiku-5-5",
};

const initialStore = useAiStudioStore.getState();

beforeEach(() => {
  invokeMock.mockReset();
  // Keep the view from calling IPC on mount; the store is driven directly by each test.
  useAiStudioStore.setState({
    ...initialStore,
    loadStatus: async () => {},
    status: statusFixture,
    preview: null,
    hooks: null,
    draft: null,
    drafts: [],
    stage: "idle",
    loading: false,
    saving: false,
    error: null,
    lastSave: null,
  });
  useSettingsStore.setState((s) => ({ settings: { ...s.settings, enable_ai_studio: true } }));
});

describe("AiStudioView (S13)", () => {
  it("shows the disabled state and an enable action when the kill-switch is off", () => {
    useSettingsStore.setState((s) => ({ settings: { ...s.settings, enable_ai_studio: false } }));
    render(<AiStudioView />);
    expect(screen.getByText(/AI writing tools are turned off/i)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Turn on AI writing/i })).toBeInTheDocument();
  });

  it("shows a loading state while status is being fetched", () => {
    useAiStudioStore.setState({ status: null, loading: true });
    render(<AiStudioView />);
    expect(screen.getByText(/Loading writing tools/i)).toBeInTheDocument();
  });

  it("shows empty states for context and drafts before anything is generated", () => {
    render(<AiStudioView />);
    expect(screen.getByText(/Nothing collected yet/i)).toBeInTheDocument();
    expect(screen.getByText(/No drafts yet/i)).toBeInTheDocument();
    expect(screen.getByText(/No saved drafts yet/i)).toBeInTheDocument();
  });

  it("shows an error banner that can be dismissed", () => {
    useAiStudioStore.setState({ error: "Claude rejected the request (HTTP 422)." });
    render(<AiStudioView />);
    expect(screen.getByRole("alert")).toHaveTextContent("HTTP 422");
    fireEvent.click(screen.getByRole("button", { name: /Dismiss error/i }));
    expect(useAiStudioStore.getState().error).toBeNull();
  });

  it("renders generated drafts, switches platform tabs, and never shows the API key", () => {
    useAiStudioStore.setState({ draft: draftFixture, drafts: [draftFixture], stage: "done" });
    render(<AiStudioView />);
    const draftBox = screen.getByLabelText("Draft text") as HTMLTextAreaElement;
    expect(draftBox.value).toBe("LinkedIn draft text here");
    fireEvent.click(screen.getByRole("tab", { name: /Reel/i }));
    expect((screen.getByLabelText("Draft text") as HTMLTextAreaElement).value).toBe("Reel script here");
    expect(document.body.textContent).not.toContain("sk-kk-secret-9999");
    expect(screen.getByText(/AIzaS\.\.\.1234/)).toBeInTheDocument();
  });

  it("disables pipeline actions while a run is in progress", () => {
    useAiStudioStore.setState({ stage: "compressing" });
    render(<AiStudioView />);
    expect(screen.getByRole("button", { name: /Creating drafts/i })).toBeDisabled();
    expect(screen.getByRole("button", { name: /Preview what will be used/i })).toBeDisabled();
  });

  it("preserves unsaved folder edits when status refreshes after saving Gemini key (A-28)", () => {
    const { rerender } = render(<AiStudioView />);
    const vaultInput = screen.getByLabelText(/Learning notes folder/i) as HTMLInputElement;
    fireEvent.change(vaultInput, { target: { value: "D:\\Unsaved\\Vault" } });
    expect(vaultInput.value).toBe("D:\\Unsaved\\Vault");

    // Simulate status update triggered by saving a Gemini key
    act(() => {
      useAiStudioStore.setState({
        status: {
          ...statusFixture,
          gemini_key_masked: "AIzaS...9999",
        },
      });
    });
    rerender(<AiStudioView />);
    expect((screen.getByLabelText(/Learning notes folder/i) as HTMLInputElement).value).toBe(
      "D:\\Unsaved\\Vault"
    );
  });
});
