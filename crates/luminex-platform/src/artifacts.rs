//! Multi-stack developer build-artifact discovery and safe deletion (S11).
//!
//! An artifact directory is only ever a candidate when a sibling project marker proves the
//! directory is a regenerable cache (for example `target` next to `Cargo.toml`). Source trees,
//! `.git`, `.env`, `.claude`, SDK homes, and projects with recent activity are never candidates.

use crate::cleaner::{
    directory_has_protected_content, get_dir_size_bounded, is_path_protected, is_reparse_point,
};
use crate::{PlatformError, PlatformResult};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Maximum directory depth below each configured root that the scanner descends into.
pub const MAX_SCAN_DEPTH: usize = 4;
/// Upper bound on candidates returned by one scan, keeping memory bounded.
pub const MAX_CANDIDATES: usize = 500;
/// Depth used when measuring an artifact tree (approximate, depth-limited).
const SIZE_DEPTH: usize = 6;
const MS_PER_DAY: u64 = 86_400_000;

/// Directory names the scanner never descends into.
const SKIP_DIR_NAMES: [&str; 10] = [
    ".git",
    "node_modules",
    "target",
    ".next",
    ".turbo",
    ".vite",
    ".gradle",
    "dist",
    "build",
    "AppData",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/ArtifactKind.ts")]
pub enum ArtifactKind {
    NodeModules,
    NextBuild,
    TurboCache,
    ViteCache,
    DistOutput,
    BuildOutput,
    RustTarget,
    GradleCache,
}

impl ArtifactKind {
    pub const ALL: [ArtifactKind; 8] = [
        ArtifactKind::NodeModules,
        ArtifactKind::NextBuild,
        ArtifactKind::TurboCache,
        ArtifactKind::ViteCache,
        ArtifactKind::DistOutput,
        ArtifactKind::BuildOutput,
        ArtifactKind::RustTarget,
        ArtifactKind::GradleCache,
    ];

    pub fn dir_name(self) -> &'static str {
        match self {
            ArtifactKind::NodeModules => "node_modules",
            ArtifactKind::NextBuild => ".next",
            ArtifactKind::TurboCache => ".turbo",
            ArtifactKind::ViteCache => ".vite",
            ArtifactKind::DistOutput => "dist",
            ArtifactKind::BuildOutput => "build",
            ArtifactKind::RustTarget => "target",
            ArtifactKind::GradleCache => ".gradle",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ArtifactKind::NodeModules => "node_modules",
            ArtifactKind::NextBuild => "Next.js build",
            ArtifactKind::TurboCache => "Turborepo cache",
            ArtifactKind::ViteCache => "Vite cache",
            ArtifactKind::DistOutput => "dist output",
            ArtifactKind::BuildOutput => "build output",
            ArtifactKind::RustTarget => "Rust target",
            ArtifactKind::GradleCache => "Gradle cache",
        }
    }

    pub fn from_dir_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|k| k.dir_name().eq_ignore_ascii_case(name))
    }
}

/// Project marker files found next to a candidate artifact directory.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProjectMarkers {
    pub package_json: bool,
    pub cargo_toml: bool,
    pub gradle: bool,
}

/// Returns the artifact kind only when the sibling project marker proves it is a cache.
pub fn classify_artifact(dir_name: &str, markers: ProjectMarkers) -> Option<ArtifactKind> {
    let kind = ArtifactKind::from_dir_name(dir_name)?;
    let allowed = match kind {
        ArtifactKind::NodeModules
        | ArtifactKind::NextBuild
        | ArtifactKind::TurboCache
        | ArtifactKind::ViteCache
        | ArtifactKind::DistOutput => markers.package_json,
        ArtifactKind::BuildOutput => markers.package_json || markers.gradle,
        ArtifactKind::RustTarget => markers.cargo_toml,
        ArtifactKind::GradleCache => markers.gradle,
    };
    allowed.then_some(kind)
}

pub fn read_markers(project: &Path) -> ProjectMarkers {
    ProjectMarkers {
        package_json: project.join("package.json").is_file(),
        cargo_toml: project.join("Cargo.toml").is_file(),
        gradle: [
            "build.gradle",
            "build.gradle.kts",
            "settings.gradle",
            "settings.gradle.kts",
        ]
        .iter()
        .any(|f| project.join(f).is_file()),
    }
}

fn mtime_ms(path: &Path) -> Option<u64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    let since = modified.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(since.as_millis()).ok()
}

/// Returns true if a `build` or `dist` directory inside a Git repo is explicitly listed in
/// `.gitignore`, preventing deletion of hand-written tracked directories (A-24).
pub fn is_git_ignored_output_dir(project: &Path, dir_name: &str) -> bool {
    if !project.join(".git").exists() {
        return true;
    }
    let Ok(gitignore) = std::fs::read_to_string(project.join(".gitignore")) else {
        return false;
    };
    let target = dir_name.to_ascii_lowercase();
    for raw_line in gitignore.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('!') {
            continue;
        }
        let normalized = trimmed
            .trim_start_matches("**/")
            .trim_start_matches("./")
            .trim_start_matches('/')
            .trim_end_matches("/**")
            .trim_end_matches("/*")
            .trim_end_matches('/')
            .to_ascii_lowercase();
        if normalized == target {
            return true;
        }
    }
    false
}

/// Bounded walk of common source directories (depth <= 2, max 128 entries) to detect recent code
/// edits even when manifest files haven't been touched (A-24).
fn newest_source_mtime_ms(project: &Path) -> u64 {
    const SOURCE_DIRS: [&str; 6] = ["src", "app", "crates", "lib", "pages", "components"];
    const MAX_ENTRIES: usize = 128;
    let mut newest = 0u64;
    let mut visited = 0usize;
    let mut stack: Vec<(PathBuf, usize)> = SOURCE_DIRS
        .iter()
        .map(|name| (project.join(name), 0usize))
        .filter(|(p, _)| p.is_dir() && !is_reparse_point(p))
        .collect();

    while let Some((dir, depth)) = stack.pop() {
        if visited >= MAX_ENTRIES {
            break;
        }
        if let Some(m) = mtime_ms(&dir) {
            newest = newest.max(m);
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            visited = visited.saturating_add(1);
            if visited > MAX_ENTRIES {
                break;
            }
            let path = entry.path();
            if is_reparse_point(&path) {
                continue;
            }
            if let Some(m) = mtime_ms(&path) {
                newest = newest.max(m);
            }
            if depth < 2 && path.is_dir() {
                stack.push((path, depth + 1));
            }
        }
    }
    newest
}

/// Latest activity of a project: newest of its manifests, git metadata, and source tree. `0` means unknown.
pub fn project_last_activity_ms(project: &Path) -> u64 {
    let probes = [
        project.join("package.json"),
        project.join("Cargo.toml"),
        project.join("build.gradle"),
        project.join("build.gradle.kts"),
        project.join("package-lock.json"),
        project.join("Cargo.lock"),
        project.join(".git").join("index"),
        project.join(".git").join("HEAD"),
    ];
    let manifest_max = probes.iter().filter_map(|p| mtime_ms(p)).max().unwrap_or(0);
    manifest_max.max(newest_source_mtime_ms(project))
}

/// A stale artifact directory discovered by the scanner. `artifact_id` is assigned by the
/// caller (the module) and is empty for raw scanner output.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/DevArtifactCandidate.ts")]
pub struct DevArtifactCandidate {
    pub artifact_id: String,
    pub project_path: String,
    pub artifact_path: String,
    pub kind: ArtifactKind,
    #[ts(type = "number")]
    pub size_bytes: u64,
    #[ts(type = "number")]
    pub last_activity_ms: u64,
    pub days_idle: u32,
}

/// Evaluates one artifact directory. Returns `None` when it is protected, has unknown project
/// activity (fail closed), or is not idle for at least `staleness_days`.
fn evaluate_candidate(
    project: &Path,
    artifact: &Path,
    kind: ArtifactKind,
    staleness_days: u32,
    now_ms: u64,
) -> Option<DevArtifactCandidate> {
    if is_path_protected(artifact).0
        || is_path_protected(project).0
        || is_reparse_point(artifact)
        || is_reparse_point(project)
    {
        return None;
    }
    if directory_has_protected_content(artifact).0 {
        // Any nested .git/.env/.claude/.ssh/.gnupg/SDK home or reparse point shields the
        // entire artifact directory from being counted as a cleanable candidate.
        return None;
    }
    if matches!(kind, ArtifactKind::BuildOutput | ArtifactKind::DistOutput)
        && !is_git_ignored_output_dir(project, kind.dir_name())
    {
        // In a Git repo, skip `build` / `dist` unless explicitly gitignored so hand-written
        // tracked files are never treated as disposable build artifacts (A-24).
        return None;
    }
    let last = project_last_activity_ms(project);
    if last == 0 {
        return None;
    }
    let days_idle = now_ms.saturating_sub(last) / MS_PER_DAY;
    if days_idle < u64::from(staleness_days) {
        return None;
    }
    Some(DevArtifactCandidate {
        artifact_id: String::new(),
        project_path: project.display().to_string(),
        artifact_path: artifact.display().to_string(),
        kind,
        size_bytes: get_dir_size_bounded(artifact, SIZE_DEPTH),
        last_activity_ms: last,
        days_idle: u32::try_from(days_idle).unwrap_or(u32::MAX),
    })
}

/// Bounded scan of `roots` for stale, marker-verified artifact directories.
pub fn scan_dev_artifacts(
    roots: &[PathBuf],
    staleness_days: u32,
    now_ms: u64,
) -> Vec<DevArtifactCandidate> {
    let mut out = Vec::new();
    let mut stack: Vec<(PathBuf, usize)> = roots.iter().map(|r| (r.clone(), 0)).collect();

    while let Some((dir, depth)) = stack.pop() {
        if out.len() >= MAX_CANDIDATES {
            break;
        }
        if is_path_protected(&dir).0 || is_reparse_point(&dir) {
            continue;
        }
        let markers = read_markers(&dir);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if out.len() >= MAX_CANDIDATES {
                break;
            }
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if is_reparse_point(&path) || !path.is_dir() {
                continue;
            }
            if let Some(kind) = classify_artifact(&name, markers) {
                // Evaluate the artifact but never descend into it.
                if let Some(candidate) =
                    evaluate_candidate(&dir, &path, kind, staleness_days, now_ms)
                {
                    out.push(candidate);
                }
                continue;
            }
            let skipped = SKIP_DIR_NAMES.iter().any(|s| s.eq_ignore_ascii_case(&name));
            if !skipped && depth < MAX_SCAN_DEPTH {
                stack.push((path, depth + 1));
            }
        }
    }
    out
}

/// Re-validates one artifact directory without touching it. Returns its measured size.
/// A missing directory validates as `Ok(0)`. Every check runs again at execute time.
pub fn validate_dev_artifact(
    project: &Path,
    artifact: &Path,
    kind: ArtifactKind,
    staleness_days: u32,
    now_ms: u64,
) -> PlatformResult<u64> {
    // The artifact must be a direct child of the project and carry the expected name.
    let name_matches = artifact
        .file_name()
        .map(|n| n.to_string_lossy().eq_ignore_ascii_case(kind.dir_name()))
        .unwrap_or(false);
    if !name_matches || artifact.parent() != Some(project) {
        return Err(PlatformError::AccessDenied);
    }
    if is_path_protected(project).0 || is_path_protected(artifact).0 {
        return Err(PlatformError::ProtectedProcess(format!(
            "Developer Shield prevented deletion of {}",
            artifact.display()
        )));
    }
    if is_reparse_point(project) || is_reparse_point(artifact) {
        return Err(PlatformError::AccessDenied);
    }
    if classify_artifact(kind.dir_name(), read_markers(project)) != Some(kind) {
        return Err(PlatformError::AccessDenied);
    }
    if !artifact.exists() {
        return Ok(0);
    }
    let (has_protected, reason) = directory_has_protected_content(artifact);
    if has_protected {
        return Err(PlatformError::ProtectedProcess(format!(
            "Developer Shield prevented deletion of {}: {}",
            artifact.display(),
            reason
        )));
    }
    let Some(current) = evaluate_candidate(project, artifact, kind, staleness_days, now_ms) else {
        // No longer stale, or activity can no longer be proven.
        return Err(PlatformError::AccessDenied);
    };
    Ok(current.size_bytes)
}

/// Validates, then deletes one artifact directory. Partial removal is reported as
/// `PartialDeletion` so the audit log never records it as a clean skip.
pub fn delete_dev_artifact(
    project: &Path,
    artifact: &Path,
    kind: ArtifactKind,
    staleness_days: u32,
    now_ms: u64,
) -> PlatformResult<u64> {
    let size = validate_dev_artifact(project, artifact, kind, staleness_days, now_ms)?;
    if !artifact.exists() {
        return Ok(0);
    }
    match std::fs::remove_dir_all(artifact) {
        Ok(()) => Ok(size),
        Err(e) if artifact.exists() => Err(PlatformError::PartialDeletion(format!(
            "{}: {}",
            artifact.display(),
            e
        ))),
        Err(_) => Ok(size),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = MS_PER_DAY;

    fn temp_project(tag: &str, files: &[&str]) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "luminex_artifacts_{}_{}",
            tag,
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        for f in files {
            let p = root.join(f);
            if let Some(parent) = p.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&p, b"x");
        }
        root
    }

    #[test]
    fn classifier_requires_matching_marker() {
        let node = ProjectMarkers {
            package_json: true,
            ..Default::default()
        };
        let rust = ProjectMarkers {
            cargo_toml: true,
            ..Default::default()
        };
        let none = ProjectMarkers::default();
        assert_eq!(
            classify_artifact("node_modules", node),
            Some(ArtifactKind::NodeModules)
        );
        assert_eq!(
            classify_artifact("target", rust),
            Some(ArtifactKind::RustTarget)
        );
        assert_eq!(
            classify_artifact("target", node),
            None,
            "target needs Cargo.toml"
        );
        assert_eq!(classify_artifact("node_modules", none), None);
        assert_eq!(
            classify_artifact("src", node),
            None,
            "source dirs are never artifacts"
        );
        assert_eq!(
            classify_artifact(".git", node),
            None,
            ".git is never an artifact"
        );
        assert_eq!(
            classify_artifact(
                "build",
                ProjectMarkers {
                    gradle: true,
                    ..Default::default()
                }
            ),
            Some(ArtifactKind::BuildOutput)
        );
    }

    #[test]
    fn stale_artifact_is_reported_and_fresh_one_is_not() {
        let root = temp_project(
            "scan",
            &["proj/package.json", "proj/node_modules/pkg/index.js"],
        );
        let proj = root.join("proj");
        let now = project_last_activity_ms(&proj);
        assert!(now > 0);

        // Fresh: nothing is idle for 14 days yet.
        assert!(scan_dev_artifacts(std::slice::from_ref(&root), 14, now).is_empty());
        // 20 days later: the node_modules artifact is stale.
        let later = now + 20 * DAY;
        let found = scan_dev_artifacts(std::slice::from_ref(&root), 14, later);
        assert_eq!(found.len(), 1);
        assert_eq!(
            found.first().map(|c| c.kind),
            Some(ArtifactKind::NodeModules)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn delete_refuses_wrong_name_missing_marker_and_fresh_projects() {
        let root = temp_project(
            "del",
            &[
                "proj/package.json",
                "proj/node_modules/a.js",
                "proj/src/main.ts",
            ],
        );
        let proj = root.join("proj");
        let now = project_last_activity_ms(&proj);
        let later = now + 30 * DAY;

        // Source directory is never deletable.
        assert!(delete_dev_artifact(
            &proj,
            &proj.join("src"),
            ArtifactKind::NodeModules,
            14,
            later
        )
        .is_err());
        // Wrong kind for the directory name.
        assert!(delete_dev_artifact(
            &proj,
            &proj.join("node_modules"),
            ArtifactKind::RustTarget,
            14,
            later
        )
        .is_err());
        // Fresh project: refused even though the kind matches.
        assert!(delete_dev_artifact(
            &proj,
            &proj.join("node_modules"),
            ArtifactKind::NodeModules,
            14,
            now
        )
        .is_err());
        assert!(
            proj.join("node_modules").exists(),
            "refused deletes must not touch disk"
        );

        // Stale, correct kind: deleted and size reported.
        let freed = delete_dev_artifact(
            &proj,
            &proj.join("node_modules"),
            ArtifactKind::NodeModules,
            14,
            later,
        );
        assert!(freed.is_ok());
        assert!(!proj.join("node_modules").exists());
        assert!(
            proj.join("src").join("main.ts").exists(),
            "source must survive"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn artifact_with_nested_git_or_env_is_never_scanned_or_deleted() {
        for (tag, nested) in [
            ("nested_git", "proj/node_modules/sub/.git/config"),
            ("nested_env", "proj/node_modules/sub/.env.production"),
        ] {
            let root = temp_project(
                tag,
                &[
                    "proj/package.json",
                    "proj/node_modules/pkg/index.js",
                    nested,
                    "proj/src/main.ts",
                ],
            );
            let proj = root.join("proj");
            let now = project_last_activity_ms(&proj);
            let later = now + 30 * DAY;

            let found = scan_dev_artifacts(std::slice::from_ref(&root), 14, later);
            assert!(
                found.is_empty(),
                "artifact containing nested {nested} must not be listed"
            );

            let del = delete_dev_artifact(
                &proj,
                &proj.join("node_modules"),
                ArtifactKind::NodeModules,
                14,
                later,
            );
            assert!(
                matches!(del, Err(PlatformError::ProtectedProcess(_))),
                "artifact containing nested {nested} must be refused"
            );
            assert!(
                proj.join("node_modules").exists(),
                "refused directory must stay on disk"
            );
            assert!(
                proj.join("node_modules")
                    .join("pkg")
                    .join("index.js")
                    .exists(),
                "nested artifact content must survive refusal"
            );
            let _ = std::fs::remove_dir_all(&root);
        }
    }

    #[test]
    fn unignored_git_build_and_dist_dirs_are_skipped_while_gitignored_ones_are_found() {
        let tracked = temp_project(
            "tracked_dist",
            &[
                "proj/package.json",
                "proj/.git/HEAD",
                "proj/dist/handwritten.js",
            ],
        );
        let tracked_proj = tracked.join("proj");
        let later = project_last_activity_ms(&tracked_proj) + 30 * DAY;
        assert!(scan_dev_artifacts(std::slice::from_ref(&tracked), 14, later).is_empty());
        let _ = std::fs::remove_dir_all(&tracked);

        let ignored = temp_project(
            "ignored_dist",
            &["proj/package.json", "proj/.git/HEAD", "proj/dist/bundle.js"],
        );
        let ignored_proj = ignored.join("proj");
        let _ = std::fs::write(ignored_proj.join(".gitignore"), "node_modules/\ndist/\n");
        let later_ign = project_last_activity_ms(&ignored_proj) + 30 * DAY;
        let found = scan_dev_artifacts(std::slice::from_ref(&ignored), 14, later_ign);
        assert_eq!(found.len(), 1);
        assert_eq!(
            found.first().map(|c| c.kind),
            Some(ArtifactKind::DistOutput)
        );
        let _ = std::fs::remove_dir_all(&ignored);
    }
}
