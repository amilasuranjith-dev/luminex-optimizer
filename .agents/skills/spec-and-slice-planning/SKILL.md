---
name: spec-and-slice-planning
description: >-
  Use before implementing any new feature, major refactor, or vertical slice.
  Forces clear specs, acceptance criteria, security boundaries, and atomic task
  breakdowns before writing code (adapted from obra/superpowers brainstorming +
  writing-plans and addyosmani/agent-skills spec-driven-development).
---

# Spec & Vertical Slice Planning

Never start coding an underspecified request. Design thin, verifiable vertical slices first.

## Workflow

1. **Clarify Intent (1 Round):** If requirements or constraints conflict with `docs/LUMINEX-SRS.md` or `.agents/rules/rules.md`, ask focused questions before coding.
2. **Define the Slice Brief:**
   - **Goal & User Value** (1–3 sentences).
   - **In Scope / Out of Scope** (explicitly prevents scope creep).
   - **Module & Kill-Switch:** Module ID, `enable_*` setting key, SQLite migration version (if needed).
   - **Acceptance Criteria:** Testable `Given / When / Then` statements.
   - **Failure Modes & Security Boundaries:** Permissions, path/URL confinement, secret handling, timeouts, malformed inputs.
3. **Order the Vertical Slice:**
   1. Domain types + typed errors (`AppError` / `PlatformError`)
   2. Platform trait + `#[cfg(any(test, feature = "test-fakes"))]` fake + real impl
   3. Module logic + `LuminexModule` lifecycle (`start`/`stop` with `CancellationToken`, `ensure_running()`)
   4. Parameterized SQLite migration + queries
   5. Validated IPC commands + `ts-rs` bindings
   6. Cyber-Emerald HUD UI (Loading, Empty, Error, Disabled states + `useShallow` selectors)
   7. Unit, fault-injection, and UI tests -> full `scripts/verify.ps1` gate.

## Anti-Rationalization Table

| Excuse | Reality |
| :--- | :--- |
| "It's a small change, skip defining failure modes." | Edge cases (malformed JSON, disabled switch, timeouts) cause 90% of audit bugs. |
| "I'll build all backend layers first and wire UI later." | Vertical slices catch contract mismatches early and stay shippable. |
