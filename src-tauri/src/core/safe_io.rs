//! Shared filesystem guards for the S13 (AI Studio) and S14 (Daily Hub) modules.
//!
//! Links and reparse points are never followed. Every write goes through a unique temporary
//! file that is fsynced before it is renamed into place, and backups are created with
//! `create_new` so an existing backup is never clobbered.

use crate::core::error::{AppError, AppResult};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Default CAREER-HUB root shared by the Daily Hub and the AI Studio post archive.
/// Left empty so no personal machine paths are hardcoded in source (A-31).
pub const DEFAULT_CAREER_HUB_ROOT: &str = "";

#[cfg(windows)]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Runs a blocking closure on the blocking pool (filesystem, SQLite, subprocess work).
pub async fn run_blocking<T, F>(f: F) -> AppResult<T>
where
    F: FnOnce() -> AppResult<T> + Send + 'static,
    T: Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| AppError::Internal(format!("Join error: {}", e)))?
}

/// True when `path` itself is a symlink or a Windows reparse point (junctions included).
/// The link target is never followed.
pub fn is_link_or_reparse(path: &Path) -> AppResult<bool> {
    let meta = std::fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Ok(true);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Fails if `path` exists and is a link or reparse point. A missing path is fine.
fn reject_existing_link(path: &Path) -> AppResult<()> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => {
            if is_link_or_reparse(path)? {
                return Err(AppError::Validation(
                    "Refusing to follow a symlink or junction".to_string(),
                ));
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Resolves a user-configured root directory: absolute, existing, not a link, no `..`.
/// Returns the canonical path used for all later confinement checks.
pub fn resolve_confined_root(raw: &str) -> AppResult<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 260 {
        return Err(AppError::Validation(
            "Root path must be between 1 and 260 characters".to_string(),
        ));
    }
    let candidate = PathBuf::from(trimmed);
    if !candidate.is_absolute() {
        return Err(AppError::Validation(
            "Root path must be absolute".to_string(),
        ));
    }
    if candidate
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(AppError::Validation(
            "Root path must not contain '..'".to_string(),
        ));
    }
    if !candidate.exists() {
        return Err(AppError::Validation(
            "Root directory does not exist".to_string(),
        ));
    }
    if is_link_or_reparse(&candidate)? {
        return Err(AppError::Validation(
            "Root path must not be a symlink or junction".to_string(),
        ));
    }
    if !candidate.is_dir() {
        return Err(AppError::Validation(
            "Root path is not a directory".to_string(),
        ));
    }
    Ok(std::fs::canonicalize(&candidate)?)
}

/// Accepts only a single plain path component: no separators, no `..`, no drive prefix.
pub fn validate_plain_file_name(name: &str) -> AppResult<()> {
    let mut parts = Path::new(name).components();
    let single_normal = matches!(
        (parts.next(), parts.next()),
        (Some(Component::Normal(_)), None)
    );
    if single_normal && !name.is_empty() && name.len() <= 128 && !name.contains(':') {
        Ok(())
    } else {
        Err(AppError::Validation("Invalid file name".to_string()))
    }
}

/// Joins a validated plain file name onto an already-canonical root.
pub fn confined_child(canonical_root: &Path, name: &str) -> AppResult<PathBuf> {
    validate_plain_file_name(name)?;
    let child = canonical_root.join(name);
    if child.parent() != Some(canonical_root) {
        return Err(AppError::Internal(
            "Resolved path escaped its confinement root".to_string(),
        ));
    }
    reject_existing_link(&child)?;
    Ok(child)
}

/// Text read from a capped window of a file.
pub struct CappedText {
    pub text: String,
    pub truncated: bool,
    pub total_bytes: u64,
}

/// Reads at most `cap` bytes of a regular, non-link file. `tail` reads the last `cap` bytes.
/// Returns `Ok(None)` when the file does not exist.
pub fn read_capped_text(path: &Path, cap: u64, tail: bool) -> AppResult<Option<CappedText>> {
    reject_existing_link(path)?;
    let mut file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(AppError::Validation("Expected a regular file".to_string()));
    }
    let total = meta.len();
    let truncated = total > cap;
    if tail && truncated {
        file.seek(SeekFrom::Start(total.saturating_sub(cap)))?;
    }
    let mut buf = Vec::new();
    file.take(cap).read_to_end(&mut buf)?;
    Ok(Some(CappedText {
        text: String::from_utf8_lossy(&buf).into_owned(),
        truncated,
        total_bytes: total,
    }))
}

fn write_and_sync(file: &mut std::fs::File, content: &[u8]) -> AppResult<()> {
    file.write_all(content)?;
    file.sync_all()?;
    Ok(())
}

/// Creates a uniquely named temporary file next to `target`, using `create_new`.
fn create_unique_sibling(target: &Path, tag: &str) -> AppResult<(PathBuf, std::fs::File)> {
    let parent = target
        .parent()
        .ok_or_else(|| AppError::Internal("Target has no parent directory".to_string()))?;
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| AppError::Internal("Target has no file name".to_string()))?;
    for attempt in 0u32..100 {
        let candidate = parent.join(format!(
            ".{}.{}-{}-{}-{}.tmp",
            file_name,
            tag,
            std::process::id(),
            now_ms(),
            attempt
        ));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => return Ok((candidate, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(AppError::Internal(
        "Could not allocate a unique temporary file".to_string(),
    ))
}

/// Creates `target` with `content` only if it does not already exist.
///
/// The content is written to a temp file and hard-linked to the target, which fails with
/// `AlreadyExists` instead of replacing an existing file. Returns `AppError::Io` with
/// `ErrorKind::AlreadyExists` in that case.
pub fn create_new_atomic(target: &Path, content: &[u8]) -> AppResult<()> {
    reject_existing_link(target)?;
    let (tmp_path, mut tmp) = create_unique_sibling(target, "new")?;
    let outcome = match write_and_sync(&mut tmp, content) {
        Ok(()) => std::fs::hard_link(&tmp_path, target),
        Err(e) => {
            drop(tmp);
            let _ = std::fs::remove_file(&tmp_path);
            return Err(e);
        }
    };
    drop(tmp);
    let _ = std::fs::remove_file(&tmp_path);
    outcome.map_err(AppError::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(prefix: &str) -> AppResult<PathBuf> {
        let dir = std::env::temp_dir().join(format!("{}_{}", prefix, now_ms()));
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    #[test]
    fn plain_file_names_are_confined() {
        assert!(validate_plain_file_name("TODAY.md").is_ok());
        for bad in [
            "..",
            "../x.md",
            "a/b.md",
            "a\\b.md",
            "C:x.md",
            "",
            "x".repeat(200).as_str(),
        ] {
            assert!(
                validate_plain_file_name(bad).is_err(),
                "must reject {bad:?}"
            );
        }
    }

    #[test]
    fn create_new_never_clobbers() -> AppResult<()> {
        let dir = scratch("luminex_safe_new")?;
        let root = std::fs::canonicalize(&dir)?;
        let target = confined_child(&root, "note.md")?;
        create_new_atomic(&target, b"first")?;
        let second = create_new_atomic(&target, b"second");
        assert!(
            matches!(second, Err(AppError::Io(ref e)) if e.kind() == std::io::ErrorKind::AlreadyExists)
        );
        assert_eq!(std::fs::read_to_string(&target)?, "first");
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn capped_read_reports_truncation_and_tail() -> AppResult<()> {
        let dir = scratch("luminex_safe_read")?;
        let path = dir.join("big.md");
        let mut payload = vec![b'a'; 1000];
        payload.extend_from_slice(b"TAIL");
        std::fs::write(&path, &payload)?;

        let head = read_capped_text(&path, 100, false)?
            .ok_or_else(|| AppError::Internal("missing".into()))?;
        assert!(head.truncated);
        assert_eq!(head.text.len(), 100);
        assert_eq!(head.total_bytes, 1004);

        let tail = read_capped_text(&path, 100, true)?
            .ok_or_else(|| AppError::Internal("missing".into()))?;
        assert!(tail.text.ends_with("TAIL"));

        assert!(read_capped_text(&dir.join("absent.md"), 100, false)?.is_none());
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn root_resolution_rejects_relative_and_parent_paths() {
        assert!(resolve_confined_root("relative\\path").is_err());
        assert!(resolve_confined_root("C:\\temp\\..\\etc").is_err());
        assert!(resolve_confined_root("").is_err());
    }
}
