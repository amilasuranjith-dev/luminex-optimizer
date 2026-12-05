import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { DailyFocus } from "../../bindings/DailyFocus";
import type { GoalsResponse } from "../../bindings/GoalsResponse";
import { useDailyHubStore } from "../../store/dailyHubStore";
import { useSettingsStore } from "../../store/settingsStore";

vi.mock("../../components/charts/RadialGaugeMeter", () => ({
  RadialGaugeMeter: () => <div data-testid="vpn-gauge" />,
}));

import { DailyHubView } from "./DailyHubView";

const focusFixture: DailyFocus = {
  text: "",
  missing: true,
  truncated: false,
  rule_of_two_warning: "Add one main work task and one freelance or creative task to your plan.",
};
const goalsFixture: GoalsResponse = {
  goals: [],
  missing: true,
  truncated: false,
};

const initialHubState = useDailyHubStore.getState();
const initialSettingsState = useSettingsStore.getState();

beforeEach(() => {
  useDailyHubStore.setState({
    ...initialHubState,
    status: null,
    focus: focusFixture,
    goals: goalsFixture,
    servers: [],
    loading: false,
    saving: false,
    probingServerId: null,
    error: null,
    load: async () => {},
  });
  useSettingsStore.setState({
    ...initialSettingsState,
    settings: { ...initialSettingsState.settings, enable_daily_hub: true },
    loadSettings: async () => {},
  });
});

describe("DailyHubView (S14)", () => {
  it("shows a clear disabled state and can turn the kill-switch on", () => {
    const updateSetting = vi.fn();
    useSettingsStore.setState((state) => ({
      settings: { ...state.settings, enable_daily_hub: false },
      updateSetting,
    }));
    render(<DailyHubView />);
    expect(screen.getByText("Daily planning is turned off")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Turn on daily planning" }));
    expect(updateSetting).toHaveBeenCalledWith("enable_daily_hub", "true");
  });

  it("shows the loading state", () => {
    useDailyHubStore.setState({ focus: null, loading: true });
    render(<DailyHubView />);
    expect(screen.getByText("Loading your day…")).toBeInTheDocument();
  });

  it("shows empty focus, goals, and VPN profile states", () => {
    render(<DailyHubView />);
    expect(screen.getByText(/Your daily plan has not been created yet/)).toBeInTheDocument();
    expect(screen.getByText("Your goals list has not been created yet.")).toBeInTheDocument();
    expect(screen.getByText("No VPN servers have been saved yet.")).toBeInTheDocument();
  });

  it("shows and dismisses a visible error", () => {
    useDailyHubStore.setState({ error: "SSH quota probe timed out" });
    render(<DailyHubView />);
    expect(screen.getByRole("alert")).toHaveTextContent("SSH quota probe timed out");
    fireEvent.click(screen.getByRole("button", { name: "Dismiss error" }));
    expect(useDailyHubStore.getState().error).toBeNull();
  });
});
