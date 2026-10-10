import React, { useState } from "react";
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

export const App: React.FC = () => {
  const [activeTab, setActiveTab] = useState<TabId>("dashboard");

  return (
    <div className="min-h-screen bg-luminex-bg text-luminex-text flex flex-col font-sans selection:bg-luminex-accent selection:text-black">
      <Header />
      <Navigation activeTab={activeTab} onTabChange={setActiveTab} />

      <main className="flex-1 p-6 overflow-y-auto">
        <ErrorBoundary fallbackTitle="VIEW RENDER FAULT">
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

      <footer className="px-6 py-2 border-t border-luminex-border/30 bg-luminex-surface/20 flex items-center justify-between text-[11px] font-mono text-luminex-textMuted">
        <span>LUMINEX CORE v0.1.0 • SLICE S08 TIER 0 READ-ONLY PARTITION ENGINE</span>
        <span>STANDALONE TAURI 2 • ZERO UNWRAP RUST</span>
      </footer>
    </div>
  );
};

export default App;
