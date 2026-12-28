import { describe, it, expect, vi, beforeEach } from "vitest";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

import { useDevToolsStore } from "./devToolsStore";

const preview = (ids: string[]) => ({
  plan_id: "plan-1",
  expires_at_ms: 1,
  total_bytes: 20,
  candidates: ids.map((id) => ({
    artifact_id: id,
    project_path: "E:\\Projects\\app",
    artifact_path: `E:\\Projects\\app\\${id}`,
    kind: "NodeModules",
    size_bytes: 10,
    last_activity_ms: 1,
    days_idle: 30,
  })),
});

describe("devToolsStore artifact sweep (S11)", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    Object.defineProperty(window, "__TAURI_INTERNALS__", { value: {}, configurable: true });
    useDevToolsStore.setState({
      modules: [],
      artifactPlanId: null,
      selectedModules: new Set(),
      dryRunModules: true,
      stalenessDays: 90,
      lastSweepReport: null,
    });
  });

  it("execute sends only the plan id and selected artifact ids, never paths", async () => {
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "preview_artifact_sweep") return preview(["a", "b"]);
      return { plan_id: "plan-1", freed_bytes: 0, deleted_count: 0, skipped_count: 0, dry_run: true };
    });

    await useDevToolsStore.getState().scanArtifacts(14);
    expect(useDevToolsStore.getState().selectedModules.size).toBe(0);
    useDevToolsStore.getState().toggleModuleSelection("a");
    await useDevToolsStore.getState().cleanSelectedArtifacts();

    const exec = invokeMock.mock.calls.find((c) => c[0] === "execute_artifact_sweep");
    expect(exec).toBeDefined();
    expect(exec?.[1]).toEqual({ planId: "plan-1", artifactIds: ["a"], dryRun: true });
    expect(JSON.stringify(exec?.[1])).not.toMatch(/path/i);
  });

  it("preserves stalenessDays after a sweep and clears selection on reload", async () => {
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "preview_artifact_sweep") return preview(["a", "b"]);
      return { plan_id: "plan-1", freed_bytes: 20, deleted_count: 1, skipped_count: 0, dry_run: false };
    });

    await useDevToolsStore.getState().scanArtifacts(45);
    expect(useDevToolsStore.getState().stalenessDays).toBe(45);
    expect(useDevToolsStore.getState().selectedModules.size).toBe(0);

    useDevToolsStore.getState().toggleModuleSelection("a");
    useDevToolsStore.getState().setDryRunModules(false);

    // Permanent deletion without explicit confirmation must be refused.
    const blocked = await useDevToolsStore.getState().cleanSelectedArtifacts();
    expect(blocked).toBe(false);
    expect(invokeMock.mock.calls.some((c) => c[0] === "execute_artifact_sweep")).toBe(false);

    const ok = await useDevToolsStore.getState().cleanSelectedArtifacts(true);
    expect(ok).toBe(true);

    const previewCalls = invokeMock.mock.calls.filter((c) => c[0] === "preview_artifact_sweep");
    expect(previewCalls.length).toBe(2);
    expect(previewCalls[previewCalls.length - 1]?.[1]).toEqual({
      searchRoots: [],
      stalenessDays: 45,
    });
    expect(useDevToolsStore.getState().stalenessDays).toBe(45);
    expect(useDevToolsStore.getState().selectedModules.size).toBe(0);
  });

  it("does not invent candidates when there is no Tauri runtime", async () => {
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
    await useDevToolsStore.getState().scanArtifacts(14);
    expect(useDevToolsStore.getState().modules).toEqual([]);
    expect(invokeMock).not.toHaveBeenCalled();
  });
});
