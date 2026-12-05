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
    useDevToolsStore.setState({ modules: [], artifactPlanId: null, selectedModules: new Set() });
  });

  it("execute sends only the plan id and selected artifact ids, never paths", async () => {
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "preview_artifact_sweep") return preview(["a", "b"]);
      return { plan_id: "plan-1", freed_bytes: 0, deleted_count: 0, skipped_count: 0, dry_run: true };
    });

    await useDevToolsStore.getState().scanArtifacts(14);
    useDevToolsStore.getState().toggleModuleSelection("b");
    await useDevToolsStore.getState().cleanSelectedArtifacts();

    const exec = invokeMock.mock.calls.find((c) => c[0] === "execute_artifact_sweep");
    expect(exec).toBeDefined();
    expect(exec?.[1]).toEqual({ planId: "plan-1", artifactIds: ["a"], dryRun: true });
    expect(JSON.stringify(exec?.[1])).not.toMatch(/path/i);
  });

  it("does not invent candidates when there is no Tauri runtime", async () => {
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
    await useDevToolsStore.getState().scanArtifacts(14);
    expect(useDevToolsStore.getState().modules).toEqual([]);
    expect(invokeMock).not.toHaveBeenCalled();
  });
});
