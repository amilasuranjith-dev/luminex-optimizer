# Luminex Optimizer — Agent Instructions

- Follow `.agents/rules/rules.md` (binding engineering & security rules) and `.agents/skills/*/SKILL.md` (token-efficient engineering workflows).
- **GIT COMMIT RULE (STRICT):** NEVER add `Co-Authored-By:`, `Signed-off-by:`, `Generated with`, or any AI/Claude attribution trailers to git commits or PR descriptions. Use ONLY the user's configured git author so only the user appears in GitHub/Git contributors.
- Never run `cargo build` between intermediate steps when fast `cargo test` / `tsc --noEmit` / `vitest` suffices; run the full `scripts/verify.ps1` gate once all phases are complete.
