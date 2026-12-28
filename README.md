# Luminex Optimizer

Luminex Optimizer is a Windows desktop application that brings system monitoring, network diagnostics, developer maintenance, analytics, AI tools, and daily planning into one interface.

## Features

### System and network

- View CPU, memory, and available GPU activity.
- Review network traffic, including physical and VPN adapter usage.
- Inspect active TCP and UDP connections and view details about the processes using them.
- Review historical system, network, and cleanup activity.

### Developer maintenance

- Find supported temporary files and development build artifacts before removing them.
- Review cleanup plans, protected locations, and recorded cleanup activity.
- Inspect and manage selected developer settings, including PATH entries and hosts profiles.
- Review disk and partition layout. Partition changes are not enabled.

### AI and daily work

- Manage Claude Code key profiles, check usage, and select the active profile.
- Draft professional and social content from configured personal source material.
- Keep daily notes and toggle goals in local Markdown files.
- Check configured cloud server usage through an on-demand, read-only SSH probe.

Optional AI integrations and server checks require the relevant user-provided API or SSH credentials. They are not needed to use the system monitoring and maintenance features.

## System architecture

The application is divided into a user interface, an application layer, and Windows-specific system access:

```text
React and TypeScript interface
            |
            | Tauri commands
            v
Rust application: IPC, feature modules, settings, and lifecycle
            |
            +---- Windows access through luminex-platform
            |
            +---- Local SQLite database
```

- **Interface:** React, TypeScript, Vite, and Tailwind CSS render the feature pages and charts. Zustand stores hold frontend state.
- **Command boundary:** The interface calls Rust through Tauri IPC commands. Rust validates and handles requests rather than allowing the interface to invoke operating-system commands directly.
- **Application modules:** Separate Rust modules implement monitoring, cleanup, analytics, AI workflows, and daily planning. A supervisor starts and stops background work according to the user's settings.
- **Windows integration:** `luminex-platform` groups system probes and Windows-specific operations behind Rust interfaces.
- **Local storage:** SQLite stores settings, usage history, cleanup records, and locally managed profiles.

## Safety and data handling

- Cleanup and process actions use preview-then-execute plans with confirmation and safeguards before carrying out supported changes.
- A recursive Developer Shield excludes protected paths (including nested `.git`, `.env`, `.ssh`, and `.claude` files), processes, and escaping symlinks; cleanup activity is audited locally.
- Locally stored API keys are encrypted at rest with Windows DPAPI (`CryptProtectData`), and command lines / harvested notes are redacted before display or external AI calls.
- Every module respects its Settings kill-switch, and background system tray mode (`start_in_tray`) keeps monitoring active when the window is closed.
- Partition information is currently read-only.
- AI provider requests and SSH quota checks require user configuration and an internet connection. The SSH quota check is read-only.

## Technology

- Tauri 2
- Rust workspace with Tokio
- React 18 and TypeScript
- Vite and Tailwind CSS
- SQLite

## Development

### Requirements

- Windows 10 or later
- Node.js and npm
- Rust stable toolchain
- Microsoft C++ build tools and the WebView2 Runtime required by Tauri on Windows

### Run the application

```powershell
npm install
npm run tauri dev
```

### Build

```powershell
npm run tauri build
```

### Checks

```powershell
npm run typecheck
npm run lint
npm test -- --run
cargo fmt --all -- --check
cargo test --workspace
```

The repository also provides a Windows verification script:

```powershell
pwsh -ExecutionPolicy Bypass -File scripts/verify.ps1
```

## Repository layout

```text
src/                         React interface, feature pages, and state stores
src-tauri/src/               Tauri application, IPC, Rust modules, and storage
crates/luminex-platform/     Windows system probes, DPAPI, Job Objects, and FFI
crates/luminex-helper/       Isolated privileged-helper stub (closed op enum)
src/bindings/                TypeScript bindings generated from Rust types
docs/                        Product requirements, decisions, and audit notes
```
