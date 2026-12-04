import React, { useEffect, useState } from "react";
import { Header } from "./components/Header";
import { Navigation, TabId } from "./components/Navigation";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { DashboardView } from "./features/dashboard/DashboardView";
import { NetworkView } from "./features/network/NetworkView";
import { PortsView } from "./features/ports/PortsView";
import { CleanerView } from "./features/cleaner/CleanerView";
import { DevToolsView } from "./features/devtools/DevToolsView";
import { AnalyticsView } from "./features/analytics/AnalyticsView";
import { PartitionView } from "./features/partition/PartitionView";
import { SettingsView } from "./features/settings/SettingsView";
import { useThemeStore } from "./store/themeStore";

export const App: React.FC = () => {
  const [activeTab, setActiveTab] = useState<TabId>("dashboard");
  const syncSystemTheme = useThemeStore((state) => state.syncSystemTheme);

  useEffect(() => {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
      return;
    }
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const listener = () => syncSystemTheme();
    media.addEventListener("change", listener);
    syncSystemTheme();
    return () => media.removeEventListener("change", listener);
  }, [syncSystemTheme]);

  return (
    <div className="min-h-screen bg-luminex-bg text-luminex-text flex font-sans selection:bg-luminex-accent selection:text-white">
      <Navigation activeTab={activeTab} onTabChange={setActiveTab} />

      <div className="min-w-0 flex-1 flex flex-col">
        <Header />

        <main className="flex-1 overflow-y-auto p-7 lg:p-9">
          <ErrorBoundary fallbackTitle="View could not be displayed">
            {activeTab === "dashboard" && <DashboardView />}
            {activeTab === "network" && <NetworkView />}
            {activeTab === "ports" && <PortsView />}
            {activeTab === "cleaner" && <CleanerView />}
            {activeTab === "devtools" && <DevToolsView />}
            {activeTab === "analytics" && <AnalyticsView />}
            {activeTab === "partition" && <PartitionView />}
            {activeTab === "settings" && <SettingsView />}
          </ErrorBoundary>
        </main>

        <footer className="px-7 py-2.5 border-t border-luminex-border bg-luminex-surface/70 flex items-center justify-between text-[11px] text-luminex-textMuted">
          <span>Luminex Core v0.1.0 · S09 Windows 11 UI Redesign</span>
          <span className="numeric">Tauri 2 · strict CSP · no backend changes</span>
        </footer>
      </div>
    </div>
  );
};

export default App;
