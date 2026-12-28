import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({
  invoke: invokeMock,
}));

import { useDailyHubStore } from "./dailyHubStore";
import type { DailyFocus } from "../bindings/DailyFocus";
import type { DailyHubStatus } from "../bindings/DailyHubStatus";
import type { GoalsResponse } from "../bindings/GoalsResponse";
import type { VpnServer } from "../bindings/VpnServer";

const statusFixture: DailyHubStatus = {
  career_hub_root: "E:\\Projects\\PERSONAL\\CAREER-HUB",
  enabled: true,
};
const focusFixture: DailyFocus = {
  text: "Coding focus\nBranding action",
  missing: false,
  truncated: false,
  rule_of_two_warning: null,
};
const goalsFixture: GoalsResponse = {
  goals: [{ line_index: 2, text: "Ship the feature", checked: false }],
  missing: false,
  truncated: false,
};
const serverFixture: VpnServer = {
  id: "azure-pune",
  label: "Azure Pune",
  host: "20.207.197.107",
  port: 22,
  ssh_user: "",
  monthly_cap_gb: 95,
  last_used_gb: null,
  last_checked_ms: null,
  last_error: null,
};

const initialState = useDailyHubStore.getState();

beforeEach(() => {
  invokeMock.mockReset();
  (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
  useDailyHubStore.setState({
    ...initialState,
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
  });
});

afterEach(() => {
  delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
});

describe("dailyHubStore (S14)", () => {
  it("loads the hub's focus, goals, and VPN profiles through the named IPC commands", async () => {
    invokeMock.mockImplementation(async (command: string) => {
      if (command === "get_daily_hub_status") return statusFixture;
      if (command === "get_daily_focus") return focusFixture;
      if (command === "get_goals") return goalsFixture;
      if (command === "list_vpn_servers") return [serverFixture];
      throw new Error(`unexpected command ${command}`);
    });

    await useDailyHubStore.getState().load();
    const state = useDailyHubStore.getState();
    expect(state.status).toEqual(statusFixture);
    expect(state.focus).toEqual(focusFixture);
    expect(state.goals).toEqual(goalsFixture);
    expect(state.servers).toEqual([serverFixture]);
    expect(state.loading).toBe(false);
    expect(state.error).toBeNull();
    expect(state.focusLoaded).toBe(true);
    expect(state.focusError).toBeNull();
  });

  it("marks TODAY.md as not loaded when get_daily_focus fails", async () => {
    invokeMock.mockImplementation(async (command: string) => {
      if (command === "get_daily_hub_status") return statusFixture;
      if (command === "get_daily_focus") {
        throw { code: "IO_ERROR", message: "TODAY.md could not be read" };
      }
      if (command === "get_goals") return goalsFixture;
      if (command === "list_vpn_servers") return [serverFixture];
      throw new Error(`unexpected command ${command}`);
    });
    await useDailyHubStore.getState().load();
    const state = useDailyHubStore.getState();
    expect(state.focus).toBeNull();
    expect(state.focusLoaded).toBe(false);
    expect(state.focusError).toBe("TODAY.md could not be read");
    expect(state.error).toContain("TODAY.md could not be read");
  });

  it("refuses to save TODAY.md before it has loaded", async () => {
    const saved = await useDailyHubStore.getState().saveToday("replacement text");
    expect(saved).toBe(false);
    expect(invokeMock).not.toHaveBeenCalled();
    expect(useDailyHubStore.getState().error).toMatch(/Reload Today's plan/);
  });

  it("surfaces IPC errors and stops loading", async () => {
    invokeMock.mockImplementation(async (command: string) => {
      if (command === "get_daily_hub_status") {
        throw new Error("Daily Hub module is disabled in Settings");
      }
      if (command === "get_daily_focus") return focusFixture;
      if (command === "get_goals") return goalsFixture;
      if (command === "list_vpn_servers") return [serverFixture];
      throw new Error(`unexpected command ${command}`);
    });
    await useDailyHubStore.getState().load();
    expect(useDailyHubStore.getState().error).toContain("Daily Hub module is disabled in Settings");
    expect(useDailyHubStore.getState().loading).toBe(false);
  });

  it("passes the exact checkbox line index and expected text to toggle_goal", async () => {
    invokeMock.mockResolvedValue(goalsFixture);
    await useDailyHubStore.getState().toggleGoal(2, "Ship the feature");
    expect(invokeMock).toHaveBeenCalledWith("toggle_goal", {
      lineIndex: 2,
      expectedText: "Ship the feature",
    });
  });

  it("clears the active probe state and exposes probe failures", async () => {
    invokeMock.mockRejectedValue(new Error("SSH quota probe timed out"));
    const succeeded = await useDailyHubStore.getState().probeVpnServer("azure-pune");
    expect(succeeded).toBe(false);
    expect(useDailyHubStore.getState().probingServerId).toBeNull();
    expect(useDailyHubStore.getState().error).toBe("SSH quota probe timed out");
  });
});
