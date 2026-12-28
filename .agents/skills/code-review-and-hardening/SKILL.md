---
name: code-review-and-hardening
description: >-
  Use before committing, merging, or auditing code, and when responding to
  review feedback. Enforces a staff-engineer 5-axis review plus adversarial
  security hardening (adapted from obra/superpowers code-review skills and
  addyosmani/agent-skills code-review-and-quality + security-and-hardening).
---

# Code Review & Security Hardening

Review every diff as a hostile staff engineer before declaring work done.

## 5-Axis Review Checklist

1. **Correctness & Edge Cases:**
   - Checked/saturating arithmetic on counters, sizes, deltas; zero `NaN`/`Infinity` in charts.
   - Handles empty, missing, malformed, or partial-failure inputs without silent corruption.
   - Every `enable_*` kill-switch enforced both in `ModuleSupervisor` AND inside IPC handlers (`ensure_running()`).
2. **Security & Privilege Boundaries:**
   - URLs parsed with `url::Url` (strict scheme/host, no userinfo/query/fragment), `reqwest::redirect::Policy::none()`, timeouts, and capped body reads.
   - Subprocesses (`git`, `ssh`, helper) use `Command::new(...)` with fixed flags, no shell interpolation, flag-injection guards (`--`, `-o`), timeouts, and output caps.
   - Secrets never logged, never returned unmasked over IPC, encrypted at rest (DPAPI), and protected in Developer Shield (`.git`, `.env`, `.claude`, `.ssh`, `.gnupg`).
   - Destructive ops use Two-Phase Commit (`preview -> plan_id -> execute`) with recursive content/reparse-point re-validation and atomic backups.
   - Every `unsafe` block confined to `crates/luminex-platform` with a `// SAFETY:` proof.
3. **Performance & Resource Bounds:**
   - Zero blocking Win32/FS/SQLite/process work on Tokio async threads (`spawn_blocking`).
   - Bounded channels, bounded ring buffers, granular Zustand `useShallow` selectors, cleaned timers/effects.
4. **Simplicity & Maintainability:**
   - Remove dead IPC commands, unused deps, and debug code from release (`#[cfg(debug_assertions)]`, `import.meta.env.DEV`).
5. **Receiving Review Feedback:**
   - Verify every external audit claim against actual `file:line` before agreeing or patching; never blindly accept or dismiss findings without code evidence.
