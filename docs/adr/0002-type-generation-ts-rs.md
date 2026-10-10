# ADR 0002: TypeScript Type Generation via ts-rs

* **Status:** Accepted
* **Date:** 2026-10-10
* **Deciders:** Lead Engineer

## Context
`architecture.md` specifies synchronized IPC types between Rust and TypeScript to avoid hand-duplicating DTOs. It proposes `tauri-specta` with a fallback to `ts-rs`.

## Decision
We select `ts-rs` for type generation across the workspace.
`tauri-specta` is currently at `2.0.0-rc.25`, which has frequent breaking API shifts and strict version pinning constraints against `tauri` core internals during 2.x patch updates. In contrast, `ts-rs` operates purely at the serde type level, generates deterministic TypeScript interfaces directly from Rust structs with `#[derive(TS)]`, and has zero risk of compiler breakage during Tauri runtime updates.

## Consequences
* Every IPC DTO derives `serde::Serialize`, `serde::Deserialize`, and `ts_rs::TS`.
* Running `cargo test` automatically exports TypeScript interfaces into `src/bindings/`.
* High stability with zero dependency version conflicts.
