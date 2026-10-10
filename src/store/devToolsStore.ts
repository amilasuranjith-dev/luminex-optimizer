import { create } from "zustand";
import type { NodeModulesCandidate } from "../bindings/NodeModulesCandidate";
import type { PathDoctorReport } from "../bindings/PathDoctorReport";
import type { HostsProfile } from "../bindings/HostsProfile";
import type { BuildThrottleStatus } from "../bindings/BuildThrottleStatus";
import type { CleanExecutionReport } from "../bindings/CleanExecutionReport";

export type DevToolsSubTab = "modules" | "path" | "hosts" | "throttle";

interface DevToolsState {
  activeSubTab: DevToolsSubTab;
  setActiveSubTab: (tab: DevToolsSubTab) => void;

  // 1. node_modules sweeper
  modules: NodeModulesCandidate[];
  scanningModules: boolean;
  cleaningModules: boolean;
  modulesError: string | null;
  selectedModules: Set<string>;
  dryRunModules: boolean;
  lastSweepReport: CleanExecutionReport | null;

  scanNodeModules: (stalenessDays?: number) => Promise<void>;
  toggleModuleSelection: (path: string) => void;
  selectAllModules: (select: boolean) => void;
  setDryRunModules: (dryRun: boolean) => void;
  cleanSelectedModules: () => Promise<boolean>;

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

const MOCK_MODULES: NodeModulesCandidate[] = [
  {
    project_path: "C:\\Projects\\AwesomeWebApp",
    node_modules_path: "C:\\Projects\\AwesomeWebApp\\node_modules",
    size_bytes: 420 * 1024 * 1024,
    last_modified_ms: Date.now() - 110 * 86400000,
    days_stale: 110,
    package_manager: "pnpm",
    reinstall_command: "pnpm install",
    has_lockfile: true,
  },
  {
    project_path: "C:\\Projects\\OldReactLegacy",
    node_modules_path: "C:\\Projects\\OldReactLegacy\\node_modules",
    size_bytes: 850 * 1024 * 1024,
    last_modified_ms: Date.now() - 195 * 86400000,
    days_stale: 195,
    package_manager: "npm",
    reinstall_command: "npm install",
    has_lockfile: true,
  },
];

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
  cpu_frequency_percent: 100.0,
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
  selectedModules: new Set(),
  dryRunModules: true,
  lastSweepReport: null,

  scanNodeModules: async (stalenessDays = 90) => {
    set({ scanningModules: true, modulesError: null, lastSweepReport: null });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const list = await invoke<NodeModulesCandidate[]>("scan_node_modules", {
          searchRoots: [],
          stalenessDays,
        });
        set({
          modules: list,
          selectedModules: new Set(list.map((m) => m.node_modules_path)),
          scanningModules: false,
        });
      } else {
        const list = MOCK_MODULES;
        set({
          modules: list,
          selectedModules: new Set(list.map((m) => m.node_modules_path)),
          scanningModules: false,
        });
      }
    } catch (err) {
      set({
        modulesError: err instanceof Error ? err.message : String(err),
        scanningModules: false,
      });
    }
  },

  toggleModuleSelection: (path) => {
    const s = new Set(get().selectedModules);
    if (s.has(path)) {
      s.delete(path);
    } else {
      s.add(path);
    }
    set({ selectedModules: s });
  },

  selectAllModules: (select) => {
    if (select) {
      set({ selectedModules: new Set(get().modules.map((m) => m.node_modules_path)) });
    } else {
      set({ selectedModules: new Set() });
    }
  },

  setDryRunModules: (dryRunModules) => set({ dryRunModules }),

  cleanSelectedModules: async () => {
    const paths = Array.from(get().selectedModules);
    if (paths.length === 0) return false;

    set({ cleaningModules: true, modulesError: null });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const report = await invoke<CleanExecutionReport>("clean_node_modules", {
          paths,
          dryRun: get().dryRunModules,
        });
        set({
          lastSweepReport: report,
          cleaningModules: false,
          selectedModules: new Set(),
        });
        // Refresh scan
        await get().scanNodeModules();
        return true;
      } else {
        const report: CleanExecutionReport = {
          plan_id: "mock-sweep-plan",
          freed_bytes: get().modules
            .filter((m) => paths.includes(m.node_modules_path))
            .reduce((sum, m) => sum + m.size_bytes, 0),
          deleted_count: paths.length,
          skipped_count: 0,
          dry_run: get().dryRunModules,
        };
        set({
          lastSweepReport: report,
          cleaningModules: false,
          selectedModules: new Set(),
        });
        return true;
      }
    } catch (err) {
      set({
        modulesError: err instanceof Error ? err.message : String(err),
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
      } else {
        set({ pathReport: MOCK_PATH_REPORT, loadingPath: false });
      }
    } catch (err) {
      set({
        pathError: err instanceof Error ? err.message : String(err),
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
      } else {
        set({
          applyingPath: false,
          pathSuccessMessage: "Simulated cleaned User PATH applied with backup.",
        });
        return true;
      }
    } catch (err) {
      set({
        pathError: err instanceof Error ? err.message : String(err),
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
      } else {
        set({
          applyingPath: false,
          pathSuccessMessage: "Simulated rollback to previous User PATH state.",
        });
        return true;
      }
    } catch (err) {
      set({
        pathError: err instanceof Error ? err.message : String(err),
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
      } else {
        set({ hostsProfiles: MOCK_HOSTS_PROFILES, loadingHosts: false });
      }
    } catch (err) {
      set({
        hostsError: err instanceof Error ? err.message : String(err),
        loadingHosts: false,
      });
    }
  },

  toggleProfileActive: async (profileName) => {
    const list = get().hostsProfiles.map((p) =>
      p.name === profileName ? { ...p, enabled: !p.enabled } : p
    );
    set({ hostsProfiles: list });

    if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke("save_hosts_profiles", { profiles: list });
      } catch (err) {
        set({ hostsError: err instanceof Error ? err.message : String(err) });
      }
    }
  },

  addHostsRule: async (profileName, ip, hostname) => {
    const list = get().hostsProfiles.map((p) => {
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
        set({ hostsError: err instanceof Error ? err.message : String(err) });
      }
    }
  },

  removeHostsRule: async (profileName, hostname) => {
    const list = get().hostsProfiles.map((p) => {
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
        set({ hostsError: err instanceof Error ? err.message : String(err) });
      }
    }
  },

  addNewProfile: async (name) => {
    if (!name.trim()) return;
    const newProf: HostsProfile = {
      name: name.trim(),
      enabled: true,
      rules: [],
    };
    const list = [...get().hostsProfiles, newProf];
    set({ hostsProfiles: list });

    if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke("save_hosts_profiles", { profiles: list });
      } catch (err) {
        set({ hostsError: err instanceof Error ? err.message : String(err) });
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
      } else {
        set({ throttleStatus: MOCK_THROTTLE, loadingThrottle: false });
      }
    } catch {
      set({ loadingThrottle: false });
    }
  },
}));
