import { LayoutDashboard, Sliders, Radio, Cpu, Trash2, Wrench, BarChart3, HardDrive } from "lucide-react";

export type TabId = "dashboard" | "settings" | "telemetry" | "network" | "ports" | "cleaner" | "devtools" | "analytics" | "partition";

interface NavigationProps {
  activeTab: TabId;
  onTabChange: (tab: TabId) => void;
}

interface NavTab {
  id: TabId;
  label: string;
  icon: React.ComponentType<{ className?: string }>;
  enabled: boolean;
  slice?: string;
}

export const Navigation: React.FC<NavigationProps> = ({ activeTab, onTabChange }) => {
  const tabs: NavTab[] = [
    { id: "dashboard", label: "Overview", icon: LayoutDashboard, enabled: true },
    { id: "network", label: "Network Radar", icon: Radio, enabled: true },
    { id: "ports", label: "Port Hunter", icon: Cpu, enabled: true },
    { id: "cleaner", label: "Cleaner", icon: Trash2, enabled: true },
    { id: "devtools", label: "Dev Tools", icon: Wrench, enabled: true },
    { id: "analytics", label: "Analytics", icon: BarChart3, enabled: true },
    { id: "partition", label: "Partition", icon: HardDrive, enabled: true, slice: "S08" },
    { id: "settings", label: "Settings", icon: Sliders, enabled: true },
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
