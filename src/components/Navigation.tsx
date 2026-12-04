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
    <aside className="w-60 shrink-0 border-r border-luminex-border bg-luminex-surface/75 backdrop-blur-xl flex flex-col">
      <div className="h-16 px-5 flex items-center border-b border-luminex-border">
        <div>
          <div className="text-sm font-semibold tracking-tight text-luminex-text">Luminex</div>
          <div className="text-[11px] text-luminex-textMuted">Developer workspace</div>
        </div>
      </div>
      <nav className="flex-1 p-3 space-y-1.5" aria-label="Primary">
      {tabs.map((tab) => {
        const Icon = tab.icon;
        const isActive = activeTab === tab.id;

        return (
          <button
            key={tab.id}
            onClick={() => tab.enabled && onTabChange(tab.id)}
            disabled={!tab.enabled}
            className={`relative w-full flex items-center gap-3 px-3 py-2.5 rounded-lg text-sm font-medium transition-all ${
              isActive
                ? "text-luminex-text bg-luminex-accentDim shadow-sm"
                : tab.enabled
                ? "text-luminex-textMuted hover:text-luminex-text hover:bg-luminex-surfaceRaised"
                : "text-luminex-textMuted/40 cursor-not-allowed"
            }`}
          >
            {isActive && (
              <span className="absolute left-0 top-2 bottom-2 w-1 rounded-r-full bg-luminex-accent" />
            )}
            <Icon className={`w-4 h-4 ${isActive ? "text-luminex-accent" : ""}`} aria-hidden="true" />
            <span className="truncate">{tab.label}</span>
            {tab.slice && (
              <span className="ml-auto text-[10px] px-1.5 py-0.5 rounded-md border border-luminex-border text-luminex-textMuted">
                {tab.slice}
              </span>
            )}
          </button>
        );
      })}
      </nav>
      <div className="p-4 border-t border-luminex-border text-xs text-luminex-textMuted">
        <div className="flex items-center gap-2">
          <span className="w-2 h-2 rounded-full bg-luminex-accent" />
          <span>Ready</span>
        </div>
      </div>
    </aside>
  );
};
