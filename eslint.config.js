import js from "@eslint/js";
import tsPlugin from "typescript-eslint";

export default tsPlugin.config(
  js.configs.recommended,
  ...tsPlugin.configs.recommended,
  {
    files: ["src/**/*.{ts,tsx}", "vite.config.ts"],
    rules: {
      "@typescript-eslint/no-explicit-any": "error",
      "@typescript-eslint/no-unused-vars": [
        "error",
        { "argsIgnorePattern": "^_", "varsIgnorePattern": "^_" }
      ],
      "no-console": ["error", { "allow": ["warn", "error"] }],
      "no-eval": "error"
    }
  },
  {
    ignores: [
      "dist/**",
      "src-tauri/**",
      "target/**",
      "node_modules/**",
      "src/bindings/**"
    ]
  }
);
