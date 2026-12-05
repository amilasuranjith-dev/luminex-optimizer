# S14 — Daily Hub & Cloud VPN Quota

## Goal

As a developer, I can edit my CAREER-HUB daily focus and goals from Luminex, and can request a read-only quota probe for each saved cloud VPN server profile.

## Scope

**In scope:** `daily_hub` module and kill-switch; confined `TODAY.md` / `GOALS.md` reads and writes; SQLite v7 VPN profiles and usage; fixed-command bounded SSH probe; typed Tauri IPC; Cyber-Emerald UI and tests.

**Out of scope:** remote configuration changes, shell commands assembled from user input, automatic/background SSH polling, monthly usage resets, adding/removing server records, changes to S11–S13 behavior, or live probes during automated tests.

## Module and setting

- Module id: `daily_hub`
- Setting key: `enable_daily_hub`
- Default: enabled
- CAREER-HUB root: shared `career_hub.root` setting, configured by the existing AI Studio settings form and revalidated as an existing non-link directory for each operation.

## Acceptance criteria

1. Given the app starts with default settings, the Daily Hub module is registered and enabled; disabling the setting stops it and the UI presents an enable action.
2. Given the configured CAREER-HUB root is a valid existing directory, reads of TODAY.md and GOALS.md stay under that root and read no more than 64 KB.
3. Given TODAY.md is edited, saving creates a unique non-clobbering backup when a prior file exists, then writes through a synced temporary file and rename; oversized files are not silently truncated.
4. Given GOALS.md has checkbox rows, the UI exposes them with source line indices and toggling a row changes only that checkbox marker.
5. Given either Rule-of-2 focus item is absent, TODAY.md remains editable and the UI shows a warning rather than rejecting the save.
6. Given a valid VPN profile and SSH username, the probe uses the fixed SSH argument vector, strict host-key checking, a fixed read-only sqlite query, and a bounded timeout; only a single integer response updates the cached quota.
7. Given an SSH failure, timeout, malformed output, or invalid host/port/user, the probe fails visibly, persists a generic error status, and does not expose a shell-input path.
8. Given the UI is rendered, loading, empty, error, and disabled states are represented; server quota uses RadialGaugeMeter with normal thresholds and a 95 GB default cap.
9. Given the required Rust and frontend checks run, no new forbidden patterns or warnings are introduced.

## Failure modes and edge cases

- Missing markdown files are represented as empty documents; oversized documents are reported as truncated and cannot be overwritten/toggled from partial content.
- Invalid/nonexistent/link roots and reparse-point files are rejected.
- Backup-name collisions retry with a unique suffix; backup creation never replaces an existing backup.
- SSH user is empty in seed rows and probing is refused until a valid username is saved.
- Invalid port, host, user, failed authentication, timeout, non-zero exit, and non-integer/multi-line output all fail closed.
- A disabled module rejects data and probe operations.

## Security considerations

- All file operations use `safe_io` confinement, capped reads, reparse-point checks, and unique atomic backups.
- SSH uses a vector of validated arguments and one fixed remote command; no shell command is constructed from IPC data.
- Remote query is read-only and output is parsed as a single unsigned integer.
- The probe is on-demand only; no key, command line, or stderr is logged or persisted.
- Tests use in-memory SQLite and temporary directories only; all probes are fake.

## Expected files

- `src-tauri/src/modules/daily_hub.rs`, `src-tauri/src/storage/db.rs`, `src-tauri/src/core/settings.rs`, `src-tauri/src/core/supervisor.rs`, `src-tauri/src/core/mod.rs`, `src-tauri/src/modules/mod.rs`, `src-tauri/src/ipc/mod.rs`, `src-tauri/src/main.rs`
- `src/bindings/*DailyHub*.ts`, `src/bindings/*Goal*.ts`, `src/bindings/VpnServer*.ts`
- `src/store/dailyHubStore.ts`, `src/store/dailyHubStore.test.ts`, `src/features/daily-hub/DailyHubView.tsx`, `src/features/daily-hub/DailyHubView.test.tsx`, `src/store/settingsStore.ts`, `src/features/settings/SettingsView.tsx`, `src/components/Navigation.tsx`, `src/App.tsx`
- `docs/LUMINEX-SRS.md`, `docs/PROGRESS.md`, this brief

## Verification plan

- Run focused Daily Hub Rust tests and frontend store/view tests.
- Run `cargo fmt --all`, `scripts/verify.ps1`, and `cargo check --release -p luminex-app`; require zero warnings and all gate steps to pass.
- Inspect exact command names against frontend invoke calls.
- Manual follow-up: configure the SSH username and host key, then probe each real server using the user's valid SSH key; inspect the screen and module kill-switch in the Windows desktop app.
- Resource follow-up: observe the module enabled and disabled; no periodic task is expected because all operations are on-demand.
