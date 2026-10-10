import React, { useEffect } from "react";
import { useSettingsStore } from "../../store/settingsStore";
import { useThemeStore, ThemeName } from "../../store/themeStore";
import { Sliders, Shield, Palette } from "lucide-react";

export const SettingsView: React.FC = () => {
  const { settings, loading, loadSettings, updateSetting } = useSettingsStore();
  const { theme, setTheme } = useThemeStore();

  useEffect(() => {
    void loadSettings();
  }, [loadSettings]);

  const handleToggle = async (key: string, currentValue: boolean) => {
    await updateSetting(key, (!currentValue).toString());
  };

  const handleThemeChange = async (newTheme: ThemeName) => {
    setTheme(newTheme);
    await updateSetting("theme", newTheme);
  };

  return (
    <div className="space-y-6 max-w-4xl">
      <div className="flex items-center space-x-2 text-xs font-mono text-luminex-accent mb-2">
        <Sliders className="w-4 h-4" />
        <span className="font-bold tracking-wider">SYSTEM CONFIGURATION & KILL-SWITCHES</span>
      </div>

      {loading && <p className="text-xs font-mono text-luminex-textMuted">Syncing configuration with SQLite...</p>}

      {/* Visual Identity Section */}
      <div className="p-5 rounded-lg border border-luminex-border bg-luminex-surface/60 space-y-4">
        <div className="flex items-center space-x-2 text-xs font-mono text-luminex-text">
          <Palette className="w-4 h-4 text-luminex-accent" />
          <span className="font-bold uppercase tracking-wider">Visual Identity Theme</span>
        </div>
        <p className="text-xs text-luminex-textMuted font-mono">
          Dynamic CSS variable engine. Switching themes changes UI tokens and SVG glows without app reload.
        </p>
        <div className="flex space-x-4">
          <button
            onClick={() => void handleThemeChange("luminex-emerald")}
            className={`flex items-center space-x-2 px-4 py-2 rounded border text-xs font-mono transition-all ${
              theme === "luminex-emerald"
                ? "border-[#00FF66] bg-[#00FF66]/10 text-[#00FF66]"
                : "border-luminex-border bg-luminex-surface text-luminex-textMuted hover:border-luminex-textMuted"
            }`}
          >
            <span className="w-2.5 h-2.5 rounded-full bg-[#00FF66]" />
            <span>LUMINEX EMERALD</span>
          </button>

          <button
            onClick={() => void handleThemeChange("luminex-orange")}
            className={`flex items-center space-x-2 px-4 py-2 rounded border text-xs font-mono transition-all ${
              theme === "luminex-orange"
                ? "border-[#FF6B00] bg-[#FF6B00]/10 text-[#FF6B00]"
                : "border-luminex-border bg-luminex-surface text-luminex-textMuted hover:border-luminex-textMuted"
            }`}
          >
            <span className="w-2.5 h-2.5 rounded-full bg-[#FF6B00]" />
            <span>CYBER ORANGE</span>
          </button>
        </div>
      </div>

      {/* Module Kill-Switches */}
      <div className="p-5 rounded-lg border border-luminex-border bg-luminex-surface/60 space-y-4">
        <div className="flex items-center space-x-2 text-xs font-mono text-luminex-text">
          <Shield className="w-4 h-4 text-luminex-accent" />
          <span className="font-bold uppercase tracking-wider">Module Runtime Kill-Switches</span>
        </div>
        <p className="text-xs text-luminex-textMuted font-mono">
          Every feature module can be disabled. Disabling a module cancels background tasks and drops Win32/SQLite handles for 0% idle overhead.
        </p>

        <div className="divide-y divide-luminex-border/30">
          {[
            { key: "enable_dummy_test", label: "Dummy Test Module (S00)", desc: "Fault injection proof module", val: settings.enable_dummy_test },
            { key: "enable_telemetry", label: "Hardware Telemetry (S01)", desc: "CPU, RAM, GPU and Thermal sensor polling", val: settings.enable_telemetry },
            { key: "enable_network_radar", label: "Network Radar Sentinel (S02)", desc: "De-duplicated bandwidth tracking & SQLite logging", val: settings.enable_network_radar },
            { key: "enable_port_hunter", label: "Zombie Port & Process Hunter (S03)", desc: "Active socket table inspection and process killer", val: settings.enable_port_hunter },
            { key: "enable_cleaner", label: "Developer Shield Cleaner (S04)", desc: "Allowlist junk cleaner with SDK protection", val: settings.enable_cleaner },
            { key: "enable_dev_toolkit", label: "Developer Toolkit (S05)", desc: "Node sweeper, PATH doctor, and hosts manager", val: settings.enable_dev_toolkit },
            { key: "enable_analytics", label: "Analytics & Intelligence (S06)", desc: "Historical rollup logging and database telemetry retention", val: settings.enable_analytics },
            { key: "enable_partitioner", label: "Safe Partition Engine (S08 - Gated)", desc: "Read-only partition layout analysis", val: settings.enable_partitioner },
            { key: "start_in_tray", label: "Start Minimized in System Tray", desc: "Launches without creating initial WebView window", val: settings.start_in_tray },
          ].map((item) => (
            <div key={item.key} className="flex items-center justify-between py-3 font-mono text-xs">
              <div>
                <div className="text-luminex-text font-bold">{item.label}</div>
                <div className="text-luminex-textMuted text-[11px]">{item.desc}</div>
              </div>

              <button
                onClick={() => void handleToggle(item.key, item.val)}
                className={`px-3 py-1 rounded border text-[11px] transition-all font-bold ${
                  item.val
                    ? "border-luminex-accent bg-luminex-accentDim text-luminex-accent"
                    : "border-luminex-border/60 bg-luminex-surface/40 text-luminex-textMuted"
                }`}
              >
                {item.val ? "ENABLED" : "DISABLED"}
              </button>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};
