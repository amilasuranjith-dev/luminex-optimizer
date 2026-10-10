# Slice Brief: S00 — Foundation

---

## 1. Goal & User Story
Deliver a rock-solid, production-grade foundational shell for Luminex Optimizer. As a developer, I want a lightweight, crash-resilient desktop application shell with single-instance enforcement, system tray integration with memory-purging window destruction, dynamic Emerald/Orange cyber-neon theming, and an extensible module supervisor, so that subsequent system monitoring and optimization slices can build upon a zero-leak, strictly verified foundation.

---

## 2. Scope Definition

### In Scope
* **Workspace Setup:** Rust workspace containing `luminex-app` (Tauri 2 binary), `crates/luminex-platform` (Win32 FFI isolation crate), and `crates/luminex-helper` (privileged stub crate).
* **Strict Quality Gates:** Cargo lint configurations (`clippy.toml`, `#![deny(clippy::unwrap_used)]`), ESLint, Vitest, and TypeScript configurations enforcing zero warnings and zero forbidden patterns (`verify.ps1`).
* **Core Error Infrastructure:** Strongly typed `AppError` with `thiserror` and `IpcError { code, message, retryable }` DTOs with automated TypeScript binding generation.
* **Module System Core:** `LuminexModule` trait (`async-trait`), Module Registry, and Supervisor with exponential backoff and panic isolation.
* **Fault-Injection Test Suite:** A dummy test module demonstrating panic containment, recovery backoff, and graceful resource cancellation.
* **Settings Engine:** Persistent SQLite settings store with schema migrations, defaults validation, and module kill-switches.
* **System Tray & Window Lifecycle:** Tray icon with menu, single-instance lock, and WebView2 window destruction/recreation for minimal tray memory footprint.
* **Design System Shell:** Tailwind CSS configuration with dynamic CSS variables for Luminex Emerald (`#00FF66`) and Luminex Orange (`#FF6B00`), custom SVG gauge primitives, responsive navigation bar, and error boundaries.
* **Telemetry & Baseline Spike:** Automated script/measurement recording private working set and CPU metrics for:
  1. Rust core with window open.
  2. Total process tree (including WebView2).
  3. Tray mode (window destroyed).

### Out of Scope
* Any production hardware telemetry polling (CPU/RAM/GPU/Temps) — deferred to S01.
* Network traffic monitoring or VPN classification — deferred to S02.
* Port scanning or process termination — deferred to S03.
* File cleanup or disk scanning — deferred to S04.
* Developer toolkit features — deferred to S05.
* Real disk partition operations — deferred to S08.

---

## 3. Module Identifiers & Settings

| Key | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `theme` | `string` | `"luminex-emerald"` | Active visual theme (`"luminex-emerald"` or `"luminex-orange"`) |
| `start_in_tray` | `boolean` | `false` | Launch minimized to system tray |
| `autostart` | `boolean` | `false` | Launch on Windows startup |
| `window_bounds` | `object` | `{ width: 1100, height: 750 }` | Persisted window dimensions |
| `enable_dummy_test` | `boolean` | `true` | Test module for fault injection (dev only) |

---

## 4. Acceptance Criteria

1. **AC-01 (Workspace & Gate):** `scripts/verify.ps1` runs against the complete workspace (Rust + Node) and exits with code `0`.
2. **AC-02 (Zero Forbidden Patterns):** Zero occurrences of `unwrap()`, `expect()`, `todo!()`, `unimplemented!()`, `dbg!()`, or raw indexing in production code; zero `unsafe` blocks outside `crates/luminex-platform`.
3. **AC-03 (Single Instance):** Launching a second instance of the executable brings the existing window to focus and immediately terminates the second process.
4. **AC-04 (Tray & Window Recreation):** Closing the window or minimizing to tray destroys the WebView2 window. Clicking the tray icon recreates the window in $<1.5\text{ s}$ without state loss.
5. **AC-05 (Memory Footprint):**
   * Rust core private working set $\le 35\text{ MB}$.
   * Tray mode total process tree $\le 20\text{ MB}$.
6. **AC-06 (Theme Switching):** Switching between Emerald Green and Cyber Orange instantly updates all UI tokens, borders, and SVG accents without application reload.
7. **AC-07 (Module Supervisor & Fault Containment):** An intentional panic inside the dummy test module is caught by Tokio, fails without taking down the application, and restarts according to supervisor backoff.

---

## 5. Failure Modes & Edge Cases

* **Edge Case 1: Corrupted Settings DB:** If the SQLite settings database file is unreadable or malformed, it is backed up/quarantined as `app_settings.corrupt-<timestamp>` and a fresh database is initialized with defaults without crashing.
* **Edge Case 2: Rapid Tray Toggle:** User double-clicks tray icon rapidly; window recreation must be idempotent and synchronize via mutex to prevent spawning duplicate windows.
* **Edge Case 3: Display DPI / Multi-Monitor:** Persisted window position must validate that coordinates exist within the current desktop bounds to prevent off-screen window creation.

---

## 6. Security Considerations

* **Strict Content Security Policy (CSP):** `default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src ipc:;` — no remote asset loading.
* **Tauri Capabilities:** Minimal capability manifest (`core:default`, `tray:default`). No open filesystem or generic shell execution capabilities.
* **Non-Elevated Process (`asInvoker`):** The primary executable runs strictly as standard user.

---

## 7. Files to Be Created / Modified

* `Cargo.toml` (Workspace definition)
* `src-tauri/Cargo.toml` (`luminex-app`)
* `src-tauri/tauri.conf.json`
* `src-tauri/capabilities/default.json`
* `src-tauri/src/main.rs`
* `src-tauri/src/core/{error.rs, settings.rs, module.rs, supervisor.rs}`
* `src-tauri/src/storage/db.rs`
* `crates/luminex-platform/Cargo.toml`
* `crates/luminex-platform/src/lib.rs`
* `crates/luminex-helper/Cargo.toml`
* `crates/luminex-helper/src/main.rs`
* `package.json`, `tsconfig.json`, `vite.config.ts`, `tailwind.config.js`
* `src/{App.tsx, main.tsx, index.css}`
* `src/components/{ui, layout, primitives}`
* `src/store/{settingsStore.ts, themeStore.ts}`
* `docs/adr/0001-foundation-architecture.md`

---

## 8. Verification Plan

1. **Automated:**
   * Run `powershell -ExecutionPolicy Bypass -File .\scripts\verify.ps1` (fmt, clippy, test, tsc, eslint, vitest, forbidden patterns).
2. **Manual & Resource Checks:**
   * Test single-instance lock via secondary launch.
   * Verify tray close -> destroy window -> recreate on click.
   * Record memory via `Get-Process` for active vs tray mode.
   * Verify theme hot-toggle via settings panel.
   * Trigger dummy module panic via IPC and assert recovery in logs.
