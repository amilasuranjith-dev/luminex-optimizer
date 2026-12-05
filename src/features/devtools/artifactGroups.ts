import type { ArtifactKind } from "../../bindings/ArtifactKind";
import type { DevArtifactCandidate } from "../../bindings/DevArtifactCandidate";

export interface ArtifactKindSlice {
  name: string;
  value: number;
  color: string;
  count: number;
}

const KIND_LABELS: Record<ArtifactKind, string> = {
  NodeModules: "Project packages",
  NextBuild: "Next.js temporary files",
  TurboCache: "Project build cache",
  ViteCache: "Vite temporary files",
  DistOutput: "Finished project files",
  BuildOutput: "Build files",
  RustTarget: "Rust build files",
  GradleCache: "Java and Android build files",
};

// Cyber-Emerald HUD palette: one hue per artifact family.
const KIND_COLORS: Record<ArtifactKind, string> = {
  NodeModules: "#00ff88",
  NextBuild: "#10b981",
  TurboCache: "#06b6d4",
  ViteCache: "#22d3ee",
  DistOutput: "#f59e0b",
  BuildOutput: "#fbbf24",
  RustTarget: "#ef4444",
  GradleCache: "#a78bfa",
};

export function artifactKindLabel(kind: ArtifactKind): string {
  return KIND_LABELS[kind];
}

/** Reclaimable bytes per artifact kind, largest first. Zero-byte kinds are omitted. */
export function groupArtifactsByKind(
  candidates: readonly DevArtifactCandidate[],
): ArtifactKindSlice[] {
  const totals = new Map<ArtifactKind, { value: number; count: number }>();
  for (const c of candidates) {
    const current = totals.get(c.kind) ?? { value: 0, count: 0 };
    totals.set(c.kind, {
      value: current.value + c.size_bytes,
      count: current.count + 1,
    });
  }
  return Array.from(totals.entries())
    .filter(([, t]) => t.value > 0)
    .map(([kind, t]) => ({
      name: KIND_LABELS[kind],
      value: t.value,
      color: KIND_COLORS[kind],
      count: t.count,
    }))
    .sort((a, b) => b.value - a.value);
}

/** Stable display order: grouped by project directory, then by artifact kind. */
export function sortArtifactsForDisplay(
  candidates: readonly DevArtifactCandidate[],
): DevArtifactCandidate[] {
  return [...candidates].sort((a, b) => {
    const byProject = a.project_path.localeCompare(b.project_path);
    if (byProject !== 0) return byProject;
    return a.kind.localeCompare(b.kind);
  });
}
