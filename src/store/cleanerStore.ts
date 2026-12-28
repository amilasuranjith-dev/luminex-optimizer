import { create } from "zustand";
import type { CleanCategory } from "../bindings/CleanCategory";
import type { CleanPreviewResponse } from "../bindings/CleanPreviewResponse";
import type { CleanExecutionReport } from "../bindings/CleanExecutionReport";
import type { CleanerAuditEntry } from "../bindings/CleanerAuditEntry";
import { formatIpcError } from "../lib/ipcError";

interface CleanerState {
  selectedCategories: CleanCategory[];
  isScanning: boolean;
  scanError: string | null;

  previewPlan: CleanPreviewResponse | null;
  selectedPaths: Set<string>;
  dryRun: boolean;

  isExecuting: boolean;
  executeError: string | null;
  lastReport: CleanExecutionReport | null;

  auditHistory: CleanerAuditEntry[];
  loadingAudit: boolean;

  toggleCategory: (category: CleanCategory) => void;
  togglePathSelection: (path: string) => void;
  selectAllPaths: (select: boolean) => void;
  setDryRun: (dryRun: boolean) => void;
  scanSelectedCategories: () => Promise<void>;
  executeClean: () => Promise<boolean>;
  fetchAuditHistory: () => Promise<void>;
  clearReport: () => void;
}

const DEFAULT_CATEGORIES: CleanCategory[] = [
  "SystemJunk",
  "BrowserCaches",
  "DevCaches",
  "OemLeftovers",
];

const MOCK_PREVIEW: CleanPreviewResponse = {
  plan_id: "mock-clean-plan-1",
  candidates: [
    {
      path: "C:\\Users\\dev\\AppData\\Local\\Temp\\luminex_dump.tmp",
      category: "SystemJunk",
      size_bytes: 52428800, // 50 MB
      risk: "Safe",
      description: "User Temporary Files",
      is_dir: false,
    },
    {
      path: "C:\\Users\\dev\\AppData\\Local\\Google\\Chrome\\User Data\\Default\\Cache",
      category: "BrowserCaches",
      size_bytes: 268435456, // 256 MB
      risk: "Safe",
      description: "Google Chrome Disk Cache",
      is_dir: true,
    },
    {
      path: "C:\\Users\\dev\\AppData\\Roaming\\npm-cache",
      category: "DevCaches",
      size_bytes: 419430400, // 400 MB
      risk: "Moderate",
      description: "Node Package Manager (NPM) Cache",
      is_dir: true,
    },
  ],
  total_bytes: 740294656,
  item_count: 3,
  expires_at_ms: Date.now() + 600000,
};

const MOCK_AUDIT: CleanerAuditEntry[] = [
  {
    id: 1,
    timestamp_ms: Date.now() - 3600000,
    category: "SystemJunk",
    path: "C:\\Users\\dev\\AppData\\Local\\Temp\\old_crash.dmp",
    bytes_freed: 104857600,
    mode: "dry_run",
    success: true,
  },
];

export const useCleanerStore = create<CleanerState>((set, get) => ({
  selectedCategories: DEFAULT_CATEGORIES,
  isScanning: false,
  scanError: null,

  previewPlan: null,
  selectedPaths: new Set(),
  dryRun: true, // Default to true for non-destructive preview

  isExecuting: false,
  executeError: null,
  lastReport: null,

  auditHistory: [],
  loadingAudit: false,

  toggleCategory: (cat) => {
    const current = get().selectedCategories;
    if (current.includes(cat)) {
      set({ selectedCategories: current.filter((c) => c !== cat) });
    } else {
      set({ selectedCategories: [...current, cat] });
    }
  },

  togglePathSelection: (path) => {
    const newSet = new Set(get().selectedPaths);
    if (newSet.has(path)) {
      newSet.delete(path);
    } else {
      newSet.add(path);
    }
    set({ selectedPaths: newSet });
  },

  selectAllPaths: (select) => {
    const plan = get().previewPlan;
    if (!plan) return;
    if (select) {
      set({ selectedPaths: new Set(plan.candidates.map((c) => c.path)) });
    } else {
      set({ selectedPaths: new Set() });
    }
  },

  setDryRun: (dryRun) => set({ dryRun }),

  scanSelectedCategories: async () => {
    const cats = get().selectedCategories;
    if (cats.length === 0) {
      set({ scanError: "Please select at least one category to scan." });
      return;
    }

    set({ isScanning: true, scanError: null, lastReport: null });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const res = await invoke<CleanPreviewResponse>("preview_clean_plan", {
          categories: cats,
        });
        set({
          previewPlan: res,
          selectedPaths: new Set(res.candidates.map((c) => c.path)),
          isScanning: false,
        });
      } else if (import.meta.env.DEV) {
        const res = MOCK_PREVIEW;
        set({
          previewPlan: res,
          selectedPaths: new Set(res.candidates.map((c) => c.path)),
          isScanning: false,
        });
      } else {
        set({ isScanning: false });
      }
    } catch (err) {
      set({
        scanError: formatIpcError(err),
        isScanning: false,
      });
    }
  },

  executeClean: async () => {
    const plan = get().previewPlan;
    if (!plan) return false;

    const selectedPaths = Array.from(get().selectedPaths);
    if (selectedPaths.length === 0) {
      set({ executeError: "No candidates selected for cleaning." });
      return false;
    }

    set({ isExecuting: true, executeError: null });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const report = await invoke<CleanExecutionReport>("execute_clean_plan", {
          planId: plan.plan_id,
          selectedPaths,
          dryRun: get().dryRun,
        });
        set({
          lastReport: report,
          previewPlan: null,
          selectedPaths: new Set(),
          isExecuting: false,
        });
        await get().fetchAuditHistory();
        return true;
      } else if (import.meta.env.DEV) {
        const report: CleanExecutionReport = {
          plan_id: plan.plan_id,
          freed_bytes: plan.candidates
            .filter((c) => selectedPaths.includes(c.path))
            .reduce((sum, c) => sum + c.size_bytes, 0),
          deleted_count: selectedPaths.length,
          skipped_count: 0,
          dry_run: get().dryRun,
        };
        set({
          lastReport: report,
          previewPlan: null,
          selectedPaths: new Set(),
          isExecuting: false,
        });
        return true;
      } else {
        set({ isExecuting: false });
        return false;
      }
    } catch (err) {
      set({
        executeError: formatIpcError(err),
        isExecuting: false,
      });
      return false;
    }
  },

  fetchAuditHistory: async () => {
    set({ loadingAudit: true });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const history = await invoke<CleanerAuditEntry[]>("get_cleaner_audit_history", {
          limit: 50,
        });
        set({ auditHistory: history, loadingAudit: false });
      } else if (import.meta.env.DEV) {
        set({ auditHistory: MOCK_AUDIT, loadingAudit: false });
      } else {
        set({ loadingAudit: false });
      }
    } catch {
      set({ loadingAudit: false });
    }
  },

  clearReport: () => set({ lastReport: null, executeError: null }),
}));
