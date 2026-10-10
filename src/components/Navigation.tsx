import React from "react";
import { LayoutDashboard, Sliders, Activity, Radio, Cpu, Trash2, Wrench } from "lucide-react";

export type TabId = "dashboard" | "settings" | "telemetry" | "network" | "ports" | "cleaner" | "devtools";

interface NavigationProps {
  activeTab: TabId;
  onTabChange: (tab: TabId) => void;
}

export const Navigation: React.FC<NavigationProps> = ({ activeTab, onTabChange }) => {
  const tabs = [
    { id: "dashboard" as TabId, label: "Overview", icon: LayoutDashboard, enabled: true },
    { id: "telemetry" as TabId, label: "Telemetry", icon: Activity, enabled: false, slice: "S01" },
    { id: "network" as TabId, label: "Network", icon: Radio, enabled: false, slice: "S02" },
    { id: "ports" as TabId, label: "Ports", icon: Cpu, enabled: false, slice: "S03" },
    { id: "cleaner" as TabId, label: "Cleaner", icon: Trash2, enabled: false, slice: "S04" },
    { id: "devtools" as TabId, label: "Dev Tools", icon: Wrench, enabled: false, slice: "S05" },
    { id: "settings" as TabId, label: "Settings", icon: Sliders, enabled: true },
  ];

  return (
    <nav className="flex space-x-1 px-6 pt-3 border-b border-luminex-border bg-luminex-surface/40">
      {tabs.map((tab) => {
        const Icon = tab.icon;
        const isActive = activeTab === tab.id;

        return (
          <button
            key={tab.id}
            onClick={() => tab.enabled && onTabChange(tab.id)}
            disabled={!tab.enabled}
            className={`flex items-center space-x-2 px-4 py-2.5 text-xs font-mono border-b-2 transition-all ${
              isActive
                ? "border-luminex-accent text-luminex-accent bg-luminex-accentDim/30"
                : tab.enabled
                ? "border-transparent text-luminex-textMuted hover:text-luminex-text hover:border-luminex-border"
                : "border-transparent text-luminex-textMuted/40 cursor-not-allowed"
            }`}
          >
            <Icon className="w-4 h-4" />
            <span>{tab.label}</span>
            {tab.slice && (
              <span className="text-[10px] px-1 py-0.2 rounded border border-luminex-border/40 text-luminex-textMuted/50">
                {tab.slice}
              </span>
            )}
          </button>
        );
      })}
    </nav>
  );
};
