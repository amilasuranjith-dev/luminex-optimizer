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
        luminex: {
          bg: "var(--color-bg)",
          surface: "var(--color-surface)",
          border: "var(--color-border)",
          accent: "var(--color-accent)",
          accentDim: "var(--color-accent-dim)",
          text: "var(--color-text)",
          textMuted: "var(--color-text-muted)",
        }
      },
      fontFamily: {
        mono: ["'JetBrains Mono'", "Consolas", "monospace"],
        sans: ["'Geist Sans'", "Inter", "system-ui", "sans-serif"],
      }
    },
  },
  plugins: [],
}
