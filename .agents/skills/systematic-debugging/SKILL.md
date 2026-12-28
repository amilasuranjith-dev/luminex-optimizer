---
name: systematic-debugging
description: >-
  Use whenever investigating any bug, test failure, build error, or unexpected
  runtime behavior before proposing or applying a fix (adapted from
  obra/superpowers systematic-debugging and addyosmani/agent-skills
  debugging-and-error-recovery).
---

# Systematic Debugging

Never guess-and-patch. Isolate the exact root cause with evidence first.

## 4-Phase Protocol

1. **Reproduce & Observe:**
   - Capture the exact error message, stack trace, failing command, or UI state.
   - Read the exact `file:line` involved—never hypothesize from memory.
2. **Trace & Isolate Root Cause:**
   - Trace dataflow end-to-end (`UI -> Zustand -> IPC -> Rust -> Platform/SQLite/OS`).
   - Identify the **single root cause** (not just a downstream symptom).
   - **2-Attempt Rule:** If two hypotheses fail, STOP editing and inspect actual runtime state, types, or logs before trying again.
3. **Lock With a Regression Test:**
   - Write a minimal failing test reproducing the exact bug (e.g., bypass URL, malformed JSON, fail-open guard, disabled module call).
4. **Minimal Fix & Verify:**
   - Apply the smallest clean fix targeting the root cause.
   - Confirm the new regression test passes AND run `scripts/verify.ps1` to verify zero regressions.

## Anti-Rationalization Table

| Excuse | Reality |
| :--- | :--- |
| "Let me try tweaking this and see if it passes." | Shotgun edits waste tokens and mask real bugs. |
| "The test is flaky, let me relax the assertion." | Weakening tests is forbidden; fix the underlying race or defect. |
| "It worked locally once, no regression test needed." | Without a regression test, the bug will return in future refactors. |
