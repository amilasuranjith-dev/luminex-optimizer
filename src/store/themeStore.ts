import { create } from "zustand";

export type ThemeMode = "dark";
export type ResolvedTheme = "dark";
export type ThemeName = ThemeMode;

interface ThemeState {
  theme: ThemeMode;
  resolvedTheme: ResolvedTheme;
  setTheme: (theme?: ThemeMode) => void;
  setThemeMode: (theme?: ThemeMode) => void;
  toggleTheme: () => void;
  syncSystemTheme: () => void;
}

const enforceCyberEmeraldDark = () => {
  if (typeof document === "undefined") {
    return;
  }
  document.documentElement.setAttribute("data-theme", "dark");
  document.documentElement.setAttribute("data-theme-mode", "dark");
  document.documentElement.classList.add("dark");
};

export const useThemeStore = create<ThemeState>((set) => ({
  theme: "dark",
  resolvedTheme: "dark",
  setTheme: () => {
    enforceCyberEmeraldDark();
    set({ theme: "dark", resolvedTheme: "dark" });
  },
  setThemeMode: () => {
    enforceCyberEmeraldDark();
    set({ theme: "dark", resolvedTheme: "dark" });
  },
  toggleTheme: () => {
    enforceCyberEmeraldDark();
    set({ theme: "dark", resolvedTheme: "dark" });
  },
  syncSystemTheme: () => {
    enforceCyberEmeraldDark();
    set({ theme: "dark", resolvedTheme: "dark" });
  },
}));

enforceCyberEmeraldDark();
