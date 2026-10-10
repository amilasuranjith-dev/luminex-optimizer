# ADR 0004: Windows 11 Native UI Direction and GUI Subsystem

* **Status:** Accepted
* **Date:** 2026-10-11
* **Deciders:** User, Codex

## Context
The previous UI direction used a deep neon terminal aesthetic with full-screen glow, heavy monospace typography, and theme variants based on Emerald/Orange palettes. It was distinctive, but it made the app feel less like a polished Windows desktop utility and created avoidable readability and accessibility pressure.

The release executable also launched as a console-subsystem binary, which caused a black terminal window to appear behind the Tauri app.

## Options
1. Keep the terminal/neon direction and tune contrast.
2. Adopt a Windows 11 native desktop direction with neutral surfaces, restrained accents, system-aware themes, and a custom title bar.
3. Add a heavy UI framework or chart library to accelerate the redesign.

## Decision
Choose option 2.

- Add `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` to `src-tauri/src/main.rs` so release builds link as `IMAGE_SUBSYSTEM_WINDOWS_GUI`.
- Set the Tauri window to `decorations: false` and provide an integrated custom title bar with Windows-style controls.
- Use a clean left sidebar with icons, labels, and an active-item indicator.
- Support `System`, `Light`, and `Dark` theme modes through CSS custom properties and `prefers-color-scheme`.
- Use calm neutral surfaces, 10-14 px rounded cards, subtle 1 px borders, and soft shadows.
- Reserve Emerald and Orange for highlights, active states, status badges, and charts.
- Use a sans-serif UI font stack for labels and headings, and monospace only for numeric readouts.
- Keep SVG gauges and sparklines hand-written, thin-stroked, and library-free.

## Consequences
- The release app launches without an auxiliary console window; PE subsystem verification reports GUI subsystem `2`.
- The frontend better matches Windows 11 conventions while preserving the existing Tauri/CSP/minimal-dependency posture.
- No backend IPC commands, Rust module logic, platform probes, or storage behavior are changed.
- The design remains lightweight and compatible with architecture section 2 CPU/memory targets.
- Inter `.woff2` assets are bundled locally through `@fontsource/inter`, preserving `font-src 'self'` and avoiding runtime remote font requests.
