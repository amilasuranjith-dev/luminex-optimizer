---
trigger: always_on
description: Binding engineering rules for Luminex Optimizer (Tauri 2 + Rust + React/TS, Windows). Vertical slices, per-slice verification gate, security and crash-resistance rules.
---

# Luminex Optimizer — Engineering Rules

These rules are **binding** and apply to every task in this workspace. `docs/architecture.md` is the specification; this file is the process. If the two conflict, or a request conflicts with either, **stop and ask** instead of choosing silently.

---

## 0. Prime Directives

1. **Correctness and safety over speed.** A smaller slice that is verified beats a bigger slice that is "probably fine".
2. **One vertical slice at a time.** Never start slice N+1 before slice N is explicitly approved by the user.
3. **Never claim what you did not verify.** "Done" requires command output as evidence (see §4).
4. **No scope creep.** Implement only what the current Slice Brief lists. Note ideas in `docs/PROGRESS.md` under "Parking lot".
5. **No fake completeness.** No placeholders, `TODO`, `unimplemented!()`, hard-coded sample data, or stubbed "will do later" code in production paths. Mocks/fakes live only in tests.
6. **Do not modify** `docs/architecture.md` or these rules without asking. Propose the change, explain why, wait.

---

## 1. Slice Workflow (mandatory, in order)

A **slice** is one feature delivered end-to-end: platform code → module → storage (if needed) → IPC → UI → settings kill-switch → tests. Do **not** build layer-by-layer across features.

### Phase A — Slice Brief
Create `docs/slices/S<NN>-<name>.md` containing:
- Goal and user story (1–3 sentences)
- In scope / **Out of scope**
- Module id and settings key (from architecture §6)
- Acceptance criteria — each one testable (`Given/When/Then` or a command + expected result)
- Failure modes and edge cases to handle (from architecture §8 for that feature)
- Security considerations specific to the slice
- Expected files to be created/changed
- Verification plan (automated + manual steps)

### Phase B — Plan
Produce an implementation plan (task list). **Wait for the user's approval** unless they have explicitly said "proceed without approval" for this slice.

### Phase C — Build (thin end-to-end first)
Order inside the slice:
1. Domain types + error variants
2. Platform trait + fake + real implementation (`luminex-platform` only)
3. Module logic + lifecycle (`start`/`stop` release **all** resources)
4. Storage (migration + queries) if applicable
5. IPC commands/streams (validation + DTOs only)
6. UI (all states: loading, empty, error, disabled)
7. Settings kill-switch wired and proven

### Phase D — Tests
- Unit tests for logic, **failure-path tests** (not just happy path)
- Fault-injection: the module recovers from an injected panic/timeout
- Property tests for any parser/guard (paths, PATH, hosts)
- Frontend tests for stores/components and subscription cleanup

### Phase E — Verification Gate
1. Run `scripts/verify.ps1` — must exit 0. Paste the summary.
2. Run the slice's manual checklist (Phase A verification plan).
3. Resource check: with the module ON, then OFF — record memory/CPU and confirm OFF releases resources.
4. Re-read the diff once as a hostile reviewer using the checklist in the `luminex-secure-resilient-code` skill (§ Self-review).

### Phase F — Evidence Report
Reply with exactly this structure:

```
## Slice S<NN> — <name>: <READY FOR APPROVAL | BLOCKED | PARTIAL>
**Delivered:** (bullets, acceptance criteria mapped 1:1 with PASS/FAIL)
**verify.ps1:** exit code + each step OK/FAILED
**Manual checks:** what was run, result
**Resource check:** ON vs OFF numbers
**Deviations from spec:** (none | list with reasons)
**Unverified / limitations:** (anything not run, and why — be explicit)
**Security notes:** (new attack surface, how handled)
**Files changed:** (list)
**Parking lot:** (ideas not implemented)
```

### Phase G — Stop
- Update `docs/PROGRESS.md` (status table + short notes).
- Commit on branch `slice/S<NN>-<name>` with Conventional Commits (`feat(scope): …`, `fix: …`, `test: …`).
- **Stop and wait** for the user to reply `approved S<NN>`. Do not begin the next slice.

---

## 2. Slice Order

Follow architecture §14: **S00 Foundation → S01 Telemetry → S02 Network Radar → S03 Port Hunter → S04 Cleaner → S05 Dev Toolkit → S06 Analytics → S07 Hardening & Release → S08 Partition (gated)**.
Do not reorder or merge slices without approval. S08 additionally requires its feasibility ADR to be approved before any code beyond read-only analysis.

---

## 3. Definition of Done (ALL must be true)

- [ ] Every acceptance criterion in the Slice Brief has a passing automated test or a documented manual check with a result.
- [ ] `scripts/verify.ps1` exits 0 (fmt, clippy `-D warnings`, tests, audit, deny, tsc, eslint, vitest, forbidden patterns).
- [ ] No `unwrap`/`expect`/`panic!`/`todo!`/`unimplemented!`/raw indexing in non-test Rust; no `unsafe` outside `luminex-platform`; every `unsafe` has `// SAFETY:`.
- [ ] Module `stop()` verified to release handles, tasks, timers, and DB activity.
- [ ] Kill-switch tested (ON → OFF → ON).
- [ ] Failure paths tested (permission denied, missing hardware, API timeout, malformed data).
- [ ] UI shows loading / empty / error / disabled states; no console errors.
- [ ] No memory growth in a 10-minute run (bounded buffers confirmed).
- [ ] New IPC commands: typed inputs, validated, least-privilege capability entry, no raw paths/PIDs on destructive commands.
- [ ] Docs updated (`PROGRESS.md`, slice file, ADR if a decision was made).

---

## 4. Evidence Rules

- Quote real command output. Never write "tests pass" without having run them.
- If something **cannot** be run in this environment (needs admin, a GPU, a VPN, a real disk), say so, label it `UNVERIFIED`, give the exact manual steps for the user, and do **not** mark the slice READY.
- If a check fails, fix the cause. Never weaken a test, lint, or gate to make it pass. Never use `#[allow(...)]` to silence clippy without a one-line justification the user can review.
- Do not mark a slice READY with failing or skipped checks.

---

## 5. Rust Rules

- Every fallible function returns `AppResult<T>`. Typed errors via `thiserror`; `anyhow` only in `main`/setup glue.
- Crate-level: `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing, clippy::todo, clippy::unimplemented, clippy::dbg_macro)]` and `#![forbid(unsafe_code)]` (except `luminex-platform`).
- Use `.get()`, pattern matching, `checked_*`/`saturating_*` arithmetic (counters, sizes, deltas).
- Async: `#[async_trait]` for dyn traits. **Never block** the async runtime — blocking/Win32/WMI/SQLite work goes to dedicated threads or `spawn_blocking`.
- Channels: bounded only. Samplers use `watch` (latest value) or `try_send` with drop counting. Never `.await` a send from a sampler. Never unbounded channels or unbounded `Vec`/`HashMap` growth.
- Every spawned task is bound to a `CancellationToken` and awaited on `stop()`.
- External calls (WMI, PDH, COM, subprocess, Docker CLI) have timeouts.
- Release profile keeps `panic = "unwind"`.
- No global mutable state except through `OnceLock`/`Arc<…>` with clear ownership.
- Logging via `tracing`; never log command lines, secrets, or full user paths at `info` or above without redaction.

## 6. Windows / FFI Rules

- Raw Win32/COM only in `luminex-platform`, exposed through safe traits returning `Result`.
- Handles: RAII (`OwnedHandle`/`windows::core::Owned`). COM: guard type that calls `CoUninitialize`.
- Check every return code; map `GetLastError` to a typed error. Use the two-call/bounded-retry buffer pattern. Respect `cbSize`/`dwSize` fields. Convert strings via UTF-16 with explicit length.
- Load system DLLs by absolute path or `LOAD_LIBRARY_SEARCH_SYSTEM32`. Never from the working directory.
- Anything needing elevation goes through `luminex-helper` with a **closed operation enum**. The main app stays `asInvoker`.

## 7. TypeScript / React Rules

- `strict: true`, no `any`, no `@ts-ignore` without a reason comment, no non-null `!` assertions on IPC data.
- Types for IPC come from Rust (`tauri-specta`/`ts-rs`); never hand-duplicate them.
- Every `listen`/Channel/timer/observer is cleaned up in the effect cleanup. Test it.
- Never `dangerouslySetInnerHTML`, `eval`, `new Function`, or inline `javascript:` URLs. Treat process names, paths, command lines as untrusted text.
- Selectors for Zustand state; virtualise long lists; bounded arrays for time-series (60 points).
- Every async call handles error state and shows it. Error boundaries per feature.
- Charts use `shadcn/ui` chart primitives (`ChartContainer`, `ChartTooltip`) backed by `Recharts` (and lightweight SVG where appropriate) mapped to the Luminex Cyber-Emerald CSS variables.

## 8. Destructive-Operation Rules (cleaner, kill, hosts, PATH, partition)

1. Allowlist first, deny-list on top; deny-list always wins.
2. Preview → user confirmation → execute **a stored plan by id**. The frontend never sends raw paths/PIDs to an execute command.
3. Re-validate every target at execution time (path guard, reparse points, PID + creation time).
4. Reversible by default (Recycle Bin, backup + undo for PATH/hosts). Irreversible actions get an explicit warning.
5. Write an audit entry for every destructive action.
6. **Tests of destructive code run only against temp directories, spawned dummy processes, or throw-away VHDX files. Never run any disk/partition operation against a physical disk. Never delete anything outside the repo or an OS temp directory while developing or testing.**
7. Do not run commands that modify system state outside the workspace (registry, hosts, PATH, services, drivers) except inside a clearly isolated, user-approved test.

## 9. Security Rules

- Minimal Tauri capabilities per window; adding a plugin/permission needs a one-line justification in the slice file/ADR.
- Strict CSP, bundled assets, no remote content, devtools off in release.
- Parameterised SQL only.
- No secrets, tokens, or personal data in the repo, logs, fixtures, or test snapshots.
- New dependency policy: justify (why not std/existing crate), check maintenance + licence, pin, run `cargo audit`/`cargo deny`/`npm audit`. Prefer fewer dependencies. No dependency whose only purpose is a trivial helper.
- Never add a kernel driver, never bundle WinRing0, never disable Defender/SmartScreen, never request elevation for the whole app.

## 10. Git, Docs, Communication

- Branch per slice; small, Conventional Commits; no force-push; no committing build artifacts or secrets.
- **No AI attribution in commits (STRICT):** NEVER add `Co-Authored-By:`, `Authored-By:`, or any AI/model/agent attribution trailers or signatures to git commit messages. Commits must carry only the repository owner's configured git author so only the user appears in the contributor list.
- Keep `docs/PROGRESS.md` current: slice table (status, date, notes) + Parking lot + Open questions.
- Decisions with trade-offs → `docs/adr/NNNN-title.md` (context, options, decision, consequences).
- Communication: concise, factual, no filler. Report deviations and blockers immediately. Ask a question only when blocked or when two readings of the spec are materially different; otherwise take the safest reading and state it.
- Read only the parts of `architecture.md` relevant to the current slice (plus §4–§7, §10–§12 always) to keep context focused.

## 11. Forbidden (hard stop)

- Starting the next slice without approval
- Marking work done without running the gate
- `unwrap`/`expect`/`panic!` in production paths; `unsafe` outside `luminex-platform`
- Unbounded channels/buffers; blocking the async runtime
- Deleting, killing, or modifying anything not allowed by §8
- Weakening lints/tests/CSP/capabilities to get green
- Fabricating sensor values, benchmarks, or test results
- Silent deviations from the spec
- Adding `Co-Authored-By:` or any AI/agent attribution trailers to git commits
