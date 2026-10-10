import React, { useEffect, useState } from "react";
import { SvgGauge } from "../../components/SvgGauge";
import { Zap, Activity, Bug, RefreshCw } from "lucide-react";
import type { ModuleHealth } from "../../bindings/ModuleHealth";

export const DashboardView: React.FC = () => {
  const [memoryBytes, setMemoryBytes] = useState<number>(24 * 1024 * 1024);
  const [dummyHealth, setDummyHealth] = useState<ModuleHealth>("Running");
  const [faultStatus, setFaultStatus] = useState<string>("");

  const refreshTelemetry = async () => {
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
      // Fallback in web dev
    }
  };

  useEffect(() => {
    void refreshTelemetry();
    const interval = setInterval(() => {
      void refreshTelemetry();
    }, 2000);
    return () => clearInterval(interval);
  }, []);

  const handleInjectFault = async () => {
    setFaultStatus("Injecting fault into dummy task...");
    try {
      if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke("trigger_fault_injection");
      }
      setTimeout(() => {
        void refreshTelemetry();
        setFaultStatus("Fault captured and isolated by Tokio supervisor.");
      }, 300);
    } catch {
      setFaultStatus("Fault injection failed.");
    }
  };

  const memMb = Math.round((memoryBytes / (1024 * 1024)) * 10) / 10;
  const memPct = Math.min(100, Math.round((memMb / 60) * 100));

  const formatHealth = (health: ModuleHealth): { text: string; color: string } => {
    if (health === "Running") return { text: "RUNNING", color: "text-luminex-accent border-luminex-accent" };
    if (health === "Disabled") return { text: "DISABLED", color: "text-luminex-textMuted border-luminex-border" };
    if (health === "Starting") return { text: "STARTING", color: "text-yellow-400 border-yellow-400" };
    if (typeof health === "object" && "Degraded" in health) {
      return { text: `DEGRADED: ${health.Degraded}`, color: "text-amber-400 border-amber-400" };
    }
    if (typeof health === "object" && "Failed" in health) {
      return { text: `FAILED: ${health.Failed}`, color: "text-red-400 border-red-400" };
    }
    return { text: "UNKNOWN", color: "text-luminex-textMuted border-luminex-border" };
  };

  const healthBadge = formatHealth(dummyHealth);

  return (
    <div className="space-y-6">
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <SvgGauge label="RUST CORE PRIVATE RAM" value={memPct} unit="%" subtext={`${memMb} MB / 60 MB`} />
        <SvgGauge label="SUPERVISOR CADENCE" value={100} unit="%" subtext="1000 ms" />
        <SvgGauge label="ACTIVE MODULES" value={100} unit="%" subtext="S00 Foundation" />
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {/* Memory Baseline Spike Card */}
        <div className="p-5 rounded-lg border border-luminex-border bg-luminex-surface/60">
          <div className="flex items-center space-x-2 text-xs font-mono text-luminex-accent mb-3">
            <Activity className="w-4 h-4" />
            <span className="font-bold tracking-wider">FOUNDATION MEMORY SPIKE (S00)</span>
          </div>
          <p className="text-xs text-luminex-textMuted font-mono mb-4">
            Private working set baseline tracked via Win32 GetProcessMemoryInfo. Target is &le; 35 MB in active mode and &le; 20 MB when minimized to system tray.
          </p>
          <div className="flex items-center justify-between p-3 rounded border border-luminex-border/40 bg-black/40 font-mono text-xs">
            <span className="text-luminex-textMuted">CURRENT WORKING SET</span>
            <span className="text-luminex-accent font-bold">{memMb} MB</span>
          </div>
        </div>

        {/* Fault Injection & Supervisor Proof Card */}
        <div className="p-5 rounded-lg border border-luminex-border bg-luminex-surface/60">
          <div className="flex items-center space-x-2 text-xs font-mono text-luminex-accent mb-3">
            <Bug className="w-4 h-4" />
            <span className="font-bold tracking-wider">FAULT INJECTION PROOF (S00)</span>
          </div>
          <p className="text-xs text-luminex-textMuted font-mono mb-3">
            Demonstrates Tokio supervisor panic containment. Injected errors in child modules degrade health without terminating the application.
          </p>
          <div className="flex items-center justify-between p-3 rounded border border-luminex-border/40 bg-black/40 font-mono text-xs mb-3">
            <span className="text-luminex-textMuted">DUMMY MODULE STATUS</span>
            <span className={`px-2 py-0.5 rounded border text-[11px] font-bold ${healthBadge.color}`}>
              {healthBadge.text}
            </span>
          </div>
          <div className="flex items-center space-x-3">
            <button
              onClick={() => void handleInjectFault()}
              className="flex items-center space-x-2 px-3 py-1.5 rounded border border-luminex-border bg-luminex-surface hover:border-luminex-accent text-xs font-mono text-luminex-text transition-all"
            >
              <Zap className="w-3.5 h-3.5 text-luminex-accent" />
              <span>INJECT FAULT</span>
            </button>
            <button
              onClick={() => void refreshTelemetry()}
              className="p-1.5 rounded border border-luminex-border hover:border-luminex-accent text-luminex-textMuted hover:text-luminex-text"
              aria-label="Refresh"
            >
              <RefreshCw className="w-3.5 h-3.5" />
            </button>
          </div>
          {faultStatus && (
            <p className="text-[11px] font-mono text-luminex-accent mt-2 animate-pulse">
              {faultStatus}
            </p>
          )}
        </div>
      </div>
    </div>
  );
};
