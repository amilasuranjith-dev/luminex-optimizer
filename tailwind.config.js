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
        border: "hsl(var(--border))",
        input: "hsl(var(--input))",
        ring: "hsl(var(--ring))",
        background: "hsl(var(--background))",
        foreground: "hsl(var(--foreground))",
        primary: {
          DEFAULT: "hsl(var(--primary))",
          foreground: "hsl(var(--primary-foreground))",
        },
        secondary: {
          DEFAULT: "hsl(var(--secondary))",
          foreground: "hsl(var(--secondary-foreground))",
        },
        destructive: {
          DEFAULT: "hsl(var(--destructive))",
          foreground: "hsl(var(--destructive-foreground))",
        },
        muted: {
          DEFAULT: "hsl(var(--muted))",
          foreground: "hsl(var(--muted-foreground))",
        },
        accent: {
          DEFAULT: "hsl(var(--accent))",
          foreground: "hsl(var(--accent-foreground))",
        },
        card: {
          DEFAULT: "hsl(var(--card))",
          foreground: "hsl(var(--card-foreground))",
        },
        luminex: {
          bg: "var(--color-bg)",
          surface: "var(--color-surface)",
          surfaceRaised: "var(--color-surface-raised)",
          border: "var(--color-border)",
          accent: "var(--color-accent)",
          accentStrong: "var(--color-accent-strong)",
          accentDim: "var(--color-accent-dim)",
          warning: "var(--color-warning)",
          warningDim: "var(--color-warning-dim)",
          danger: "var(--color-danger)",
          text: "var(--color-text)",
          textMuted: "var(--color-text-muted)",
          primary: "var(--color-accent)",
          neonOrange: "var(--color-warning)",
        }
      },
      boxShadow: {
        card: "var(--shadow-card)",
        soft: "var(--shadow-soft)",
      },
      fontFamily: {
        mono: ["'Cascadia Code'", "Consolas", "monospace"],
        sans: ["Inter", "'Segoe UI Variable Text'", "'Segoe UI'", "system-ui", "sans-serif"],
      }
    },
  },
  plugins: [],
}
