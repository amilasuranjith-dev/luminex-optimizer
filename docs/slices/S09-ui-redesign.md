# S09 — UI Redesign

## Goal and User Story
Redesign Luminex Optimizer so the frontend feels like a calm modern Windows 11 desktop app instead of a terminal-styled dashboard, and fix the release executable subsystem so no black console window opens behind the app.

As a Windows developer, I want a readable, keyboard-friendly desktop interface with system-aware light/dark theming and clear destructive-action affordances, while keeping all backend behavior unchanged.

## In Scope
- Add the release-only Windows GUI subsystem attribute to `src-tauri/src/main.rs`.
- Rebuild the release executable and verify the PE subsystem field is `2` (`IMAGE_SUBSYSTEM_WINDOWS_GUI`).
- Replace the horizontal terminal navigation shell with a left sidebar containing icons, labels, and active-item indicator.
- Add a custom integrated title bar with Windows-style minimize, maximize, and close controls.
- Implement System / Light / Dark theme modes driven by CSS variables and `prefers-color-scheme`.
- Use calm neutral surfaces, 10-14 px cards, subtle borders, soft shadows, visible focus rings, 150-200 ms transitions, and `prefers-reduced-motion`.
- Redesign shared SVG gauges and sparklines with thin strokes and soft gradient fills.
- Update Vitest coverage for theme switching and system preference changes.
- Update `docs/architecture.md` section 13 and record the decision in an ADR, per explicit user authorization.
- Write `docs/reports/S09.md` with real command output.

## Out of Scope
- No IPC command changes.
- No Rust module logic, platform probe, supervisor, or storage behavior changes.
- No SQLite schema or migration changes.
- No chart library or heavy UI framework.
- No new Tauri capabilities beyond existing frontend window API usage.

## Module ID and Settings Key
- Module id: `ui_shell`
- Settings key: `theme`
- Existing runtime module settings remain unchanged.

## Acceptance Criteria
1. Given a release build, when the PE optional-header subsystem is inspected, then it reports `Subsystem : 2` and `IMAGE_SUBSYSTEM_WINDOWS_GUI`.
2. Given the app renders, when the user navigates between views, then a left sidebar with icons, labels, and active indicator controls all existing views.
3. Given the user toggles appearance from the title bar, when System / Light / Dark modes are selected, then document theme tokens update without app reload.
4. Given the OS color scheme changes while theme mode is System, when the media query changes, then the resolved theme follows the system preference.
5. Given the app is viewed in light or dark mode, when primary and muted text are checked against surfaces, then contrast is at least 4.5:1.
6. Given a user prefers reduced motion, when the app renders, then CSS transitions and animations are effectively disabled.
7. Given a destructive feature view opens an existing confirmation modal, when the modal is shown, then the existing two-phase IPC flow and stored plan execution are unchanged.
8. Given `scripts/verify.ps1` is run in full, then all gate steps pass.
9. Given the rebuilt release executable is launched, when private working set is measured, then it remains under architecture section 2's 35 MB Rust-core target.

## Failure Modes and Edge Cases
- `window.matchMedia` unavailable in tests or older webviews: theme resolution falls back to Light.
- System theme changes while a manual Light or Dark override is active: manual override wins.
- Tauri window API unavailable in Vitest/browser fallback: title-bar buttons become harmless no-ops.
- Reduced-motion users: shimmer and transitions are clamped by CSS media query.
- Release build target directory outside the workspace: verification may require explicit approval to write Cargo target/cache paths.

## Security Considerations
- No backend commands, IPC permissions, helper operations, or storage schema are changed.
- CSP remains strict and bundled-only; no remote fonts, scripts, images, chart libraries, or UI frameworks are added.
- React escaping remains the only rendering path; no `dangerouslySetInnerHTML`.
- Title-bar controls use Tauri's window API only; they do not expose shell, filesystem, HTTP, or arbitrary command execution.
- Destructive action flows continue to use the existing preview/execute stored-plan model.

## Expected Files Changed
- `src-tauri/src/main.rs`
- `src-tauri/tauri.conf.json`
- `package.json`
- `package-lock.json`
- `src/App.tsx`
- `src/App.test.tsx`
- `src/index.css`
- `src/main.tsx`
- `src/store/themeStore.ts`
- `src/components/Header.tsx`
- `src/components/Navigation.tsx`
- `src/components/SvgGauge.tsx`
- `src/components/Sparkline.tsx`
- `src/features/settings/SettingsView.tsx`
- `tailwind.config.js`
- `docs/architecture.md`
- `docs/adr/0004-modern-windows11-design-system.md`
- `docs/reports/S09.md`
- `docs/PROGRESS.md`

## Verification Plan
- `npm run typecheck`
- `npm test`
- `npm run build`
- `cargo build --release -p luminex-app`
- PE subsystem check of `C:\Users\hp\.cargo\target_luminex\release\luminex-app.exe`
- Launch release executable and record working set/private working set.
- WCAG contrast ratio script for primary text tokens in light and dark mode.
- `pwsh -NoProfile -ExecutionPolicy Bypass -File scripts\verify.ps1`
- Hostile self-review against `.agents/skills/luminex-secure-resilient-code/SKILL.md`.
