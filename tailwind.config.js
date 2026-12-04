/** @type {import('tailwindcss').Config} */
export default {
  content: [
    "./index.html",
    "./src/**/*.{js,ts,jsx,tsx}",
  ],
  darkMode: "class",
  theme: {
    extend: {
      colors: {
        border: "var(--color-border)",
        input: "hsl(var(--input))",
        ring: "hsl(var(--ring))",
        background: "var(--bg-void)",
        foreground: "var(--color-text)",
        primary: {
          DEFAULT: "var(--luminex-green)",
          foreground: "#04110b",
        },
        secondary: {
          DEFAULT: "var(--bg-panel-hover)",
          foreground: "var(--color-text)",
        },
        destructive: {
          DEFAULT: "var(--luminex-crimson)",
          foreground: "#ffffff",
        },
        muted: {
          DEFAULT: "hsl(var(--muted))",
          foreground: "var(--color-text-muted)",
        },
        accent: {
          DEFAULT: "var(--color-accent-dim)",
          foreground: "var(--luminex-green)",
        },
        card: {
          DEFAULT: "var(--bg-panel)",
          foreground: "var(--color-text)",
        },
        luminex: {
          void: "var(--bg-void)",
          panel: "var(--bg-panel)",
          panelHover: "var(--bg-panel-hover)",
          bg: "var(--color-bg)",
          surface: "var(--color-surface)",
          surfaceRaised: "var(--color-surface-raised)",
          border: "var(--color-border)",
          accent: "var(--color-accent)",
          accentStrong: "var(--color-accent-strong)",
          accentDim: "var(--color-accent-dim)",
          cyan: "var(--luminex-cyan)",
          warning: "var(--color-warning)",
          warningDim: "var(--color-warning-dim)",
          danger: "var(--color-danger)",
          text: "var(--color-text)",
          textMuted: "var(--color-text-muted)",
          primary: "var(--color-accent)",
          neonOrange: "var(--color-warning)",
        },
      },
      boxShadow: {
        card: "var(--shadow-card)",
        glow: "var(--shadow-glow)",
        soft: "var(--shadow-soft)",
      },
      fontFamily: {
        mono: ["'Cascadia Code'", "'JetBrains Mono'", "Consolas", "monospace"],
        sans: ["Inter", "'Segoe UI Variable Text'", "'Segoe UI'", "system-ui", "sans-serif"],
      },
    },
  },
  plugins: [],
};
