import { beforeEach, describe, it, expect, vi } from "vitest";
import { act, render, screen, fireEvent } from "@testing-library/react";
import { AiHubView } from "./AiHubView";
import { useAiHubStore } from "../../store/aiHubStore";
import { useSettingsStore } from "../../store/settingsStore";

beforeEach(() => {
  useSettingsStore.setState((s) => ({
    settings: { ...s.settings, enable_ai_hub: true },
  }));
  useAiHubStore.setState({
    keys: [],
    loading: false,
    probingKeyId: null,
    probingAll: false,
    switchingKeyId: null,
    error: null,
    lastSwitch: null,
    lastProbe: null,
  });
});

describe("AiHubView (S12)", () => {
  it("shows kill-switch disabled state when enable_ai_hub is false", () => {
    useSettingsStore.setState((s) => ({
      settings: { ...s.settings, enable_ai_hub: false },
    }));
    render(<AiHubView />);
    expect(screen.getByText(/Claude account keys are turned off/i)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Turn on AI keys/i })).toBeInTheDocument();
  });

  it("renders masked key cards, active badge, and quota metrics", () => {
    useAiHubStore.setState({
      keys: [
        {
          id: "kk-1",
          label: "KodeKloud #1",
          account_email: "dev1@gmail.com",
          base_url: "https://api.ai.kodekloud.com",
          api_key_masked: "sk-kk...9999",
          default_model: "claude-haiku-5-5",
          budget_usd: 0.5,
          last_spend_usd: 0.1,
          last_remaining_pct: 80,
          est_tokens_left: 1_040_000,
          last_status: "Healthy",
          last_checked_ms: 1700000000000,
          is_active: true,
        },
      ],
    });

    render(<AiHubView />);
    expect(screen.getAllByText("KodeKloud #1").length).toBeGreaterThan(0);
    expect(screen.getByText("dev1@gmail.com")).toBeInTheDocument();
    expect(screen.getByText("sk-kk...9999")).toBeInTheDocument();
    expect(screen.getByText("IN USE")).toBeInTheDocument();
    expect(screen.getByText("80%")).toBeInTheDocument();
  });

  it("displays error banner and allows dismissing it", () => {
    render(<AiHubView />);
    act(() => {
      useAiHubStore.setState({
        error: "422 ExceededBudget — all keys exhausted",
      });
    });

    expect(screen.getByText(/422 ExceededBudget/i)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Dismiss error/i }));
    expect(screen.queryByText(/422 ExceededBudget/i)).not.toBeInTheDocument();
  });

  it("requires confirmation dialog before deleting an API key (A-27)", () => {
    const deleteSpy = vi.fn().mockResolvedValue(true);
    useAiHubStore.setState({
      deleteKey: deleteSpy,
      keys: [
        {
          id: "kk-del",
          label: "KodeKloud #2",
          account_email: "dev2@example.com",
          base_url: "https://api.ai.kodekloud.com",
          api_key_masked: "sk-kk...2222",
          default_model: "claude-haiku-5-5",
          budget_usd: 0.5,
          last_spend_usd: null,
          last_remaining_pct: null,
          est_tokens_left: null,
          last_status: "Unknown",
          last_checked_ms: null,
          is_active: false,
        },
      ],
    });

    render(<AiHubView />);
    fireEvent.click(screen.getByRole("button", { name: /Delete KodeKloud #2/i }));
    expect(deleteSpy).not.toHaveBeenCalled();
    expect(screen.getByRole("dialog", { name: /Delete Claude account key/i })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Confirm delete/i }));
    expect(deleteSpy).toHaveBeenCalledWith("kk-del");
  });
});
