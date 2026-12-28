---
name: tdd-and-incremental-build
description: >-
  Use whenever implementing features, bugfixes, or IPC endpoints. Enforces
  test-driven development (Red-Green-Refactor), contract-first typed boundaries,
  and incremental verified commits (adapted from obra/superpowers TDD and
  addyosmani/agent-skills incremental-implementation + api-and-interface-design).
---

# TDD & Incremental Implementation

Write tests alongside or before production code, keep contracts typed end-to-end, and commit only verified increments.

## Red-Green-Refactor Loop

1. **RED:** Write a failing test covering both the nominal path and at least one failure path (invalid input, disabled module, timeout, permission denied, malformed file).
2. **GREEN:** Write the minimal, clean production code to pass the test—no `unwrap()`, `expect()`, `panic!`, `todo!()`, or raw indexing in non-test Rust.
3. **REFACTOR:** Simplify duplicated logic, verify strict TypeScript (`no any`) and `ts-rs` binding sync, and re-run tests.

## Contract-First Boundaries

- Define Rust DTOs with `#[derive(TS)]` first; never hand-duplicate IPC types in TypeScript.
- Abstract external I/O (HTTP, SSH, subprocesses, Win32) behind traits so tests inject deterministic faults (`422`, `401`, timeout, IO error) without hitting live systems.
- Keep all `Fake*` / mock types strictly behind `#[cfg(any(test, feature = "test-fakes"))]` so zero test code ships in release builds.

## Anti-Rationalization Table

| Excuse | Reality |
| :--- | :--- |
| "I'll write tests after all features are done." | Retrofitted tests miss edge cases and hide coupled designs. |
| "Manual check is enough for this helper." | Pure guards (URL, path, redaction, PID identity) take 10 lines to test permanently. |
| "Just one `unwrap()` won't fail here." | Violates zero-crash Rust policy and fails `clippy -D warnings`. |
