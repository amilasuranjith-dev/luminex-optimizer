import React, { useEffect } from "react";
import { useSettingsStore } from "../../store/settingsStore";
import { useThemeStore, ThemeName } from "../../store/themeStore";
import { Monitor, Moon, Shield, Sliders, Sun } from "lucide-react";

export const SettingsView: React.FC = () => {
  const { settings, loading, loadSettings, updateSetting } = useSettingsStore();
  const { theme, resolvedTheme, setTheme } = useThemeStore();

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
      <div className="p-5 rounded-[14px] border border-luminex-border bg-luminex-surface/80 shadow-card space-y-4">
        <div className="flex items-center space-x-2 text-sm font-semibold text-luminex-text">
          <Monitor className="w-4 h-4 text-luminex-accent" />
          <span>Appearance</span>
        </div>
        <p className="text-sm text-luminex-textMuted">
          Follows Windows by default, with light and dark overrides. Emerald and orange are reserved for highlights and charts.
        </p>
        <div className="inline-flex rounded-xl border border-luminex-border bg-luminex-surface p-1">
          {[
            { id: "system" as ThemeName, label: "System", icon: Monitor },
            { id: "light" as ThemeName, label: "Light", icon: Sun },
            { id: "dark" as ThemeName, label: "Dark", icon: Moon },
          ].map((option) => {
            const Icon = option.icon;
            return (
              <button
                key={option.id}
                onClick={() => void handleThemeChange(option.id)}
                className={`flex items-center gap-2 px-4 py-2 rounded-lg text-sm font-medium transition-all ${
                  theme === option.id
                    ? "bg-luminex-accentDim text-luminex-text shadow-sm"
                    : "text-luminex-textMuted hover:text-luminex-text"
                }`}
              >
                <Icon className="w-4 h-4 text-luminex-accent" />
                <span>{option.label}</span>
              </button>
            );
          })}
        </div>
        <p className="text-xs text-luminex-textMuted">
          Current resolved theme: <span className="numeric text-luminex-text">{resolvedTheme}</span>
        </p>
      </div>

      {/* Module Kill-Switches */}
      <div className="p-5 rounded-[14px] border border-luminex-border bg-luminex-surface/80 shadow-card space-y-4">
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
