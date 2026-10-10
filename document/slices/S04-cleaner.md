# Slice Brief: S04 — Developer Shield & System Cleaner

**Slice ID:** `S04`  
**Vertical Slice Name:** Developer Shield & System Cleaner (`cleaner`)  
**Status:** In Progress  
**Specification Reference:** `docs/architecture.md` §8.4, §10, §14

---

## 1. Summary & User-Facing Value
Developer workstations accumulate tens of gigabytes of build artifacts, package manager caches (npm, pip, Gradle, Cargo), crash dumps, and browser cache data. Generic system cleaners (e.g. CCleaner) present catastrophic risks to developers by inadvertently wiping active Git working trees, Android SDK platforms, emulator disks, `.env` files, SSH keys, or cloud credentials (`.aws`, `.azure`, `.kube`).

Slice S04 implements the **Developer Shield & System Cleaner**:
1. **Allowlist-First + Strict Deny-List Safety Architecture:** Only paths inside strictly verified category roots are candidates. A non-bypassable Developer Shield deny-list guarantees that sensitive developer assets (`.git`, `.ssh`, `.aws`, `.env`, Android SDK, WSL/Docker VHDX, `gradle.properties`, etc.) are never scanned, staged, or deleted.
2. **Reparse Point (Junction/Symlink) Protection:** Directory traversals strictly reject following junctions or symbolic links, preventing directory traversal escapes.
3. **Two-Phase Destruction Model:** A read-only `Scan` produces a stored `CleanPlan` with an unforgeable token. `Execute` re-validates each item at runtime before any file modification.
4. **Dry-Run Parity:** Supports full dry-run execution simulating cleanup before committing disk changes.
5. **Audit Logging & Retention:** Every deleted byte is logged to SQLite (`cleaner_audit`) for transparent accountability and compliance.

---

## 2. Exact Acceptance Criteria
1. **Safety Shield & Deny-List Enforcement:**
   - Canonicalizes paths (normalizing 8.3 short names and case) before evaluation.
   - Deny-list strictly shields:
     - `.git` directories and working tree files.
     - `.ssh`, `.aws`, `.azure`, `.kube`, `.gnupg`.
     - Environment secrets: `.env*`, `.npmrc`, `gradle.properties`, `settings.xml`.
     - Android SDK (`AppData\Local\Android\Sdk`), AVDs (`.android\avd`), ADB keys.
     - Hypervisor disks: WSL distro `ext4.vhdx`, Docker VM images.
   - Verified in unit and property tests with mock files.
2. **Reparse Point Guard:**
   - Skips NTFS junctions and directory symlinks during scan to prevent recursive deletion of linked user targets.
3. **Clean Categories:**
   - `SystemJunk`: Windows `%TEMP%`, user `AppData\Local\Temp`, WER crash dumps.
   - `BrowserCaches`: Edge, Chrome, Brave cache folders (strictly excluding cookies, passwords, bookmarks, sessions). Skipped if browser is running.
   - `DevCaches`: npm cache (`%AppData%\npm-cache`), Gradle cache, pip cache, opt-in Cargo cache.
4. **Two-Phase Plan Preview & Execution:**
   - `preview_clean_plan(categories)` returns a stored `plan_id` with 10m TTL.
   - `execute_clean_plan(plan_id, selected_paths, dry_run)` re-checks every path against allowlist and deny-list.
   - In-use files returning `ERROR_SHARING_VIOLATION` are gracefully skipped and reported; no forced unlocking.
5. **SQLite Audit Trail:**
   - Database migration 3 creates `cleaner_audit`.
   - Records timestamp, category, path, bytes freed, and dry-run flag.
6. **UI & Kill-Switch:**
   - Category tree view with risk levels (`Safe`, `Moderate`).
   - Dry-Run vs Execute mode toggle.
   - Progress bar during execution and audit history drawer.
   - Toggling `enable_cleaner: false` stops scanning and disables clean actions.

---

## 3. Invariants & Negative Guarantees
- **No Developer Asset Deletion:** Never touches `.git`, `.ssh`, `.aws`, `.env`, keystores, or disk images.
- **No Direct Root Deletion:** Category roots (e.g. `Temp`) are never deleted—only their contents.
- **No Unvalidated Deletions:** Deletion only operates on pre-validated, unexpired stored plans.
- **No Real System Deletion in Automated Tests:** All automated tests execute strictly against isolated temp directories.
- **Zero Panic / Zero Unwrap:** `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]` strictly enforced.

---

## 4. Platform Layer API & Test Double Spec
`crates/luminex-platform/src/cleaner.rs`:
```rust
#[async_trait::async_trait]
pub trait CleanerProbe: Send + Sync {
    async fn scan_category(&self, category: CleanCategory) -> PlatformResult<Vec<CleanCandidate>>;
    async fn delete_file_or_dir(&self, path: &Path, to_trash: bool) -> PlatformResult<u64>;
    async fn is_process_running(&self, exe_name: &str) -> PlatformResult<bool>;
}
```
- `WindowsCleanerProbe`: Win32 filesystem traversal, `FILE_ATTRIBUTE_REPARSE_POINT` inspection, canonical path expansion.
- `FakeCleanerProbe`: In-memory and temp-directory test double verifying deny-list protection, dry-run parity, and locked-file skips.

---

## 5. IPC Contract
- `preview_clean_plan(categories: Vec<CleanCategory>) -> Result<CleanPreviewResponse, IpcError>`
- `execute_clean_plan(plan_id: String, selected_paths: Vec<String>, dry_run: bool) -> Result<CleanExecutionReport, IpcError>`
- `get_cleaner_audit_history() -> Result<Vec<CleanerAuditEntry>, IpcError>`

---

## 6. Verification Steps
1. Unit tests proving that protected developer directories (`.git`, `.ssh`, `.env`, etc.) are never returned as clean candidates.
2. Test proving that dry-run returns accurate freed-bytes prediction without deleting files.
3. Test proving execution actually deletes candidates and logs rows to `cleaner_audit`.
4. Test proving in-use/locked files do not crash the pipeline.
5. Passing `scripts/verify.ps1` with Exit Code 0.
