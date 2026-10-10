---
name: luminex-secure-resilient-code
description: Crash-proof and vulnerability-free engineering standards for Luminex Optimizer (Tauri 2 + Rust + React/TypeScript, Windows).
---

# Luminex Secure & Resilient Coding Standard

This document details mandatory implementation patterns and the hostile self-review checklist for Luminex Optimizer.

---

## 1. Zero-Crash Rust Patterns

### 1.1 Error Propagation
* **No `unwrap()`, `expect()`, or raw indexing (`slice[i]`).** Use `.get()`, pattern matching, or `ok_or_else()`.
* Every fallible function returns `AppResult<T>`.
* Crate headers must contain:
  ```rust
  #![deny(
      clippy::unwrap_used,
      clippy::expect_used,
      clippy::panic,
      clippy::indexing_slicing,
      clippy::todo,
      clippy::unimplemented,
      clippy::dbg_macro
  )]
  #![forbid(unsafe_code)]
  ```
  *(Note: `luminex-platform` is the sole crate permitted to use `unsafe`, guarded by explicit `// SAFETY:` comments).*

### 1.2 Arithmetic & Counters
* System counters (bandwidth deltas, bytes, percentages) must use `checked_*` or `saturating_*` arithmetic.
* Handle clock skews, counter resets, and negative deltas gracefully.

### 1.3 Asynchronous Execution & Memory Safety
* **Never block the async runtime.** Offload blocking Win32, WMI, and SQLite work to `tokio::task::spawn_blocking` or dedicated threads.
* Samplers must publish to a `tokio::sync::watch` channel or use bounded `mpsc` with `try_send`. Never `.await` a send from a high-frequency sampler.
* Every spawned background task must hold a `CancellationToken` and be joined or cancelled on module `stop()`.
* Retain time-series samples in fixed-capacity ring buffers (`VecDeque`) with bounded limits (e.g. 60 points).

---

## 2. Windows FFI & Privilege Separation

### 2.1 The `luminex-platform` Crate
* Win32 and COM calls reside strictly in `luminex-platform`, wrapped by safe Rust traits (`SystemProbe`, `ProcessApi`, `DiskApi`).
* Windows API handles must use RAII types (`windows::core::Owned`, `std::os::windows::io::OwnedHandle`).
* Always verify return codes and map `GetLastError` / `HRESULT` into strongly typed `PlatformError` variants.
* System DLLs must be loaded via absolute paths or with `LOAD_LIBRARY_SEARCH_SYSTEM32`.

### 2.2 Elevation Model
* The main GUI app remains `asInvoker`.
* The `luminex-helper` binary runs on demand with UAC for operations strictly requiring elevation (`WriteHostsBlock`, `WriteSystemPath`, `PartitionQuery`).
* Operations use a closed enum; no arbitrary shell execution or arbitrary file writes.

---

## 3. Destructive Operation Guardrails

1. **Allowlist First:** Only explicit whitelisted directory roots are scan candidates.
2. **Deny-List Wins:** Protected paths (Git repos, SSH keys, cloud tokens, active SDKs, emulators) override allowlists.
3. **Two-Phase Commit:**
   * Step 1: `preview_*` generates and caches a stored plan with a unique `plan_id`.
   * Step 2: `execute_*(plan_id)` executes only the pre-computed plan. The frontend never passes raw paths or PIDs to destructive endpoints.
4. **Re-Validation at Execution Time:** Verify file existence, canonical paths (no symlink traversal), and process creation time (preventing PID reuse attacks).
5. **Reversible by Default:** User files go to the Recycle Bin. Backup files are recorded prior to modifying system settings.
6. **Immutable Audit Trail:** Record all actions in `cleaner_audit` in SQLite.

---

## 4. Hostile Self-Review Checklist

Before marking any slice READY, conduct a review from the perspective of an adversarial reviewer:

- [ ] **Panics:** Could any combination of malformed input, missing files, or absent registry keys trigger a panic?
- [ ] **Resource Leaks:** Does calling `stop()` on this module cancel all background tasks, close all file/pipe handles, and drop COM initializations?
- [ ] **Deadlocks:** Are there any `.await` calls held while retaining an async mutex or channel lock?
- [ ] **Privilege Escalation:** Could an untrusted local user or process inject commands or paths into `luminex-helper`?
- [ ] **Data Loss:** Could any path canonicalization bug, symlink, or junction lead to deleting user data outside the intended target?
- [ ] **Memory Growth:** Does memory stay flat during continuous 10-minute operation?
- [ ] **Error Transparency:** Does the UI clearly convey degraded, failed, or permission-denied states instead of hanging or failing silently?
