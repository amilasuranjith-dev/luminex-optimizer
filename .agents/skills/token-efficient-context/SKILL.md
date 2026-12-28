---
name: token-efficient-context
description: >-
  Use on every multi-file task to minimize token usage while maintaining full
  accuracy. Enforces targeted search, bounded reads, parallel batching, and
  source-grounded coding (adapted from addyosmani/agent-skills context-engineering).
---

# Token-Efficient Context Engineering

Keep context lean, high-signal, and strictly grounded in actual files.

## Rules

1. **Search Before Reading:** Locate exact symbols/lines with grep/search first; read only the relevant line range (`StartLine`/`EndLine`), never entire large files unless editing across them.
2. **Batch Independent Calls:** Issue parallel read/search/edit calls in a single turn instead of serial one-by-one turns.
3. **Never Re-Read Unchanged Files:** Reuse facts already loaded in the session; do not dump full build/test logs when exit codes + failing lines suffice.
4. **Scoped Doc Loading:** Read only the slice-relevant sections of `docs/LUMINEX-SRS.md` and `docs/PROGRESS.md` rather than loading every historical report.
5. **Source-Grounded Edits:** Never guess APIs, struct fields, or IPC names—verify the exact Rust DTO or `src/bindings/*.ts` file before editing.
6. **Concise Outputs:** Report file:line evidence, command exit codes, and next actions without filler.

## Anti-Rationalization Table

| Excuse | Reality |
| :--- | :--- |
| "Let me read the whole 1,000-line file just in case." | Wastes thousands of tokens; grep the symbol and read ±40 lines. |
| "I'll run checks one command at a time." | Chain checks in one shell call or run `scripts/verify.ps1`. |
| "I remember how that IPC signature looks." | Always verify the exact signature/binding to prevent rework loops. |
