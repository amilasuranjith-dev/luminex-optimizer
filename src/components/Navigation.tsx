import React from "react";
import { useShallow } from "zustand/react/shallow";
import {
  LayoutDashboard,
  KeyRound,
  Sliders,
  Radio,
  Cpu,
  Trash2,
  Wrench,
  BarChart3,
  HardDrive,
  Sparkles,
  CalendarDays,
} from "lucide-react";
import { useAiHubStore } from "../store/aiHubStore";
import { useSettingsStore } from "../store/settingsStore";

export type TabId =
  | "dashboard"
  | "ai-hub"
  | "settings"
  | "telemetry"
  | "network"
  | "ports"
  | "cleaner"
  | "devtools"
  | "analytics"
  | "partition"
  | "ai-studio"
  | "daily-hub";

interface NavigationProps {
  activeTab: TabId;
  onTabChange: (tab: TabId) => void;
}

interface NavTab {
  id: TabId;
  label: string;
  icon: React.ComponentType<{ className?: string }>;
  enabled: boolean;
  badge?: string;
}

export const Navigation: React.FC<NavigationProps> = ({ activeTab, onTabChange }) => {
  const keyCount = useAiHubStore((s) => s.keys.length);
  const { settings } = useSettingsStore(
    useShallow((s) => ({ settings: s.settings }))
  );

  const activeModuleCount = [
    settings.enable_telemetry,
    settings.enable_network_radar,
    settings.enable_port_hunter,
    settings.enable_cleaner,
    settings.enable_dev_toolkit,
    settings.enable_analytics,
    settings.enable_partitioner,
    settings.enable_ai_hub,
    settings.enable_ai_studio,
    settings.enable_daily_hub,
  ].filter(Boolean).length;

  const tabs: NavTab[] = [
    { id: "dashboard", label: "Overview", icon: LayoutDashboard, enabled: true },
    {
      id: "ai-hub",
      label: "AI Keys",
      icon: KeyRound,
      enabled: true,
      badge: keyCount > 0 ? String(keyCount) : undefined,
    },
    { id: "network", label: "Internet Use", icon: Radio, enabled: true },
    { id: "ports", label: "Connections", icon: Cpu, enabled: true },
    { id: "cleaner", label: "Clean Up", icon: Trash2, enabled: true },
    { id: "devtools", label: "Project Tools", icon: Wrench, enabled: true },
    { id: "analytics", label: "History", icon: BarChart3, enabled: true },
    { id: "partition", label: "Drive Info", icon: HardDrive, enabled: true },
    { id: "ai-studio", label: "Writing Studio", icon: Sparkles, enabled: true },
    { id: "daily-hub", label: "My Day", icon: CalendarDays, enabled: true },
    { id: "settings", label: "Settings", icon: Sliders, enabled: true },
  ];

  return (
    <aside className="w-60 shrink-0 border-r border-emerald-500/20 bg-[#060b13]/90 backdrop-blur-xl flex flex-col">
      <div
        data-tauri-drag-region
        onMouseDown={async (e) => {
          if (e.button !== 0 || typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) {
            return;
          }
          try {
            const { getCurrentWindow } = await import("@tauri-apps/api/window");
            if (e.detail === 2) {
              await getCurrentWindow().toggleMaximize();
            } else {
              await getCurrentWindow().startDragging();
            }
          } catch {
            // Ignore outside Tauri runtime
          }
        }}
        className="h-14 px-5 flex items-center border-b border-emerald-500/20 select-none"
      >
        <div className="pointer-events-none">
          <div className="text-sm font-bold tracking-wider uppercase text-[#00ff88] hud-glow-text">
            LUMINEX <span className="text-luminex-text font-medium">V3</span>
          </div>
          <div className="text-[11px] text-luminex-textMuted">PC tools</div>
        </div>
      </div>
      <nav className="flex-1 p-3 space-y-1" aria-label="Main menu">
        {tabs.map((tab) => {
          const Icon = tab.icon;
          const isActive = activeTab === tab.id;

          return (
            <button
              key={tab.id}
              onClick={() => tab.enabled && onTabChange(tab.id)}
              disabled={!tab.enabled}
              className={`relative w-full flex items-center gap-3 px-3 py-2.5 rounded-lg text-sm font-medium transition-all border ${
                isActive
                  ? "text-[#00ff88] bg-emerald-500/12 border-emerald-400/35 shadow-glow"
                  : tab.enabled
                  ? "text-luminex-textMuted border-transparent hover:text-luminex-text hover:bg-luminex-panelHover hover:border-emerald-500/20"
                  : "text-luminex-textMuted/40 border-transparent cursor-not-allowed"
              }`}
            >
              {isActive && (
                <span className="absolute left-0 top-2 bottom-2 w-1 rounded-r-full bg-[#00ff88] shadow-[0_0_10px_#00ff88]" />
              )}
              <Icon
                className={`w-4 h-4 ${isActive ? "text-[#00ff88]" : ""}`}
                aria-hidden="true"
              />
              <span className="truncate">{tab.label}</span>
              {tab.badge && (
                <span className="ml-auto text-[10px] px-1.5 py-0.5 rounded-md border border-emerald-400/35 bg-emerald-500/10 text-[#00ff88] numeric">
                  {tab.badge}
                </span>
              )}
            </button>
          );
        })}
      </nav>
      <div className="p-4 border-t border-emerald-500/20 text-xs text-luminex-textMuted">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <span
              className={`w-2 h-2 rounded-full ${
                activeModuleCount > 0
                  ? "bg-[#00ff88] shadow-[0_0_8px_#00ff88]"
                  : "bg-slate-500"
              }`}
            />
            <span className="font-medium text-luminex-text">
              {activeModuleCount > 0 ? `${activeModuleCount} active` : "Standby"}
            </span>
          </div>
          <span className="numeric text-[10px] text-emerald-400/80">
            {settings.enable_cleaner ? "SHIELD ON" : "SHIELD OFF"}
          </span>
        </div>
      </div>
    </aside>
  );
};
