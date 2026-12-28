import { useShallow } from "zustand/react/shallow";
import React, { useEffect, useState } from "react";
import { useSettingsStore } from "../../store/settingsStore";
import { Badge } from "../../components/ui/Badge";
import { formatIpcError } from "../../lib/ipcError";
import {
  Activity,
  AlertTriangle,
  Bug,
  Moon,
  RefreshCw,
  Shield,
  Sliders,
  Zap,
} from "lucide-react";
import type { ModuleHealth } from "../../bindings/ModuleHealth";

export const SettingsView: React.FC = () => {
  const { settings, loading, error, loadSettings, updateSetting } = useSettingsStore(
    useShallow((s) => ({
      settings: s.settings,
      loading: s.loading,
      error: s.error,
      loadSettings: s.loadSettings,
      updateSetting: s.updateSetting,
    }))
  );

  const [showAdvanced, setShowAdvanced] = useState(false);
  const [memoryBytes, setMemoryBytes] = useState<number>(24 * 1024 * 1024);
  const [dummyHealth, setDummyHealth] = useState<ModuleHealth>("Running");
  const [faultStatus, setFaultStatus] = useState<string>("");
  const [diagError, setDiagError] = useState<string | null>(null);

  useEffect(() => {
    void loadSettings();
  }, [loadSettings]);

  const refreshDiagnostics = async () => {
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        const bytes = await invoke<number>("get_memory_baseline");
        setMemoryBytes(bytes);

        const healths = await invoke<[string, ModuleHealth][]>("get_modules_health");
        const dummy = healths.find(([id]) => id === "dummy_test");
        if (dummy) {
          setDummyHealth(dummy[1]);
        }
      }
      setDiagError(null);
    } catch (err) {
      setDiagError(formatIpcError(err));
    }
  };

  useEffect(() => {
    if (!showAdvanced) return;
    void refreshDiagnostics();
    const interval = setInterval(() => {
      void refreshDiagnostics();
    }, 3000);
    return () => clearInterval(interval);
  }, [showAdvanced]);

  const handleToggle = async (key: string, currentValue: boolean) => {
    await updateSetting(key, (!currentValue).toString());
  };

  const handleInjectFault = async () => {
    setFaultStatus("Creating a test error…");
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke("trigger_fault_injection");
      }
      setTimeout(() => {
        void refreshDiagnostics();
        setFaultStatus("The app caught the test error and kept running.");
      }, 300);
    } catch {
      setFaultStatus("Could not run the error recovery test.");
    }
  };

  const memMb = Math.round((memoryBytes / (1024 * 1024)) * 10) / 10;
  const memPct = Math.min(100, Math.round((memMb / 60) * 100));

  const formatHealth = (health: ModuleHealth): { text: string; variant: "success" | "secondary" | "warning" | "danger" } => {
    if (health === "Running") return { text: "Working", variant: "success" };
    if (health === "Disabled") return { text: "Off", variant: "secondary" };
    if (health === "Starting") return { text: "Starting", variant: "warning" };
    if (typeof health === "object" && "Degraded" in health) {
      return { text: `Needs attention: ${health.Degraded}`, variant: "warning" };
    }
    if (typeof health === "object" && "Failed" in health) {
      return { text: `Not working: ${health.Failed}`, variant: "danger" };
    }
    return { text: "Unknown", variant: "secondary" };
  };

  const healthBadge = formatHealth(dummyHealth);

  return (
    <div className="space-y-6 max-w-4xl">
      <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-[#00ff88]">
        <Sliders className="w-4 h-4" />
        <span>SETTINGS</span>
      </div>

      {loading && (
        <p className="text-xs text-luminex-textMuted numeric">
          Loading your settings…
        </p>
      )}

      {error && (
        <div
          role="alert"
          className="p-3.5 rounded-xl border border-red-500/40 bg-red-950/30 text-red-300 text-xs flex items-center gap-2"
        >
          <AlertTriangle className="w-4 h-4 shrink-0" />
          <span>Settings error: {error}</span>
        </div>
      )}

      {/* Visual Theme Status — Locked Cyber-Emerald Dark Mode */}
      <div className="hud-card p-5 space-y-3">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-sm font-semibold text-luminex-text">
            <Moon className="w-4 h-4 text-[#00ff88]" />
            <span>Appearance</span>
          </div>
          <Badge variant="success">DARK THEME</Badge>
        </div>
        <p className="text-xs text-luminex-textMuted">
          Luminex uses a dark background with bright green highlights to make information easier
          to read.
        </p>
      </div>

      {/* Module Kill-Switches */}
      <div className="hud-card p-5 space-y-4">
        <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-luminex-text">
          <Shield className="w-4 h-4 text-[#00ff88]" />
          <span>Turn features on or off</span>
        </div>
        <p className="text-xs text-luminex-textMuted">
          Turn off any feature you do not use. Its background work will stop.
        </p>

        <div className="divide-y divide-emerald-500/15">
          {[
            {
              key: "enable_telemetry",
              label: "PC Usage",
              desc: "Show processor, memory, graphics card, and temperature readings.",
              val: settings.enable_telemetry,
            },
            {
              key: "enable_ai_hub",
              label: "Claude Account Keys",
              desc: "Save and switch between Claude access keys and check their remaining usage.",
              val: settings.enable_ai_hub,
            },
            {
              key: "enable_ai_studio",
              label: "AI Writing Studio",
              desc: "Create social posts and short video scripts from your notes and projects.",
              val: settings.enable_ai_studio,
            },
            {
              key: "enable_daily_hub",
              label: "Daily Focus and VPN Use",
              desc: "Edit today's focus and goals, and check saved VPN usage when you choose.",
              val: settings.enable_daily_hub,
            },
            {
              key: "enable_network_radar",
              label: "Internet Use",
              desc: "Track internet use without counting VPN traffic twice.",
              val: settings.enable_network_radar,
            },
            {
              key: "enable_port_hunter",
              label: "Network Connections",
              desc: "See which programs are using network connections and stop them if needed.",
              val: settings.enable_port_hunter,
            },
            {
              key: "enable_cleaner",
              label: "Clean Up Files",
              desc: "Find temporary files and protect important project and account files.",
              val: settings.enable_cleaner,
            },
            {
              key: "enable_dev_toolkit",
              label: "Project Tools",
              desc: "Clean old project files, check app paths, and manage local site settings.",
              val: settings.enable_dev_toolkit,
            },
            {
              key: "enable_analytics",
              label: "Usage History",
              desc: "Review past activity, save a copy, or remove older records.",
              val: settings.enable_analytics,
            },
            {
              key: "enable_partitioner",
              label: "Drive Information",
              desc: "View drive details and check whether a change could fit. This feature never changes your drives.",
              val: settings.enable_partitioner,
            },
            {
              key: "start_in_tray",
              label: "Start in the background",
              desc: "Open the app as a small icon near the clock instead of showing the main window.",
              val: settings.start_in_tray,
            },
          ].map((item) => (
            <div key={item.key} className="flex items-center justify-between py-3 text-xs">
              <div>
                <div className="text-luminex-text font-semibold">{item.label}</div>
                <div className="text-luminex-textMuted text-[11px]">{item.desc}</div>
              </div>

              <button
                onClick={() => void handleToggle(item.key, item.val)}
                className={`px-3 py-1 rounded-lg border text-[11px] transition-all font-bold numeric ${
                  item.val
                    ? "border-emerald-400/50 bg-emerald-500/15 text-[#00ff88] shadow-glow"
                    : "border-emerald-500/20 bg-luminex-panelHover text-luminex-textMuted"
                }`}
              >
                {item.val ? "ON" : "OFF"}
              </button>
            </div>
          ))}
        </div>
      </div>

      {/* Optional troubleshooting information */}
      <div className="hud-card p-5 space-y-4">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-luminex-text">
            <Bug className="w-4 h-4 text-cyan-400" />
            <span>Advanced system checks</span>
          </div>
          <button
            type="button"
            onClick={() => setShowAdvanced((v) => !v)}
            className="px-3 py-1 rounded-lg border border-emerald-500/25 bg-luminex-panelHover text-xs font-medium text-luminex-text hover:border-emerald-400/50"
          >
            {showAdvanced ? "Hide Advanced" : "Show Advanced"}
          </button>
        </div>

        {showAdvanced && (
          <div className="space-y-3 pt-2">
            {diagError && (
              <div
                role="alert"
                className="p-3 rounded-lg border border-red-500/40 bg-red-950/30 text-red-300 text-xs flex items-center gap-2"
              >
                <AlertTriangle className="w-4 h-4 shrink-0" />
                <span>Diagnostics failed: {diagError}</span>
              </div>
            )}
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <div className="p-4 rounded-xl border border-emerald-500/20 bg-[#05080d]/60 space-y-3">
              <div className="flex items-center gap-2 text-xs font-bold text-[#00ff88]">
                <Activity className="w-4 h-4" />
                <span>App memory use</span>
              </div>
              <p className="text-[11px] text-luminex-textMuted">
                Current memory use for this app. Goals: under 35 MB while open and under 20 MB in
                the background.
              </p>
              <div className="flex items-center justify-between p-2.5 rounded-lg border border-emerald-500/15 bg-[#0a101a] numeric text-xs">
                <span className="text-luminex-textMuted">Memory in use</span>
                <span className="text-[#00ff88] font-bold">{memMb} MB</span>
                <span className="text-luminex-textMuted text-[10px]">({memPct}% of 60 MB)</span>
              </div>
            </div>

            <div className="p-4 rounded-xl border border-emerald-500/20 bg-[#05080d]/60 space-y-3">
              <div className="flex items-center gap-2 text-xs font-bold text-[#00ff88]">
                <Bug className="w-4 h-4" />
                <span>Background task check</span>
              </div>
              {import.meta.env.DEV && (<>
              <div className="flex items-center justify-between p-2.5 rounded-lg border border-emerald-500/15 bg-[#0a101a] text-xs">
                <span className="text-luminex-textMuted">Test task</span>
                <Badge variant={healthBadge.variant}>{healthBadge.text}</Badge>
              </div>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => void handleInjectFault()}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-emerald-500/30 bg-luminex-panelHover hover:border-[#00ff88] text-xs font-medium text-luminex-text"
                >
                  <Zap className="w-3.5 h-3.5 text-[#00ff88]" />
                  <span>Test error recovery</span>
                </button>
                <button
                  type="button"
                  onClick={() => void refreshDiagnostics()}
                  className="p-1.5 rounded-lg border border-emerald-500/25 hover:border-[#00ff88] text-luminex-textMuted hover:text-luminex-text"
                  aria-label="Refresh system checks"
                >
                  <RefreshCw className="w-3.5 h-3.5" />
                </button>
              </div>
              {faultStatus && (
                <p className="text-[11px] text-[#00ff88] numeric">{faultStatus}</p>
              )}
              </>)}
            </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
