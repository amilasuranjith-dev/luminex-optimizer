import React from "react";
import { ShieldCheck, Palette } from "lucide-react";
import { useThemeStore } from "../store/themeStore";

export const Header: React.FC = () => {
  const { theme, toggleTheme } = useThemeStore();

  return (
    <header className="flex items-center justify-between px-6 py-4 border-b border-luminex-border bg-luminex-surface/80 backdrop-blur-md">
      <div className="flex items-center space-x-3">
        <div className="w-8 h-8 rounded border border-luminex-accent flex items-center justify-center bg-luminex-accentDim">
          <ShieldCheck className="w-5 h-5 text-luminex-accent" />
        </div>
        <div>
          <h1 className="text-lg font-bold tracking-wider font-mono text-luminex-text">
            LUMINEX<span className="text-luminex-accent">.</span>OPTIMIZER
          </h1>
          <p className="text-xs text-luminex-textMuted tracking-tight">
            DEVELOPER DEVICE SUITE • WINDOWS
          </p>
        </div>
      </div>

      <div className="flex items-center space-x-4">
        <button
          onClick={toggleTheme}
          aria-label="Toggle Theme"
          className="flex items-center space-x-2 px-3 py-1.5 rounded border border-luminex-border bg-luminex-surface hover:border-luminex-accent transition-all text-xs font-mono text-luminex-text"
        >
          <Palette className="w-3.5 h-3.5 text-luminex-accent" />
          <span>{theme === "luminex-emerald" ? "EMERALD" : "ORANGE"}</span>
        </button>

        <div className="flex items-center space-x-2 px-2.5 py-1 rounded border border-luminex-border/60 bg-luminex-surface/40 text-xs font-mono">
          <span className="w-2 h-2 rounded-full bg-luminex-accent animate-pulse" />
          <span className="text-luminex-textMuted">READY</span>
        </div>
      </div>
    </header>
  );
};
