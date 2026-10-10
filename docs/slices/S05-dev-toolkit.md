# Slice Brief — S05: Developer Toolkit (`dev_toolkit`)

## 1. Objectives & Scope
Slice S05 provides a high-leverage suite of developer utilities designed to eliminate disk bloat, PATH pollution, environment friction, and thermal build throttling on Windows:

1. **`node_modules` Sweeper**:
   - Discovers project roots containing `package.json` and `node_modules`.
   - Computes project staleness using lockfile (`package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`, `bun.lockb`) mtime.
   - Guard check: verifies no active dev servers or lockfile absence before marking cleanable.
   - Preview provides size, days since last modified, and suggested reinstall command (`npm install`, `pnpm install`, `yarn`, `bun install`).
   - Supports safe simulation (dry run) and deletion.

2. **PATH Doctor**:
   - Inspects User (`HKCU\Environment`) and System PATH entries.
   - **Critical Invariant**: Preserves `REG_EXPAND_SZ` and unexpanded tokens like `%SystemRoot%`, `%USERPROFILE%`, `%LOCALAPPDATA%` — never overwrites them with expanded values.
   - Detects:
     - Non-existent / dead directory targets.
     - Redundant duplicates (case-insensitive, normalized).
     - Shadowed binary executables (e.g. multiple `node.exe` or `python.exe` instances, identifying precedence).
   - Generates repair plan with timestamped JSON backup.
   - Provides instant one-click rollback/undo from backup.
   - Broadcasts `WM_SETTINGCHANGE` ("Environment") via Win32 API.

3. **Hosts Switcher**:
   - Managed profile blocks only:
     ```text
     # >>> luminex:<profile>
     127.0.0.1 api.local
     127.0.0.1 dev.app.local
     # <<< luminex:<profile>
     ```
   - Content outside `# >>> luminex:*` blocks is strictly immutable and preserved.
   - Validates IP parsing and hostname format before writing.
   - Backs up original hosts file before atomic swap.

4. **Build Throttle Guard**:
   - Observes active development build toolchains (`cargo`, `rustc`, `cl.exe`, `msbuild`, `javac`, `java`, `node`, `tsc`, `vite`).
   - Calculates CPU throttle drop vs maximum frequency.

---

## 2. Platform Traits & Module Design
- `crates/luminex-platform/src/dev_toolkit.rs`:
  - `PathEntry`, `PathDoctorReport`, `ShadowedBinary`
  - `NodeModulesCandidate`, `NodeModulesScanReport`
  - `HostsProfile`, `HostsBlock`, `HostsStatus`
  - `BuildThrottleSample`
  - `DevToolkitProbe` trait with `WindowsDevToolkitProbe` and `FakeDevToolkitProbe`.
- `src-tauri/src/modules/dev_toolkit.rs`:
  - `DevToolkitModule` implementing `LuminexModule`.
  - Stored PATH backups for instant one-click undo.
  - Stored node_modules clean plans with TTL.
- IPC Commands:
  - `scan_node_modules`, `clean_node_modules`
  - `diagnose_path`, `apply_path_clean`, `rollback_path`
  - `get_hosts_profiles`, `toggle_hosts_profile`, `save_hosts_profile`
  - `get_build_throttle_status`

---

## 3. UI Implementation
- `src/features/devtools/DevToolsView.tsx`:
  - Multi-tab developer studio:
    - **node_modules Sweeper**: directory scan, staleness badge, reinstall badge, dry run toggle, clean button.
    - **PATH Doctor**: duplicate and missing paths highlights, shadowing tree, repair preview with backup confirmation, undo drawer.
    - **Hosts Switcher**: profile cards, active status switch, inline rule editor with IP validation.
    - **Build Throttle Guard**: live frequency gauge, active build session indicator, thermal throttle warning.

---

## 4. Acceptance Criteria & Evidence
- [ ] `cargo test` passes 100% of pure logic tests (PATH parser, Hosts manager, node_modules staleness, reparse point skip).
- [ ] PATH doctor strictly preserves `%VAR%` tokens in test assertions.
- [ ] Hosts switcher strictly preserves user custom non-managed lines across modifications.
- [ ] Full gate `scripts/verify.ps1` exits 0.
- [ ] Zero unwrap/expect/panic in production code.
- [ ] Evidence report written to `docs/reports/S05.md`.
