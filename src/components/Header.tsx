import React from "react";
import { Maximize2, Minus, Moon, Monitor, ShieldCheck, Sun, X } from "lucide-react";
import { useThemeStore } from "../store/themeStore";

export const Header: React.FC = () => {
  const { theme, resolvedTheme, toggleTheme } = useThemeStore();

  const handleWindowAction = async (action: "minimize" | "maximize" | "close") => {
    if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) {
      return;
    }
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    const appWindow = getCurrentWindow();
    if (action === "minimize") {
      await appWindow.minimize();
    } else if (action === "maximize") {
      await appWindow.toggleMaximize();
    } else {
      await appWindow.close();
    }
  };

  const ThemeIcon = theme === "system" ? Monitor : resolvedTheme === "dark" ? Moon : Sun;

  return (
    <header
      data-tauri-drag-region
      className="h-16 shrink-0 border-b border-luminex-border bg-luminex-surface/85 backdrop-blur-xl flex items-center justify-between pl-6"
    >
      <div data-tauri-drag-region className="flex min-w-0 items-center gap-3">
        <div className="w-9 h-9 rounded-xl border border-luminex-border bg-luminex-accentDim flex items-center justify-center shadow-soft">
          <ShieldCheck className="w-5 h-5 text-luminex-accent" aria-hidden="true" />
        </div>
        <div data-tauri-drag-region className="min-w-0">
          <h1 className="text-base font-semibold text-luminex-text leading-tight">
            Luminex Optimizer
          </h1>
          <p className="text-xs text-luminex-textMuted truncate">
            Developer device suite for Windows
          </p>
        </div>
      </div>

      <div className="flex h-full items-center">
        <button
          onClick={toggleTheme}
          aria-label="Toggle theme"
          title="Toggle theme"
          className="mr-3 flex items-center gap-2 px-3 py-2 rounded-xl border border-luminex-border bg-luminex-surface hover:border-luminex-accent text-xs font-medium text-luminex-text shadow-sm"
        >
          <ThemeIcon className="w-4 h-4 text-luminex-accent" aria-hidden="true" />
          <span className="capitalize">{theme}</span>
        </button>

        <button
          type="button"
          aria-label="Minimize window"
          title="Minimize"
          onClick={() => void handleWindowAction("minimize")}
          className="h-full w-12 grid place-items-center text-luminex-textMuted hover:bg-luminex-surfaceRaised hover:text-luminex-text"
        >
          <Minus className="w-4 h-4" aria-hidden="true" />
        </button>
        <button
          type="button"
          aria-label="Maximize window"
          title="Maximize"
          onClick={() => void handleWindowAction("maximize")}
          className="h-full w-12 grid place-items-center text-luminex-textMuted hover:bg-luminex-surfaceRaised hover:text-luminex-text"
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
