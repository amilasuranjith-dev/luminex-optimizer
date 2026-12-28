import { beforeEach, describe, it, expect, vi } from "vitest";
import type { BuildThrottleStatus } from "../../bindings/BuildThrottleStatus";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

import { DevToolsView } from "./DevToolsView";
import { useDevToolsStore } from "../../store/devToolsStore";
import { useSettingsStore } from "../../store/settingsStore";
import type { DevArtifactCandidate } from "../../bindings/DevArtifactCandidate";

const candidate: DevArtifactCandidate = {
  artifact_id: "a",
  project_path: "E:\\Projects\\app",
  artifact_path: "E:\\Projects\\app\\node_modules",
  kind: "NodeModules",
  size_bytes: 1024,
  last_activity_ms: 1,
  days_idle: 45,
};

const preview = () => ({
  plan_id: "plan-2",
  expires_at_ms: 1,
  total_bytes: 1024,
  candidates: [candidate],
});

describe("DevToolsView artifact deletion confirmation (A-02)", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "preview_artifact_sweep") return preview();
      return { plan_id: "plan-1", freed_bytes: 1024, deleted_count: 1, skipped_count: 0, dry_run: false };
    });
    Object.defineProperty(window, "__TAURI_INTERNALS__", { value: {}, configurable: true });
    useSettingsStore.setState((s) => ({
      settings: { ...s.settings, enable_dev_toolkit: true },
    }));
    useDevToolsStore.setState({
      activeSubTab: "modules",
      modules: [candidate],
      artifactPlanId: "plan-1",
      selectedModules: new Set(["a"]),
      dryRunModules: false,
      stalenessDays: 30,
      cleaningModules: false,
      modulesError: null,
      lastSweepReport: null,
    });
  });

  it("requires an explicit confirmation dialog before permanent deletion", async () => {
    render(<DevToolsView />);

    const deleteButton = screen.getByRole("button", { name: /Delete project files/i });
    fireEvent.click(deleteButton);

    const dialog = screen.getByRole("dialog", {
      name: /Delete selected project files permanently/i,
    });
    expect(dialog).toBeInTheDocument();
    expect(invokeMock.mock.calls.some((c) => c[0] === "execute_artifact_sweep")).toBe(false);

    // Cancel closes the dialog without executing anything.
    fireEvent.click(screen.getByRole("button", { name: /^Cancel$/i }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(invokeMock.mock.calls.some((c) => c[0] === "execute_artifact_sweep")).toBe(false);

    // Confirming actually runs the permanent sweep with the user's threshold preserved.
    fireEvent.click(screen.getByRole("button", { name: /Delete project files/i }));
    fireEvent.click(screen.getByRole("button", { name: /Delete permanently/i }));

    await waitFor(() => {
      expect(invokeMock.mock.calls.some((c) => c[0] === "execute_artifact_sweep")).toBe(true);
    });
    const exec = invokeMock.mock.calls.find((c) => c[0] === "execute_artifact_sweep");
    expect(exec?.[1]).toEqual({ planId: "plan-1", artifactIds: ["a"], dryRun: false });

    await waitFor(() => {
      expect(useDevToolsStore.getState().lastSweepReport).not.toBeNull();
    });
    const previewCalls = invokeMock.mock.calls.filter((c) => c[0] === "preview_artifact_sweep");
    expect(previewCalls[previewCalls.length - 1]?.[1]).toEqual({
      searchRoots: [],
      stalenessDays: 30,
    });
    expect(useDevToolsStore.getState().selectedModules.size).toBe(0);
  });
});

describe("Build speed status (A-25)", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    invokeMock.mockImplementation(async (cmd: string): Promise<BuildThrottleStatus | null> => {
      if (cmd === "get_build_throttle_status") {
        return {
          active_build_tool: null,
          cpu_frequency_percent: null,
          is_throttled: false,
          throttle_reason: null,
        };
      }
      return null;
    });
    Object.defineProperty(window, "__TAURI_INTERNALS__", { value: {}, configurable: true });
    useSettingsStore.setState((s) => ({
      settings: { ...s.settings, enable_dev_toolkit: true },
    }));
    useDevToolsStore.setState({
      activeSubTab: "throttle",
      throttleStatus: null,
      loadingThrottle: false,
    });
  });

  it("shows Unavailable instead of a fabricated 100% CPU frequency", async () => {
    render(<DevToolsView />);

    expect(await screen.findByText("Unavailable")).toBeInTheDocument();
    expect(screen.queryByText(/100\.0% of Max/i)).not.toBeInTheDocument();
  });
});
