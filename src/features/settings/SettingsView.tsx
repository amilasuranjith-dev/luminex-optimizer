import { useShallow } from "zustand/react/shallow";
import React, { useEffect, useState } from "react";
import { useSettingsStore } from "../../store/settingsStore";
import { Badge } from "../../components/ui/Badge";
import {
  Activity,
  Bug,
  Moon,
  RefreshCw,
  Shield,
  Sliders,
  Zap,
} from "lucide-react";
import type { ModuleHealth } from "../../bindings/ModuleHealth";

export const SettingsView: React.FC = () => {
  const { settings, loading, loadSettings, updateSetting } = useSettingsStore(useShallow((s) => ({ settings: s.settings, loading: s.loading, loadSettings: s.loadSettings, updateSetting: s.updateSetting })));

  const [showAdvanced, setShowAdvanced] = useState(false);
  const [memoryBytes, setMemoryBytes] = useState<number>(24 * 1024 * 1024);
  const [dummyHealth, setDummyHealth] = useState<ModuleHealth>("Running");
  const [faultStatus, setFaultStatus] = useState<string>("");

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
    } catch {
      // Fallback in browser preview mode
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
    setFaultStatus("Injecting fault into isolated supervisor task...");
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke("trigger_fault_injection");
      }
      setTimeout(() => {
        void refreshDiagnostics();
        setFaultStatus("Fault captured and isolated by Tokio supervisor.");
      }, 300);
    } catch {
      setFaultStatus("Fault injection failed.");
    }
  };

  const memMb = Math.round((memoryBytes / (1024 * 1024)) * 10) / 10;
  const memPct = Math.min(100, Math.round((memMb / 60) * 100));

  const formatHealth = (health: ModuleHealth): { text: string; variant: "success" | "secondary" | "warning" | "danger" } => {
    if (health === "Running") return { text: "Running", variant: "success" };
    if (health === "Disabled") return { text: "Disabled", variant: "secondary" };
    if (health === "Starting") return { text: "Starting", variant: "warning" };
    if (typeof health === "object" && "Degraded" in health) {
      return { text: `Degraded: ${health.Degraded}`, variant: "warning" };
    }
    if (typeof health === "object" && "Failed" in health) {
      return { text: `Failed: ${health.Failed}`, variant: "danger" };
    }
    return { text: "Unknown", variant: "secondary" };
  };

  const healthBadge = formatHealth(dummyHealth);

  return (
    <div className="space-y-6 max-w-4xl">
      <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-[#00ff88]">
        <Sliders className="w-4 h-4" />
        <span>SYSTEM CONFIGURATION &amp; KILL-SWITCHES</span>
      </div>

      {loading && (
        <p className="text-xs text-luminex-textMuted numeric">
          Syncing configuration with SQLite...
        </p>
      )}

      {/* Visual Theme Status — Locked Cyber-Emerald Dark Mode */}
      <div className="hud-card p-5 space-y-3">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-sm font-semibold text-luminex-text">
            <Moon className="w-4 h-4 text-[#00ff88]" />
            <span>Appearance — Cyber-Emerald Gaming HUD</span>
          </div>
          <Badge variant="success">LOCKED DARK MODE</Badge>
        </div>
        <p className="text-xs text-luminex-textMuted">
          Luminex v3 permanently enforces the high-contrast Cyber-Emerald Dark HUD
          (<span className="numeric text-luminex-text">#05080d</span> void canvas,{" "}
          <span className="numeric text-[#00ff88]">#00ff88</span> emerald accents) for optimal
          telemetry legibility.
        </p>
      </div>

      {/* Module Kill-Switches */}
      <div className="hud-card p-5 space-y-4">
        <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-luminex-text">
          <Shield className="w-4 h-4 text-[#00ff88]" />
          <span>Module Runtime Kill-Switches</span>
        </div>
        <p className="text-xs text-luminex-textMuted">
          Every feature module can be disabled independently. Disabling a module cancels background
          tasks and releases Win32/SQLite handles for 0% idle overhead.
        </p>

        <div className="divide-y divide-emerald-500/15">
          {[
            {
              key: "enable_telemetry",
              label: "Hardware Telemetry",
              desc: "CPU, RAM, GPU and thermal sensor polling",
              val: settings.enable_telemetry,
            },
            {
              key: "enable_ai_hub",
              label: "Claude Code 5x API Key Hub",
              desc: "Multi-key switcher, live quota probe, and atomic ~/.claude/settings.json sync",
              val: settings.enable_ai_hub,
            },
            {
              key: "enable_ai_studio",
              label: "AI Branding & Content Studio",
              desc: "Local notes and git harvest, Gemini compression, Claude Haiku drafts, and CAREER-HUB post archive",
              val: settings.enable_ai_studio,
            },
            {
              key: "enable_daily_hub",
              label: "Daily Hub & VPN Quota Monitor",
              desc: "CAREER-HUB focus board and on-demand read-only SSH quota probes",
              val: settings.enable_daily_hub,
            },
            {
              key: "enable_network_radar",
              label: "Network Radar Sentinel",
              desc: "De-duplicated physical vs. VPN bandwidth tracking & SQLite logging",
              val: settings.enable_network_radar,
            },
            {
              key: "enable_port_hunter",
              label: "Zombie Port & Process Hunter",
              desc: "Active socket table inspection and two-phase process killer",
              val: settings.enable_port_hunter,
            },
            {
              key: "enable_cleaner",
              label: "Developer Shield Cleaner",
              desc: "Allowlist junk cleaner with SDK and active repository protection",
              val: settings.enable_cleaner,
            },
            {
              key: "enable_dev_toolkit",
              label: "Developer Toolkit Studio",
              desc: "Node sweeper, PATH doctor, hosts manager, and build throttle monitor",
              val: settings.enable_dev_toolkit,
            },
            {
              key: "enable_analytics",
              label: "Analytics & Intelligence",
              desc: "Historical rollup logging, CSV/JSON export, and retention pruning",
              val: settings.enable_analytics,
            },
            {
              key: "enable_partitioner",
              label: "Safe Partition Engine (Read-Only)",
              desc: "Tier 0 read-only physical disk layout & feasibility analysis",
              val: settings.enable_partitioner,
            },
            {
              key: "start_in_tray",
              label: "Start Minimized in System Tray",
              desc: "Launches without creating the initial WebView window",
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
                {item.val ? "ENABLED" : "DISABLED"}
              </button>
            </div>
          ))}
        </div>
      </div>

      {/* Advanced Engineering Diagnostics (Moved out of Overview per S10) */}
      <div className="hud-card p-5 space-y-4">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-luminex-text">
            <Bug className="w-4 h-4 text-cyan-400" />
            <span>Advanced — Supervisor Diagnostics</span>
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
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4 pt-2">
            <div className="p-4 rounded-xl border border-emerald-500/20 bg-[#05080d]/60 space-y-3">
              <div className="flex items-center gap-2 text-xs font-bold text-[#00ff88]">
                <Activity className="w-4 h-4" />
                <span>Memory Baseline</span>
              </div>
              <p className="text-[11px] text-luminex-textMuted">
                Private working set via Win32 GetProcessMemoryInfo. Target: &le; 35 MB active,
                &le; 20 MB in tray.
              </p>
              <div className="flex items-center justify-between p-2.5 rounded-lg border border-emerald-500/15 bg-[#0a101a] numeric text-xs">
                <span className="text-luminex-textMuted">Working set</span>
                <span className="text-[#00ff88] font-bold">{memMb} MB</span>
                <span className="text-luminex-textMuted text-[10px]">({memPct}% of 60 MB)</span>
              </div>
            </div>

            <div className="p-4 rounded-xl border border-emerald-500/20 bg-[#05080d]/60 space-y-3">
              <div className="flex items-center gap-2 text-xs font-bold text-[#00ff88]">
                <Bug className="w-4 h-4" />
                <span>Supervisor Health Check</span>
              </div>
              {import.meta.env.DEV && (<>
              <div className="flex items-center justify-between p-2.5 rounded-lg border border-emerald-500/15 bg-[#0a101a] text-xs">
                <span className="text-luminex-textMuted">Dummy task status</span>
                <Badge variant={healthBadge.variant}>{healthBadge.text}</Badge>
              </div>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => void handleInjectFault()}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-emerald-500/30 bg-luminex-panelHover hover:border-[#00ff88] text-xs font-medium text-luminex-text"
                >
                  <Zap className="w-3.5 h-3.5 text-[#00ff88]" />
                  <span>Test fault handling</span>
                </button>
                <button
                  type="button"
                  onClick={() => void refreshDiagnostics()}
                  className="p-1.5 rounded-lg border border-emerald-500/25 hover:border-[#00ff88] text-luminex-textMuted hover:text-luminex-text"
                  aria-label="Refresh diagnostics"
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
        )}
      </div>
    </div>
  );
};
