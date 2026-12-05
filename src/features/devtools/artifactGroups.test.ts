import { describe, it, expect } from "vitest";
import type { ArtifactKind } from "../../bindings/ArtifactKind";
import type { DevArtifactCandidate } from "../../bindings/DevArtifactCandidate";
import { groupArtifactsByKind, sortArtifactsForDisplay } from "./artifactGroups";

const candidate = (project: string, kind: ArtifactKind, size: number): DevArtifactCandidate => ({
  artifact_id: `${project}|${kind}`,
  project_path: project,
  artifact_path: `${project}\\${kind}`,
  kind,
  size_bytes: size,
  last_activity_ms: 1,
  days_idle: 30,
});

describe("artifact grouping (S11)", () => {
  it("sums reclaimable bytes per kind, largest first, omitting empty kinds", () => {
    const slices = groupArtifactsByKind([
      candidate("E:\\Projects\\a", "NodeModules", 100),
      candidate("E:\\Projects\\b", "NodeModules", 50),
      candidate("E:\\Projects\\c", "RustTarget", 500),
      candidate("E:\\Projects\\d", "ViteCache", 0),
    ]);
    expect(slices.map((s) => [s.name, s.value, s.count])).toEqual([
      ["Rust build files", 500, 1],
      ["Project packages", 150, 2],
    ]);
  });

  it("orders display rows by project, then by kind", () => {
    const sorted = sortArtifactsForDisplay([
      candidate("E:\\Projects\\zeta", "NodeModules", 1),
      candidate("E:\\Projects\\alpha", "RustTarget", 1),
      candidate("E:\\Projects\\alpha", "NodeModules", 1),
    ]);
    expect(sorted.map((c) => `${c.project_path.split("\\").pop()}:${c.kind}`)).toEqual([
      "alpha:NodeModules",
      "alpha:RustTarget",
      "zeta:NodeModules",
    ]);
  });
});
