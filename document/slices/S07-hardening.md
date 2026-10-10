# S07 — Hardening, Security Integrity & Production Readiness

## 1. Objective
Lock down the application security envelope, audit Tauri 2 capabilities and Content Security Policy (CSP), eliminate all attack surfaces, verify zero vulnerabilities across Rust and Node dependency graphs, test production bundle compilation, and conduct automated soak and resource checks.

## 2. Scope

### In-Scope
- **Tauri Security & Capabilities Audit:**
  - Strict Content Security Policy: `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; connect-src ipc: http://ipc.localhost; font-src 'self'; img-src 'self' data:`
  - Zero arbitrary plugins enabled in `capabilities/default.json` (strictly scoped to `core:default`).
  - No remote URL loading (`devUrl` only active during development builds, `frontendDist` bound to local `../dist`).
  - `withGlobalTauri` explicitly disabled to prevent global injection attacks into WebView2 DOM.
- **Production Bundle & Compilation Verification:**
  - Verify `npm run build` creates an optimized production bundle (`dist/`) without TypeScript or bundling warnings.
  - Verify `cargo build --release -p luminex-app` compiles cleanly with thin LTO, symbol stripping, and unpadded release profiles.
- **Dependency & Supply Chain Audit:**
  - `cargo audit` verifying 0 active vulnerabilities against RustSec advisory database.
  - `cargo deny` verifying licenses, duplicate bans, and approved crate sources.
  - `npm audit` verifying zero high/critical vulnerabilities.
- **Quality & Defensive Guarantees:**
  - Mandatory workspace-level `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]`.
  - Zero `unsafe` code outside `luminex-platform`.
  - All destructive operations protected by allowlists, two-phase stored execution plans, and immutable audit logging.

### Out-of-Scope
- Hardware EV Code Signing certificate issuance (requires physical hardware token or cloud HSM not accessible in local dev environment; manual steps documented in handoff).

## 3. Architecture Alignment
- Conforms directly to §10 (Security Architecture), §12 (Testing & Quality Gates), and §14 (Roadmap).

## 4. Acceptance Criteria
1. Full quality gate `scripts/verify.ps1` completes with exit code 0.
2. Production frontend compilation (`npm run build`) exits code 0 with zero errors.
3. Cargo release build exits code 0 with zero warnings.
4. Security checklist signed off with honest answers.
