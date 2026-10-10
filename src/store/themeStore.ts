import { create } from "zustand";

export type ThemeName = "luminex-emerald" | "luminex-orange";

interface ThemeState {
  theme: ThemeName;
  setTheme: (theme: ThemeName) => void;
  toggleTheme: () => void;
}

export const useThemeStore = create<ThemeState>((set, get) => ({
  theme: "luminex-emerald",
  setTheme: (theme: ThemeName) => {
    document.documentElement.setAttribute("data-theme", theme);
    set({ theme });
  },
  toggleTheme: () => {
    const nextTheme: ThemeName =
      get().theme === "luminex-emerald" ? "luminex-orange" : "luminex-emerald";
    document.documentElement.setAttribute("data-theme", nextTheme);
    set({ theme: nextTheme });
  },
}));
