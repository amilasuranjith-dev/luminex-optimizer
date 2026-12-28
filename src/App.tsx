import React, { useEffect, useState } from "react";
import { Header } from "./components/Header";
import { Navigation, TabId } from "./components/Navigation";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { DashboardView } from "./features/dashboard/DashboardView";
import { AiHubView } from "./features/ai-hub/AiHubView";
import { NetworkView } from "./features/network/NetworkView";
import { PortsView } from "./features/ports/PortsView";
import { CleanerView } from "./features/cleaner/CleanerView";
import { DevToolsView } from "./features/devtools/DevToolsView";
import { AnalyticsView } from "./features/analytics/AnalyticsView";
import { PartitionView } from "./features/partition/PartitionView";
import { SettingsView } from "./features/settings/SettingsView";
import { AiStudioView } from "./features/ai-studio/AiStudioView";
import { DailyHubView } from "./features/daily-hub/DailyHubView";
import { useThemeStore } from "./store/themeStore";
import { useSettingsStore } from "./store/settingsStore";

export const App: React.FC = () => {
  const [activeTab, setActiveTab] = useState<TabId>("dashboard");
  const syncSystemTheme = useThemeStore((state) => state.syncSystemTheme);
  const loadSettings = useSettingsStore((state) => state.loadSettings);

  useEffect(() => {
    syncSystemTheme();
  }, [syncSystemTheme]);

  useEffect(() => {
    // Load persisted kill-switches before any feature view renders its enabled state.
    void loadSettings();
  }, [loadSettings]);

  return (
    <div className="min-h-screen hud-canvas text-luminex-text flex font-sans selection:bg-[#00ff88]/30 selection:text-[#00ff88]">
      <Navigation activeTab={activeTab} onTabChange={setActiveTab} />

      <div className="min-w-0 flex-1 flex flex-col">
        <Header />

        <main className="flex-1 overflow-y-auto p-6 lg:p-8">
          <ErrorBoundary fallbackTitle="This page could not be shown">
            {activeTab === "dashboard" && <DashboardView />}
            {activeTab === "ai-hub" && <AiHubView />}
            {activeTab === "network" && <NetworkView />}
            {activeTab === "ports" && <PortsView />}
            {activeTab === "cleaner" && <CleanerView />}
            {activeTab === "devtools" && <DevToolsView />}
            {activeTab === "analytics" && <AnalyticsView />}
            {activeTab === "partition" && <PartitionView />}
            {activeTab === "ai-studio" && <AiStudioView />}
            {activeTab === "daily-hub" && (
              <ErrorBoundary fallbackTitle="My Day could not be shown">
                <DailyHubView />
              </ErrorBoundary>
            )}
            {activeTab === "settings" && <SettingsView />}
          </ErrorBoundary>
        </main>

        <footer className="px-6 py-2 border-t border-emerald-500/20 bg-[#060b13]/85 flex items-center justify-between text-[11px] text-luminex-textMuted">
          <span>Luminex Optimizer v3.0 · PC and project tools</span>
          <span className="numeric text-emerald-400/80">Windows desktop app</span>
        </footer>
      </div>
    </div>
  );
};

export default App;
