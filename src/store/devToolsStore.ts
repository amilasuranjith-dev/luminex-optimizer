import { create } from "zustand";
import type { DevArtifactCandidate } from "../bindings/DevArtifactCandidate";
import type { ArtifactPreview } from "../bindings/ArtifactPreview";
import type { PathDoctorReport } from "../bindings/PathDoctorReport";
import type { HostsProfile } from "../bindings/HostsProfile";
import type { BuildThrottleStatus } from "../bindings/BuildThrottleStatus";
import type { CleanExecutionReport } from "../bindings/CleanExecutionReport";
import { formatIpcError } from "../lib/ipcError";

export type DevToolsSubTab = "modules" | "path" | "hosts" | "throttle";

interface DevToolsState {
  activeSubTab: DevToolsSubTab;
  setActiveSubTab: (tab: DevToolsSubTab) => void;

  // 1. Multi-stack dev artifact sweeper (S11). Selection holds artifact_id values only.
  modules: DevArtifactCandidate[];
  artifactPlanId: string | null;
  scanningModules: boolean;
  cleaningModules: boolean;
  modulesError: string | null;
  selectedModules: Set<string>;
  dryRunModules: boolean;
  stalenessDays: number;
  lastSweepReport: CleanExecutionReport | null;

  scanArtifacts: (stalenessDays?: number) => Promise<void>;
  setStalenessDays: (days: number) => void;
  toggleModuleSelection: (artifactId: string) => void;
  selectAllModules: (select: boolean) => void;
  setDryRunModules: (dryRun: boolean) => void;
  cleanSelectedArtifacts: (confirmed?: boolean) => Promise<boolean>;

  // 2. PATH Doctor
  pathReport: PathDoctorReport | null;
  loadingPath: boolean;
  pathError: string | null;
  applyingPath: boolean;
  pathSuccessMessage: string | null;

  diagnosePath: () => Promise<void>;
  applyPathClean: () => Promise<boolean>;
  rollbackPath: () => Promise<boolean>;

  // 3. Hosts Switcher
  hostsProfiles: HostsProfile[];
  loadingHosts: boolean;
  hostsError: string | null;
  savingHosts: boolean;
  hostsSuccessMessage: string | null;

  fetchHostsProfiles: () => Promise<void>;
  toggleProfileActive: (profileName: string) => Promise<void>;
  addHostsRule: (profileName: string, ip: string, hostname: string) => Promise<void>;
  removeHostsRule: (profileName: string, hostname: string) => Promise<void>;
  addNewProfile: (profileName: string) => Promise<void>;

  // 4. Build Throttle Guard
  throttleStatus: BuildThrottleStatus | null;
  loadingThrottle: boolean;
  fetchThrottleStatus: () => Promise<void>;
}

const MOCK_PATH_REPORT: PathDoctorReport = {
  entries: [
    {
      raw: "C:\\Windows",
      expanded: "C:\\Windows",
      exists: true,
      is_duplicate: false,
      contains_vars: false,
    },
    {
      raw: "C:\\Windows\\System32",
      expanded: "C:\\Windows\\System32",
      exists: true,
      is_duplicate: false,
      contains_vars: false,
    },
    {
      raw: "%USERPROFILE%\\.cargo\\bin",
      expanded: "C:\\Users\\dev\\.cargo\\bin",
      exists: true,
      is_duplicate: false,
      contains_vars: true,
    },
    {
      raw: "C:\\Windows",
      expanded: "C:\\Windows",
      exists: true,
      is_duplicate: true,
      contains_vars: false,
    },
    {
      raw: "C:\\Tools\\DeadFolder_NotHere",
      expanded: "C:\\Tools\\DeadFolder_NotHere",
      exists: false,
      is_duplicate: false,
      contains_vars: false,
    },
  ],
  total_count: 5,
  missing_count: 1,
  duplicate_count: 1,
  shadowed: [
    {
      binary_name: "node.exe",
      primary_path: "C:\\Program Files\\nodejs\\node.exe",
      shadowed_paths: ["C:\\Users\\dev\\AppData\\Roaming\\nvm\\v18.16.0\\node.exe"],
    },
  ],
  proposed_path: "C:\\Windows;C:\\Windows\\System32;%USERPROFILE%\\.cargo\\bin",
  backup_available: true,
};

const MOCK_HOSTS_PROFILES: HostsProfile[] = [
  {
    name: "Local Dev",
    enabled: true,
    rules: [
      { ip: "127.0.0.1", hostname: "api.local", enabled: true },
      { ip: "127.0.0.1", hostname: "app.local", enabled: true },
    ],
  },
  {
    name: "Staging Override",
    enabled: false,
    rules: [
      { ip: "192.168.1.100", hostname: "staging.internal", enabled: true },
    ],
  },
];

const MOCK_THROTTLE: BuildThrottleStatus = {
  active_build_tool: "cargo.exe",
  cpu_frequency_percent: null,
  is_throttled: false,
  throttle_reason: null,
};

export const useDevToolsStore = create<DevToolsState>((set, get) => ({
  activeSubTab: "modules",
  setActiveSubTab: (activeSubTab) => set({ activeSubTab }),

  // 1. node_modules sweeper
  modules: [],
  scanningModules: false,
  cleaningModules: false,
  modulesError: null,
  artifactPlanId: null,
  selectedModules: new Set(),
  dryRunModules: true,
  stalenessDays: 90,
  lastSweepReport: null,

  scanArtifacts: async (stalenessDaysInput) => {
    // Keep the user's chosen threshold across manual refreshes and post-sweep reloads.
    const stalenessDays = stalenessDaysInput ?? get().stalenessDays;
    set({
      scanningModules: true,
      modulesError: null,
      lastSweepReport: null,
      stalenessDays,
    });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        // Empty roots = backend defaults. Phase 1 only: the backend stores a plan.
        const preview = await invoke<ArtifactPreview>("preview_artifact_sweep", {
          searchRoots: [],
          stalenessDays,
        });
        set({
          modules: preview.candidates,
          artifactPlanId: preview.plan_id,
          // Never auto-select folders: destructive deletes require an explicit pick + confirm.
          selectedModules: new Set(),
          scanningModules: false,
        });
      } else {
        // Browser preview has no filesystem access: show an honest empty state, not sample data.
        set({
          modules: [],
          artifactPlanId: null,
          selectedModules: new Set(),
          scanningModules: false,
        });
      }
    } catch (err) {
      set({
        modulesError: formatIpcError(err),
        scanningModules: false,
      });
    }
  },

  setStalenessDays: (stalenessDays) => set({ stalenessDays }),

  toggleModuleSelection: (artifactId) => {
    const s = new Set(get().selectedModules);
    if (s.has(artifactId)) {
      s.delete(artifactId);
    } else {
      s.add(artifactId);
    }
    set({ selectedModules: s });
  },

  selectAllModules: (select) => {
    if (select) {
      set({ selectedModules: new Set(get().modules.map((m) => m.artifact_id)) });
    } else {
      set({ selectedModules: new Set() });
    }
  },

  setDryRunModules: (dryRunModules) => set({ dryRunModules }),

  cleanSelectedArtifacts: async (confirmed = false) => {
    // Real (non-dry-run) deletion requires an explicit confirmation step.
    const dryRun = get().dryRunModules;
    if (!dryRun && !confirmed) return false;

    // Execute sends only the plan id and selected artifact ids. Never paths.
    const planId = get().artifactPlanId;
    const artifactIds = Array.from(get().selectedModules);
    if (!planId || artifactIds.length === 0) return false;

    const stalenessDays = get().stalenessDays;
    set({ cleaningModules: true, modulesError: null });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const report = await invoke<CleanExecutionReport>("execute_artifact_sweep", {
          planId,
          artifactIds,
          dryRun,
        });
        set({ cleaningModules: false, selectedModules: new Set() });
        // Re-scan preserves the chosen threshold and creates a fresh plan with no selection.
        await get().scanArtifacts(stalenessDays);
        set({ lastSweepReport: report });
        return true;
      }
      set({ cleaningModules: false });
      return false;
    } catch (err) {
      set({
        modulesError: formatIpcError(err),
        cleaningModules: false,
      });
      return false;
    }
  },

  // 2. PATH Doctor
  pathReport: null,
  loadingPath: false,
  pathError: null,
  applyingPath: false,
  pathSuccessMessage: null,

  diagnosePath: async () => {
    set({ loadingPath: true, pathError: null, pathSuccessMessage: null });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const report = await invoke<PathDoctorReport>("diagnose_path");
        set({ pathReport: report, loadingPath: false });
      } else if (import.meta.env.DEV) {
        set({ pathReport: MOCK_PATH_REPORT, loadingPath: false });
      } else {
        set({ loadingPath: false });
      }
    } catch (err) {
      set({
        pathError: formatIpcError(err),
        loadingPath: false,
      });
    }
  },

  applyPathClean: async () => {
    const report = get().pathReport;
    if (!report) return false;

    set({ applyingPath: true, pathError: null });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke("apply_path_clean", { proposedPath: report.proposed_path });
        set({
          applyingPath: false,
          pathSuccessMessage: "Cleaned User PATH applied successfully! Backup saved.",
        });
        await get().diagnosePath();
        return true;
      } else if (import.meta.env.DEV) {
        set({
          applyingPath: false,
          pathSuccessMessage: "Simulated cleaned User PATH applied with backup.",
        });
        return true;
      } else {
        set({ applyingPath: false });
        return false;
      }
    } catch (err) {
      set({
        pathError: formatIpcError(err),
        applyingPath: false,
      });
      return false;
    }
  },

  rollbackPath: async () => {
    set({ applyingPath: true, pathError: null });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke<string>("rollback_path");
        set({
          applyingPath: false,
          pathSuccessMessage: "Successfully rolled back User PATH to previous backup state!",
        });
        await get().diagnosePath();
        return true;
      } else if (import.meta.env.DEV) {
        set({
          applyingPath: false,
          pathSuccessMessage: "Simulated rollback to previous User PATH state.",
        });
        return true;
      } else {
        set({ applyingPath: false });
        return false;
      }
    } catch (err) {
      set({
        pathError: formatIpcError(err),
        applyingPath: false,
      });
      return false;
    }
  },

  // 3. Hosts Switcher
  hostsProfiles: [],
  loadingHosts: false,
  hostsError: null,
  savingHosts: false,
  hostsSuccessMessage: null,

  fetchHostsProfiles: async () => {
    set({ loadingHosts: true, hostsError: null });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const list = await invoke<HostsProfile[]>("get_hosts_profiles");
        set({ hostsProfiles: list, loadingHosts: false });
      } else if (import.meta.env.DEV) {
        set({ hostsProfiles: MOCK_HOSTS_PROFILES, loadingHosts: false });
      } else {
        set({ loadingHosts: false });
      }
    } catch (err) {
      set({
        hostsError: formatIpcError(err),
        loadingHosts: false,
      });
    }
  },

  toggleProfileActive: async (profileName) => {
    const previous = get().hostsProfiles;
    const list = previous.map((p) =>
      p.name === profileName ? { ...p, enabled: !p.enabled } : p
    );
    set({ hostsProfiles: list });

    if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke("save_hosts_profiles", { profiles: list });
      } catch (err) {
        set({ hostsProfiles: previous, hostsError: formatIpcError(err) });
      }
    }
  },

  addHostsRule: async (profileName, ip, hostname) => {
    const previous = get().hostsProfiles;
    const list = previous.map((p) => {
      if (p.name === profileName) {
        return {
          ...p,
          rules: [...p.rules, { ip, hostname, enabled: true }],
        };
      }
      return p;
    });
    set({ hostsProfiles: list });

    if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke("save_hosts_profiles", { profiles: list });
      } catch (err) {
        set({ hostsProfiles: previous, hostsError: formatIpcError(err) });
      }
    }
  },

  removeHostsRule: async (profileName, hostname) => {
    const previous = get().hostsProfiles;
    const list = previous.map((p) => {
      if (p.name === profileName) {
        return {
          ...p,
          rules: p.rules.filter((r) => r.hostname !== hostname),
        };
      }
      return p;
    });
    set({ hostsProfiles: list });

    if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke("save_hosts_profiles", { profiles: list });
      } catch (err) {
        set({ hostsProfiles: previous, hostsError: formatIpcError(err) });
      }
    }
  },

  addNewProfile: async (name) => {
    if (!name.trim()) return;
    const previous = get().hostsProfiles;
    const newProf: HostsProfile = {
      name: name.trim(),
      enabled: true,
      rules: [],
    };
    const list = [...previous, newProf];
    set({ hostsProfiles: list });

    if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke("save_hosts_profiles", { profiles: list });
      } catch (err) {
        set({ hostsProfiles: previous, hostsError: formatIpcError(err) });
      }
    }
  },

  // 4. Build Throttle Guard
  throttleStatus: null,
  loadingThrottle: false,

  fetchThrottleStatus: async () => {
    set({ loadingThrottle: true });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const status = await invoke<BuildThrottleStatus>("get_build_throttle_status");
        set({ throttleStatus: status, loadingThrottle: false });
      } else if (import.meta.env.DEV) {
        set({ throttleStatus: MOCK_THROTTLE, loadingThrottle: false });
      } else {
        set({ loadingThrottle: false });
      }
    } catch {
      set({ loadingThrottle: false });
    }
  },
}));
