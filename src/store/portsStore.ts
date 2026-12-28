import { create } from "zustand";
import type { SocketEntry } from "../bindings/SocketEntry";
import type { KillPreviewResponse } from "../bindings/KillPreviewResponse";
import type { KillExecutionResult } from "../bindings/KillExecutionResult";
import { formatIpcError } from "../lib/ipcError";

interface PortsState {
  sockets: SocketEntry[];
  loading: boolean;
  error: string | null;
  filter: "all" | "listening" | "established" | "dev";
  searchQuery: string;

  killPreview: KillPreviewResponse | null;
  killLoading: boolean;
  killError: string | null;
  killSuccessMessage: string | null;

  setFilter: (filter: "all" | "listening" | "established" | "dev") => void;
  setSearchQuery: (query: string) => void;
  fetchSockets: () => Promise<void>;
  previewKill: (pid: number) => Promise<void>;
  closeKillModal: () => void;
  executeKill: (planId: string, force: boolean, tree: boolean) => Promise<boolean>;
}

const DEV_PORTS = new Set([
  3000, 3001, 4200, 5000, 5173, 5174, 8000, 8080, 8081, 8443, 9000, 27017, 5432, 6379, 3306,
]);

const MOCK_SOCKETS: SocketEntry[] = [
  {
    protocol: "Tcp",
    local_addr: "127.0.0.1",
    local_port: 3000,
    remote_addr: "0.0.0.0",
    remote_port: 0,
    state: "LISTEN",
    pid: 31415,
    process_name: "node.exe",
    memory_bytes: 145 * 1024 * 1024,
    is_system: false,
  },
  {
    protocol: "Tcp",
    local_addr: "127.0.0.1",
    local_port: 5173,
    remote_addr: "0.0.0.0",
    remote_port: 0,
    state: "LISTEN",
    pid: 24680,
    process_name: "vite.exe",
    memory_bytes: 112 * 1024 * 1024,
    is_system: false,
  },
  {
    protocol: "Tcp",
    local_addr: "192.168.1.15",
    local_port: 54321,
    remote_addr: "142.250.190.46",
    remote_port: 443,
    state: "ESTABLISHED",
    pid: 18204,
    process_name: "chrome.exe",
    memory_bytes: 380 * 1024 * 1024,
    is_system: false,
  },
  {
    protocol: "Tcp",
    local_addr: "0.0.0.0",
    local_port: 80,
    remote_addr: "0.0.0.0",
    remote_port: 0,
    state: "LISTEN",
    pid: 4,
    process_name: "System (HTTP.sys)",
    memory_bytes: 0,
    is_system: true,
  },
  {
    protocol: "Udp",
    local_addr: "0.0.0.0",
    local_port: 5353,
    remote_addr: "*",
    remote_port: 0,
    state: "UDP",
    pid: 1240,
    process_name: "svchost.exe",
    memory_bytes: 42 * 1024 * 1024,
    is_system: true,
  },
];

export const usePortsStore = create<PortsState>((set, get) => ({
  sockets: [],
  loading: false,
  error: null,
  filter: "all",
  searchQuery: "",

  killPreview: null,
  killLoading: false,
  killError: null,
  killSuccessMessage: null,

  setFilter: (filter) => set({ filter }),
  setSearchQuery: (searchQuery) => set({ searchQuery }),

  fetchSockets: async () => {
    set({ loading: get().sockets.length === 0 });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const list = await invoke<SocketEntry[]>("refresh_socket_table");
        set({ sockets: list, loading: false, error: null });
      } else if (import.meta.env.DEV) {
        set({ sockets: MOCK_SOCKETS, loading: false, error: null });
      } else {
        set({ loading: false });
      }
    } catch (err) {
      set({
        error: formatIpcError(err),
        loading: false,
      });
    }
  },

  previewKill: async (pid: number) => {
    set({ killLoading: true, killError: null, killSuccessMessage: null });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const preview = await invoke<KillPreviewResponse>("preview_kill_process", { pid });
        set({ killPreview: preview, killLoading: false });
      } else if (import.meta.env.DEV) {
        const match = get().sockets.find((s) => s.pid === pid);
        const preview: KillPreviewResponse = {
          plan_id: `mock-plan-${pid}`,
          pid,
          name: match?.process_name ?? "unknown.exe",
          path: `C:\\Tools\\${match?.process_name ?? "unknown.exe"}`,
          command_line: `${match?.process_name ?? "unknown.exe"} --port ${match?.local_port ?? 3000} --secret [REDACTED]`,
          memory_bytes: match?.memory_bytes ?? 64 * 1024 * 1024,
          ports: match ? [match.local_port] : [3000],
          is_system: match?.is_system ?? false,
          is_protected: pid <= 4,
          warning: match?.is_system
            ? "Warning: Target is a Windows system-level process."
            : null,
          expires_at_ms: Date.now() + 300_000,
        };
        set({ killPreview: preview, killLoading: false });
      } else {
        set({ killLoading: false });
      }
    } catch (err) {
      set({
        killError: formatIpcError(err),
        killLoading: false,
      });
    }
  },

  closeKillModal: () => {
    set({ killPreview: null, killLoading: false, killError: null, killSuccessMessage: null });
  },

  executeKill: async (planId: string, force: boolean, tree: boolean) => {
    set({ killLoading: true, killError: null });
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const result = await invoke<KillExecutionResult>("execute_kill_process", {
          planId,
          force,
          tree,
        });
        set({
          killLoading: false,
          killSuccessMessage: result.message,
        });
        // Refresh socket table
        await get().fetchSockets();
        return true;
      } else if (import.meta.env.DEV) {
        const preview = get().killPreview;
        set((state) => ({
          killLoading: false,
          killSuccessMessage: `Terminated process (PID ${preview?.pid ?? 0}) successfully.`,
          sockets: state.sockets.filter((s) => s.pid !== preview?.pid),
        }));
        return true;
      } else {
        set({ killLoading: false });
        return false;
      }
    } catch (err) {
      set({
        killError: formatIpcError(err),
        killLoading: false,
      });
      return false;
    }
  },
}));

export { DEV_PORTS };
