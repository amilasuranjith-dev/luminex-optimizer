import { create } from "zustand";

export type ThemeMode = "system" | "light" | "dark";
export type ResolvedTheme = "light" | "dark";
export type ThemeName = ThemeMode;

interface ThemeState {
  theme: ThemeMode;
  resolvedTheme: ResolvedTheme;
  setTheme: (theme: ThemeMode) => void;
  setThemeMode: (theme: ThemeMode) => void;
  toggleTheme: () => void;
  syncSystemTheme: () => void;
}

const getSystemTheme = (): ResolvedTheme => {
  if (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-color-scheme: dark)").matches
  ) {
    return "dark";
  }
  return "light";
};

const normalizeTheme = (theme: ThemeName): ThemeMode => {
  if (theme === "dark" || theme === "light" || theme === "system") {
    return theme;
  }
  return "system";
};

const resolveTheme = (theme: ThemeMode): ResolvedTheme =>
  theme === "system" ? getSystemTheme() : theme;

const applyTheme = (theme: ThemeMode, resolvedTheme: ResolvedTheme) => {
  if (typeof document === "undefined") {
    return;
  }
  document.documentElement.setAttribute("data-theme", resolvedTheme);
  document.documentElement.setAttribute("data-theme-mode", theme);
  document.documentElement.classList.toggle("dark", resolvedTheme === "dark");
};

export const useThemeStore = create<ThemeState>((set, get) => ({
  theme: "system",
  resolvedTheme: getSystemTheme(),
  setTheme: (theme: ThemeName) => {
    const nextTheme = normalizeTheme(theme);
    const resolvedTheme = resolveTheme(nextTheme);
    applyTheme(nextTheme, resolvedTheme);
    set({ theme: nextTheme, resolvedTheme });
  },
  setThemeMode: (theme: ThemeMode) => {
    const resolvedTheme = resolveTheme(theme);
    applyTheme(theme, resolvedTheme);
    set({ theme, resolvedTheme });
  },
  toggleTheme: () => {
    const order: ThemeMode[] = ["system", "light", "dark"];
    const currentIndex = order.indexOf(get().theme);
    const nextTheme = order[(currentIndex + 1) % order.length] ?? "system";
    const resolvedTheme = resolveTheme(nextTheme);
    applyTheme(nextTheme, resolvedTheme);
    set({ theme: nextTheme, resolvedTheme });
  },
  syncSystemTheme: () => {
    if (get().theme !== "system") {
      return;
    }
    const resolvedTheme = getSystemTheme();
    applyTheme("system", resolvedTheme);
    set({ resolvedTheme });
  },
}));

const initial = useThemeStore.getState();
applyTheme(initial.theme, initial.resolvedTheme);
