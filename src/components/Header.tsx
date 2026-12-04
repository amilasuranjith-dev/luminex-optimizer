import React from "react";
import { Maximize2, Minus, ShieldCheck, X } from "lucide-react";

export const Header: React.FC = () => {
  const handleWindowAction = async (
    action: "minimize" | "maximize" | "close" | "drag"
  ) => {
    if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) {
      return;
    }
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      const appWindow = getCurrentWindow();
      if (action === "drag") {
        await appWindow.startDragging();
      } else if (action === "minimize") {
        await appWindow.minimize();
      } else if (action === "maximize") {
        await appWindow.toggleMaximize();
      } else {
        await appWindow.close();
      }
    } catch {
      // Ignore outside Tauri runtime
    }
  };

  const handleTitlebarMouseDown = (e: React.MouseEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    if (e.detail === 2) {
      void handleWindowAction("maximize");
    } else {
      void handleWindowAction("drag");
    }
  };

  return (
    <header className="h-14 shrink-0 border-b border-emerald-500/20 bg-[#070d16]/85 backdrop-blur-xl flex items-center justify-between">
      <div
        data-tauri-drag-region
        onMouseDown={handleTitlebarMouseDown}
        className="flex flex-1 h-full min-w-0 items-center justify-between pl-6 pr-4 cursor-default select-none"
      >
        <div className="flex min-w-0 items-center gap-3 pointer-events-none">
          <div className="w-8 h-8 rounded-lg border border-emerald-400/35 bg-emerald-500/10 shadow-glow flex items-center justify-center">
            <ShieldCheck className="w-5 h-5 text-[#00ff88]" aria-hidden="true" />
          </div>
          <div className="min-w-0">
            <h1 className="text-sm font-semibold text-luminex-text leading-tight tracking-tight">
              Luminex Optimizer
            </h1>
            <p className="text-[11px] text-luminex-textMuted truncate">
              Cyber-Emerald Hardware &amp; Developer Command Center
            </p>
          </div>
        </div>

        <div className="hidden sm:flex items-center gap-2 rounded-full border border-emerald-500/25 bg-emerald-500/10 px-3 py-1 text-[11px] font-medium text-[#00ff88] numeric pointer-events-none">
          <span className="h-1.5 w-1.5 rounded-full bg-[#00ff88] shadow-[0_0_8px_#00ff88]" />
          <span>HUD DARK</span>
        </div>
      </div>

      <div className="flex h-full items-center shrink-0">
        <button
          type="button"
          aria-label="Minimize window"
          title="Minimize"
          onClick={() => void handleWindowAction("minimize")}
          className="h-full w-12 grid place-items-center text-luminex-textMuted hover:bg-luminex-panelHover hover:text-luminex-text"
        >
          <Minus className="w-4 h-4" aria-hidden="true" />
        </button>
        <button
          type="button"
          aria-label="Maximize window"
          title="Maximize"
          onClick={() => void handleWindowAction("maximize")}
          className="h-full w-12 grid place-items-center text-luminex-textMuted hover:bg-luminex-panelHover hover:text-luminex-text"
        >
          <Maximize2 className="w-3.5 h-3.5" aria-hidden="true" />
        </button>
        <button
          type="button"
          aria-label="Close window"
          title="Close"
          onClick={() => void handleWindowAction("close")}
          className="h-full w-12 grid place-items-center text-luminex-textMuted hover:bg-red-600 hover:text-white"
        >
          <X className="w-4 h-4" aria-hidden="true" />
        </button>
      </div>
    </header>
  );
};
