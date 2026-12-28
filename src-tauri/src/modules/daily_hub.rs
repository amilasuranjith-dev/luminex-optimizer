//! S14 Daily Focus Board and read-only cloud VPN quota monitor.

use crate::core::bounded_process::{run_bounded, BoundedOutput};
use crate::core::error::{AppError, AppResult};
use crate::core::module::{LuminexModule, ModuleContext, ModuleHealth};
use crate::core::safe_io::{self, confined_child, read_capped_text, run_blocking};
use crate::storage::db::{AppDb, VpnServerRow};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio_util::sync::CancellationToken;
use ts_rs::TS;

const MODULE_ID: &str = "daily_hub";
const CAREER_ROOT_SETTING: &str = "career_hub.root";
const MAX_DOCUMENT_BYTES: u64 = 64 * 1024;
const SSH_TIMEOUT: Duration = Duration::from_secs(12);
const SSH_OUTPUT_CAP: usize = 4096;
const SSH_REMOTE_COMMAND: &str =
    "sqlite3 -readonly /etc/x-ui/x-ui.db \"SELECT COALESCE(SUM(up + down), 0) FROM client_traffics;\"";
const DEFAULT_CAREER_ROOT: &str = safe_io::DEFAULT_CAREER_HUB_ROOT;

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../src/bindings/DailyHubStatus.ts")]
pub struct DailyHubStatus {
    pub career_hub_root: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../src/bindings/DailyFocus.ts")]
pub struct DailyFocus {
    pub text: String,
    pub missing: bool,
    pub truncated: bool,
    pub rule_of_two_warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../src/bindings/GoalItem.ts")]
pub struct GoalItem {
    pub line_index: u32,
    pub text: String,
    pub checked: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../src/bindings/GoalsResponse.ts")]
pub struct GoalsResponse {
    pub goals: Vec<GoalItem>,
    pub missing: bool,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../src/bindings/VpnServer.ts")]
pub struct VpnServer {
    pub id: String,
    pub label: String,
    pub host: String,
    pub port: u16,
    pub ssh_user: String,
    pub monthly_cap_gb: f64,
    pub last_used_gb: Option<f64>,
    #[ts(type = "number | null")]
    pub last_checked_ms: Option<u64>,
    pub last_error: Option<String>,
}

impl From<VpnServerRow> for VpnServer {
    fn from(row: VpnServerRow) -> Self {
        Self {
            id: row.id,
            label: row.label,
            host: row.host,
            port: row.port,
            ssh_user: row.ssh_user,
            monthly_cap_gb: row.monthly_cap_gb,
            last_used_gb: row.last_used_gb,
            last_checked_ms: row.last_checked_ms,
            last_error: row.last_error,
        }
    }
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "../../src/bindings/VpnServerInput.ts")]
pub struct VpnServerInput {
    pub id: String,
    pub label: String,
    pub host: String,
    pub port: u32,
    pub ssh_user: String,
    pub monthly_cap_gb: f64,
}

pub trait VpnSshProbe: Send + Sync {
    fn run(&self, args: &[String]) -> AppResult<BoundedOutput>;
}

struct SystemVpnSshProbe;

impl VpnSshProbe for SystemVpnSshProbe {
    fn run(&self, args: &[String]) -> AppResult<BoundedOutput> {
        run_bounded("ssh", args, SSH_TIMEOUT, SSH_OUTPUT_CAP)
    }
}

pub struct DailyHubModule {
    db: Arc<AppDb>,
    ssh_probe: Arc<dyn VpnSshProbe>,
    health: Arc<RwLock<ModuleHealth>>,
    cancel_token: Arc<RwLock<Option<CancellationToken>>>,
}

impl DailyHubModule {
    pub fn new(db: Arc<AppDb>) -> Self {
        Self::with_ssh_probe(db, Arc::new(SystemVpnSshProbe))
    }

    fn with_ssh_probe(db: Arc<AppDb>, ssh_probe: Arc<dyn VpnSshProbe>) -> Self {
        Self {
            db,
            ssh_probe,
            health: Arc::new(RwLock::new(ModuleHealth::Disabled)),
            cancel_token: Arc::new(RwLock::new(None)),
        }
    }

    fn ensure_running(&self) -> AppResult<()> {
        if *self.health.read() == ModuleHealth::Disabled {
            return Err(AppError::Module {
                id: MODULE_ID.to_string(),
                reason: "Daily Hub module is disabled in Settings".to_string(),
            });
        }
        Ok(())
    }

    pub async fn status(&self) -> AppResult<DailyHubStatus> {
        let db = self.db.clone();
        let enabled = *self.health.read() != ModuleHealth::Disabled;
        run_blocking(move || {
            let root = configured_root(&db)?;
            Ok(DailyHubStatus {
                career_hub_root: root.to_string_lossy().into_owned(),
                enabled,
            })
        })
        .await
    }

    pub async fn get_daily_focus(&self) -> AppResult<DailyFocus> {
        self.ensure_running()?;
        let db = self.db.clone();
        run_blocking(move || {
            let root = configured_root(&db)?;
            let path = confined_child(&root, "TODAY.md")?;
            read_daily_focus(&path)
        })
        .await
    }

    pub async fn save_today(&self, text: String) -> AppResult<DailyFocus> {
        self.ensure_running()?;
        if text.len() as u64 > MAX_DOCUMENT_BYTES {
            return Err(AppError::Validation(
                "TODAY.md is limited to 64 KB".to_string(),
            ));
        }
        let db = self.db.clone();
        run_blocking(move || {
            let root = configured_root(&db)?;
            let path = confined_child(&root, "TODAY.md")?;
            write_confined_text(&root, &path, &text)?;
            read_daily_focus(&path)
        })
        .await
    }

    pub async fn get_goals(&self) -> AppResult<GoalsResponse> {
        self.ensure_running()?;
        let db = self.db.clone();
        run_blocking(move || {
            let root = configured_root(&db)?;
            let path = confined_child(&root, "GOALS.md")?;
            read_goals(&path)
        })
        .await
    }

    pub async fn toggle_goal(
        &self,
        line_index: u32,
        expected_text: String,
    ) -> AppResult<GoalsResponse> {
        self.ensure_running()?;
        let line_index = usize::try_from(line_index)
            .map_err(|_| AppError::Validation("Invalid goal line".to_string()))?;
        let db = self.db.clone();
        run_blocking(move || {
            let root = configured_root(&db)?;
            let path = confined_child(&root, "GOALS.md")?;
            let content = read_full_document(&path)?
                .ok_or_else(|| AppError::Validation("GOALS.md does not exist yet".to_string()))?;
            let updated = toggle_checkbox_line(&content, line_index, &expected_text)?;
            write_confined_text(&root, &path, &updated)?;
            read_goals(&path)
        })
        .await
    }

    pub async fn list_vpn_servers(&self) -> AppResult<Vec<VpnServer>> {
        self.ensure_running()?;
        let db = self.db.clone();
        run_blocking(move || {
            Ok(db
                .list_vpn_servers()?
                .into_iter()
                .map(VpnServer::from)
                .collect())
        })
        .await
    }

    pub async fn save_vpn_server(&self, input: VpnServerInput) -> AppResult<VpnServer> {
        self.ensure_running()?;
        let row = validate_server_input(input)?;
        let db = self.db.clone();
        run_blocking(move || {
            let id = row.id.clone();
            if db.get_vpn_server(&id)?.is_none() {
                return Err(AppError::Validation(
                    "VPN server profile was not found".to_string(),
                ));
            }
            db.upsert_vpn_server(row)?;
            let saved = db
                .get_vpn_server(&id)?
                .ok_or_else(|| AppError::Internal("Saved VPN profile was not found".to_string()))?;
            Ok(VpnServer::from(saved))
        })
        .await
    }

    pub async fn probe_vpn_server(&self, server_id: String) -> AppResult<VpnServer> {
        self.ensure_running()?;
        if server_id.is_empty() || server_id.len() > 128 {
            return Err(AppError::Validation("Invalid VPN server id".to_string()));
        }
        let db = self.db.clone();
        let ssh_probe = self.ssh_probe.clone();
        run_blocking(move || {
            let row = db.get_vpn_server(&server_id)?.ok_or_else(|| {
                AppError::Validation("VPN server profile was not found".to_string())
            })?;
            let server = VpnServer::from(row);
            let checked_at_ms = safe_io::now_ms();
            match probe_server(ssh_probe.as_ref(), &server) {
                Ok(used_gb) => {
                    db.update_vpn_server_probe(&server.id, Some(used_gb), checked_at_ms, None)?;
                    let mut updated = server;
                    updated.last_used_gb = Some(used_gb);
                    updated.last_checked_ms = Some(checked_at_ms);
                    updated.last_error = None;
                    Ok(updated)
                }
                Err(error) => {
                    db.update_vpn_server_probe(
                        &server.id,
                        None,
                        checked_at_ms,
                        Some("Quota probe failed"),
                    )?;
                    Err(error)
                }
            }
        })
        .await
    }

    #[cfg(test)]
    fn probe_server(&self, server: &VpnServer) -> AppResult<f64> {
        probe_server(self.ssh_probe.as_ref(), server)
    }
}

#[async_trait::async_trait]
impl LuminexModule for DailyHubModule {
    fn id(&self) -> &'static str {
        MODULE_ID
    }

    fn setting_key(&self) -> &'static str {
        "enable_daily_hub"
    }

    async fn start(&self, ctx: ModuleContext) -> AppResult<()> {
        *self.cancel_token.write() = Some(ctx.cancel_token);
        *self.health.write() = ModuleHealth::Running;
        tracing::info!("Daily Hub module started");
        Ok(())
    }

    async fn stop(&self) -> AppResult<()> {
        if let Some(token) = self.cancel_token.write().take() {
            token.cancel();
        }
        *self.health.write() = ModuleHealth::Disabled;
        tracing::info!("Daily Hub module stopped");
        Ok(())
    }

    fn health(&self) -> ModuleHealth {
        self.health.read().clone()
    }
}

fn configured_root(db: &AppDb) -> AppResult<PathBuf> {
    let raw = db
        .get_setting(CAREER_ROOT_SETTING)?
        .unwrap_or_else(|| DEFAULT_CAREER_ROOT.to_string());
    safe_io::resolve_confined_root(&raw)
}

fn read_daily_focus(path: &Path) -> AppResult<DailyFocus> {
    let read = read_capped_text(path, MAX_DOCUMENT_BYTES, false)?;
    let (text, missing, truncated) = match read {
        Some(read) => (read.text, false, read.truncated),
        None => (String::new(), true, false),
    };
    let has_coding_focus = text.to_ascii_lowercase().contains("coding");
    let has_branding_action = {
        let lower = text.to_ascii_lowercase();
        lower.contains("freelance") || lower.contains("branding")
    };
    let rule_of_two_warning = if has_coding_focus && has_branding_action {
        None
    } else {
        Some("Add one main work task and one freelance or creative task to your plan.".to_string())
    };
    Ok(DailyFocus {
        text,
        missing,
        truncated,
        rule_of_two_warning,
    })
}

/// Parses a Markdown checkbox line into `(indent, checked, rest)`. The marker must be followed
/// by whitespace (or end of line) so malformed prefixes are not treated as goals.
fn parse_checkbox_line(line: &str) -> Option<(String, bool, &str)> {
    let indent: String = line
        .chars()
        .take_while(|character| character.is_whitespace())
        .collect();
    let trimmed = line.trim_start();
    let (checked, rest) = trimmed
        .strip_prefix("- [ ]")
        .map(|rest| (false, rest))
        .or_else(|| trimmed.strip_prefix("- [x]").map(|rest| (true, rest)))
        .or_else(|| trimmed.strip_prefix("- [X]").map(|rest| (true, rest)))?;
    if !rest.is_empty() && !rest.starts_with(' ') && !rest.starts_with('\t') {
        return None;
    }
    Some((indent, checked, rest))
}

fn read_goals(path: &Path) -> AppResult<GoalsResponse> {
    let read = read_capped_text(path, MAX_DOCUMENT_BYTES, false)?;
    let (text, missing, truncated) = match read {
        Some(read) => (read.text, false, read.truncated),
        None => (String::new(), true, false),
    };
    let mut goals = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if let Some((_, checked, rest)) = parse_checkbox_line(line) {
            if let Ok(line_index) = u32::try_from(index) {
                goals.push(GoalItem {
                    line_index,
                    text: rest.trim().to_string(),
                    checked,
                });
            }
        }
    }
    Ok(GoalsResponse {
        goals,
        missing,
        truncated,
    })
}

fn read_full_document(path: &Path) -> AppResult<Option<String>> {
    read_bounded_bytes(path)?
        .map(|bytes| {
            String::from_utf8(bytes).map_err(|_| {
                AppError::Validation("Markdown document must contain valid UTF-8".to_string())
            })
        })
        .transpose()
}

fn read_bounded_bytes(path: &Path) -> AppResult<Option<Vec<u8>>> {
    let metadata = match std::fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if safe_io::is_link_or_reparse(path)? || !metadata.is_file() {
        return Err(AppError::Validation(
            "Markdown document must be a regular file, not a link".to_string(),
        ));
    }
    let mut file = std::fs::File::open(path)?;
    let opened = file.metadata()?;
    if !opened.is_file() || opened.len() > MAX_DOCUMENT_BYTES {
        return Err(AppError::Validation(
            "The document is larger than the 64 KB editing limit".to_string(),
        ));
    }
    let capacity = usize::try_from(opened.len()).map_err(|_| {
        AppError::Validation("Document size is outside the supported range".to_string())
    })?;
    let mut bytes = Vec::with_capacity(capacity);
    file.by_ref()
        .take(MAX_DOCUMENT_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err(AppError::Validation(
            "The document is larger than the 64 KB editing limit".to_string(),
        ));
    }
    Ok(Some(bytes))
}

fn toggle_checkbox_line(
    content: &str,
    target_index: usize,
    expected_text: &str,
) -> AppResult<String> {
    let expected = expected_text.trim();
    if expected.is_empty() {
        return Err(AppError::Validation(
            "The selected goal has no text to verify against GOALS.md".to_string(),
        ));
    }
    let mut found = false;
    let mut output = String::with_capacity(content.len());
    for (index, line) in content.split_inclusive('\n').enumerate() {
        if index != target_index {
            output.push_str(line);
            continue;
        }
        let line_body = line
            .strip_suffix("\r\n")
            .or_else(|| line.strip_suffix('\n'))
            .unwrap_or(line);
        let ending = if line.ends_with("\r\n") {
            "\r\n"
        } else if line.ends_with('\n') {
            "\n"
        } else {
            ""
        };
        let (indent, checked, rest) = parse_checkbox_line(line_body).ok_or_else(|| {
            AppError::Validation("The selected line is not a checkbox goal".to_string())
        })?;
        if rest.trim() != expected {
            return Err(AppError::Validation(
                "The selected goal changed in GOALS.md; refresh and try again".to_string(),
            ));
        }
        let marker = if checked { "- [ ]" } else { "- [x]" };
        output.push_str(&format!("{indent}{marker}{rest}"));
        output.push_str(ending);
        found = true;
    }
    if !found {
        return Err(AppError::Validation(
            "The selected goal line does not exist".to_string(),
        ));
    }
    Ok(output)
}

fn write_confined_text(root: &Path, target: &Path, content: &str) -> AppResult<()> {
    if content.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err(AppError::Validation(
            "Markdown files are limited to 64 KB".to_string(),
        ));
    }
    if target.parent() != Some(root) {
        return Err(AppError::Validation(
            "Document path is outside the configured root".to_string(),
        ));
    }
    let existing = read_bounded_bytes(target)?;

    if let Some(existing) = existing {
        create_unique_backup(root, target, &existing)?;
    }
    atomic_replace(root, target, content.as_bytes())
}

fn create_unique_backup(root: &Path, target: &Path, content: &[u8]) -> AppResult<()> {
    let name = target
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| AppError::Validation("Invalid document file name".to_string()))?;
    for suffix in 0u32..100 {
        let backup_name = format!("{name}.{}.{}.bak", safe_io::now_ms(), suffix);
        let backup = confined_child(root, &backup_name)?;
        match safe_io::create_new_atomic(&backup, content) {
            Ok(()) => return Ok(()),
            Err(AppError::Io(error)) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                continue;
            }
            Err(error) => return Err(error),
        }
    }
    Err(AppError::Internal(
        "Could not allocate a unique document backup".to_string(),
    ))
}

fn atomic_replace(root: &Path, target: &Path, content: &[u8]) -> AppResult<()> {
    let target_name = target
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| AppError::Validation("Invalid document file name".to_string()))?;
    for attempt in 0u32..100 {
        let temporary_name = format!(
            ".{target_name}.save-{}-{}-{attempt}.tmp",
            std::process::id(),
            safe_io::now_ms()
        );
        let temporary = confined_child(root, &temporary_name)?;
        let mut file = match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        };
        let write_result = (|| -> AppResult<()> {
            use std::io::Write;
            file.write_all(content)?;
            file.sync_all()?;
            drop(file);
            if std::fs::symlink_metadata(target).is_ok() && safe_io::is_link_or_reparse(target)? {
                return Err(AppError::Validation(
                    "Refusing to replace a link or reparse point".to_string(),
                ));
            }
            std::fs::rename(&temporary, target)?;
            Ok(())
        })();
        if write_result.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        return write_result;
    }
    Err(AppError::Internal(
        "Could not allocate a temporary document file".to_string(),
    ))
}

fn validate_server_input(input: VpnServerInput) -> AppResult<VpnServerRow> {
    validate_server_id(&input.id)?;
    validate_label(&input.label)?;
    validate_host(&input.host)?;
    validate_port(input.port)?;
    if !input.ssh_user.is_empty() && !valid_ssh_user(&input.ssh_user) {
        return Err(AppError::Validation("Invalid SSH user".to_string()));
    }
    if !input.monthly_cap_gb.is_finite()
        || input.monthly_cap_gb <= 0.0
        || input.monthly_cap_gb > 100_000.0
    {
        return Err(AppError::Validation("Invalid monthly quota".to_string()));
    }
    Ok(VpnServerRow {
        id: input.id,
        label: input.label.trim().to_string(),
        host: input.host.trim().to_string(),
        port: u16::try_from(input.port)
            .map_err(|_| AppError::Validation("Port must be between 1 and 65535".to_string()))?,
        ssh_user: input.ssh_user.trim().to_string(),
        monthly_cap_gb: input.monthly_cap_gb,
        last_used_gb: None,
        last_checked_ms: None,
        last_error: None,
    })
}

fn validate_server_id(id: &str) -> AppResult<()> {
    if !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
    {
        Ok(())
    } else {
        Err(AppError::Validation("Invalid VPN server id".to_string()))
    }
}

fn validate_label(label: &str) -> AppResult<()> {
    let trimmed = label.trim();
    if !trimmed.is_empty()
        && trimmed.len() <= 64
        && !trimmed.chars().any(|character| character.is_control())
    {
        Ok(())
    } else {
        Err(AppError::Validation("Invalid VPN server label".to_string()))
    }
}

fn validate_host(host: &str) -> AppResult<()> {
    let host = host.trim();
    if host.is_empty() || host.len() > 253 || host.contains('@') {
        return Err(AppError::Validation("Invalid VPN server host".to_string()));
    }
    if host.parse::<Ipv4Addr>().is_ok() {
        return Ok(());
    }
    let valid_dns = host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && label
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphanumeric)
            && label
                .as_bytes()
                .last()
                .is_some_and(u8::is_ascii_alphanumeric)
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    });
    if valid_dns {
        Ok(())
    } else {
        Err(AppError::Validation("Invalid VPN server host".to_string()))
    }
}

fn validate_port(port: u32) -> AppResult<()> {
    if (1..=65_535).contains(&port) {
        Ok(())
    } else {
        Err(AppError::Validation(
            "Port must be between 1 and 65535".to_string(),
        ))
    }
}

fn valid_ssh_user(user: &str) -> bool {
    let mut bytes = user.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    (first.is_ascii_lowercase() || first == b'_')
        && user.len() <= 32
        && bytes.all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-')
        })
}

fn probe_server(probe: &dyn VpnSshProbe, server: &VpnServer) -> AppResult<f64> {
    validate_host(&server.host)?;
    validate_port(u32::from(server.port))?;
    if !valid_ssh_user(&server.ssh_user) {
        return Err(AppError::Validation(
            "Set a valid SSH user before probing this server".to_string(),
        ));
    }
    let args = ssh_arguments(server);
    let output = probe.run(&args)?;
    if output.timed_out {
        return Err(AppError::Module {
            id: MODULE_ID.to_string(),
            reason: "SSH quota probe timed out".to_string(),
        });
    }
    if !output.success {
        return Err(AppError::Module {
            id: MODULE_ID.to_string(),
            reason: "SSH quota probe failed; verify authentication and host-key trust".to_string(),
        });
    }
    let bytes = parse_quota_bytes(&output.stdout)?;
    let used_gb = bytes as f64 / 1_000_000_000.0;
    if !used_gb.is_finite() {
        return Err(AppError::Validation(
            "Quota response is outside the supported range".to_string(),
        ));
    }
    Ok(used_gb)
}

fn ssh_arguments(server: &VpnServer) -> Vec<String> {
    vec![
        "-o".to_string(),
        "BatchMode=yes".to_string(),
        "-o".to_string(),
        "ConnectTimeout=8".to_string(),
        "-o".to_string(),
        "StrictHostKeyChecking=yes".to_string(),
        "-p".to_string(),
        server.port.to_string(),
        format!("{}@{}", server.ssh_user, server.host),
        SSH_REMOTE_COMMAND.to_string(),
    ]
}

fn parse_quota_bytes(stdout: &str) -> AppResult<u64> {
    let integer = stdout
        .strip_suffix("\r\n")
        .or_else(|| stdout.strip_suffix('\n'))
        .unwrap_or(stdout);
    if integer.is_empty() || !integer.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(AppError::Validation(
            "SSH quota response must be a single non-negative integer".to_string(),
        ));
    }
    integer.parse::<u64>().map_err(|_| {
        AppError::Validation("SSH quota response is outside the supported range".to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    struct FakeSshProbe {
        output: Mutex<Option<BoundedOutput>>,
        calls: AtomicUsize,
        args: Mutex<Vec<String>>,
    }

    impl FakeSshProbe {
        fn new(output: BoundedOutput) -> Arc<Self> {
            Arc::new(Self {
                output: Mutex::new(Some(output)),
                calls: AtomicUsize::new(0),
                args: Mutex::new(Vec::new()),
            })
        }
    }

    impl VpnSshProbe for FakeSshProbe {
        fn run(&self, args: &[String]) -> AppResult<BoundedOutput> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.args
                .lock()
                .map_err(|_| AppError::Internal("fake probe lock poisoned".to_string()))?
                .extend_from_slice(args);
            self.output
                .lock()
                .map_err(|_| AppError::Internal("fake probe lock poisoned".to_string()))?
                .take()
                .ok_or_else(|| AppError::Internal("fake probe output missing".to_string()))
        }
    }

    fn output(stdout: &str, success: bool, timed_out: bool) -> BoundedOutput {
        BoundedOutput {
            exit_code: if success { Some(0) } else { Some(255) },
            success,
            timed_out,
            stdout: stdout.to_string(),
            stderr: String::new(),
        }
    }

    fn server() -> VpnServer {
        VpnServer {
            id: "test-vpn-1".to_string(),
            label: "Test VPN 1".to_string(),
            host: "203.0.113.10".to_string(),
            port: 22,
            ssh_user: "vpnuser".to_string(),
            monthly_cap_gb: 95.0,
            last_used_gb: None,
            last_checked_ms: None,
            last_error: None,
        }
    }

    fn test_module(probe: Arc<FakeSshProbe>) -> AppResult<DailyHubModule> {
        Ok(DailyHubModule::with_ssh_probe(
            Arc::new(AppDb::new_in_memory()?),
            probe,
        ))
    }

    #[test]
    fn ssh_quota_probe_succeeds_and_uses_fixed_argument_vector() -> AppResult<()> {
        let probe = FakeSshProbe::new(output("1500000000\n", true, false));
        let module = test_module(probe.clone())?;
        let used = module.probe_server(&server())?;
        assert_eq!(used, 1.5);
        assert_eq!(probe.calls.load(Ordering::SeqCst), 1);
        let args = probe
            .args
            .lock()
            .map_err(|_| AppError::Internal("fake probe lock poisoned".to_string()))?;
        assert!(args.iter().any(|arg| arg == "BatchMode=yes"));
        assert!(args.iter().any(|arg| arg == "ConnectTimeout=8"));
        assert!(args.iter().any(|arg| arg == "StrictHostKeyChecking=yes"));
        assert!(args.iter().any(|arg| arg == SSH_REMOTE_COMMAND));
        Ok(())
    }

    #[tokio::test]
    async fn module_lifecycle_and_quota_cache_use_the_memory_database() -> AppResult<()> {
        let db = Arc::new(AppDb::new_in_memory()?);
        db.upsert_vpn_server(VpnServerRow {
            id: "test-vpn-1".to_string(),
            label: "Test VPN 1".to_string(),
            host: "203.0.113.10".to_string(),
            port: 22,
            ssh_user: "vpnuser".to_string(),
            monthly_cap_gb: 95.0,
            last_used_gb: None,
            last_checked_ms: None,
            last_error: None,
        })?;

        let probe = FakeSshProbe::new(output("2500000000\n", true, false));
        let module = DailyHubModule::with_ssh_probe(db.clone(), probe);
        assert_eq!(module.id(), MODULE_ID);
        assert_eq!(module.setting_key(), "enable_daily_hub");
        assert!(module.get_daily_focus().await.is_err());

        let token = CancellationToken::new();
        module
            .start(ModuleContext {
                cancel_token: token.clone(),
                db: (*db).clone(),
            })
            .await?;
        let probed = module.probe_vpn_server("test-vpn-1".to_string()).await?;
        assert_eq!(probed.last_used_gb, Some(2.5));
        assert!(probed.last_checked_ms.is_some());
        assert_eq!(
            db.get_vpn_server("test-vpn-1")?
                .and_then(|item| item.last_used_gb),
            Some(2.5)
        );
        module.stop().await?;
        assert!(token.is_cancelled());
        assert_eq!(module.health(), ModuleHealth::Disabled);
        Ok(())
    }

    #[test]
    fn ssh_authentication_failure_is_an_error() -> AppResult<()> {
        let probe = FakeSshProbe::new(output("", false, false));
        let module = test_module(probe)?;
        assert!(module.probe_server(&server()).is_err());
        Ok(())
    }

    #[test]
    fn ssh_timeout_is_an_error() -> AppResult<()> {
        let probe = FakeSshProbe::new(output("", false, true));
        let module = test_module(probe)?;
        assert!(module.probe_server(&server()).is_err());
        Ok(())
    }

    #[test]
    fn malformed_quota_output_is_an_error() -> AppResult<()> {
        let probe = FakeSshProbe::new(output("123 bytes\n", true, false));
        let module = test_module(probe)?;
        assert!(module.probe_server(&server()).is_err());
        Ok(())
    }

    #[test]
    fn invalid_user_host_and_port_do_not_run_the_probe() -> AppResult<()> {
        let probe = FakeSshProbe::new(output("1\n", true, false));
        let module = test_module(probe.clone())?;
        let mut invalid_user = server();
        invalid_user.ssh_user = "user; rm -rf /".to_string();
        assert!(module.probe_server(&invalid_user).is_err());

        let mut invalid_host = server();
        invalid_host.host = "203.0.113.10;rm".to_string();
        assert!(module.probe_server(&invalid_host).is_err());

        let mut invalid_port = server();
        invalid_port.port = 0;
        assert!(module.probe_server(&invalid_port).is_err());
        assert!(validate_port(65_536).is_err());
        assert_eq!(probe.calls.load(Ordering::SeqCst), 0);
        Ok(())
    }

    #[test]
    fn strict_output_parser_accepts_only_one_integer() {
        assert!(matches!(parse_quota_bytes("42\n"), Ok(42)));
        for invalid in ["", " 42", "42 ", "42\n43\n", "-1", "4.2"] {
            assert!(parse_quota_bytes(invalid).is_err());
        }
    }

    #[test]
    fn goal_toggling_preserves_other_lines_and_newlines() -> AppResult<()> {
        let original = "# Goals\r\n- [ ] First\r\n- [x] Second\r\n";
        let toggled = toggle_checkbox_line(original, 1, "First")?;
        assert_eq!(toggled, "# Goals\r\n- [x] First\r\n- [x] Second\r\n");
        assert!(toggle_checkbox_line(original, 0, "Goals").is_err());
        assert!(toggle_checkbox_line(original, 99, "Missing").is_err());
        Ok(())
    }

    #[test]
    fn goal_toggling_verifies_checkbox_prefix_and_content() {
        let original = "# Goals\n- [ ] First\n- [ ] Second\n- [ ]NoSpace\n";
        assert!(toggle_checkbox_line(original, 1, "First").is_ok());
        assert!(matches!(
            toggle_checkbox_line(original, 1, "Second"),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            toggle_checkbox_line(original, 3, "NoSpace"),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            toggle_checkbox_line(original, 2, "   "),
            Err(AppError::Validation(_))
        ));
    }

    #[tokio::test]
    async fn toggle_goal_module_command_checks_expected_text_and_writes() -> AppResult<()> {
        let root = std::env::temp_dir().join(format!("daily_hub_goals_{}", safe_io::now_ms()));
        std::fs::create_dir_all(&root)?;
        let db = Arc::new(AppDb::new(root.join("test.db"))?);
        db.set_setting(CAREER_ROOT_SETTING, &root.to_string_lossy())?;
        std::fs::write(
            root.join("GOALS.md"),
            "# Goals\n- [ ] First\n- [ ] Second\n",
        )?;
        let probe = FakeSshProbe::new(output("1\n", true, false));
        let module = DailyHubModule::with_ssh_probe(db.clone(), probe);
        module
            .start(ModuleContext {
                cancel_token: CancellationToken::new(),
                db: (*db).clone(),
            })
            .await?;

        let mismatch = module.toggle_goal(1, "Second".to_string()).await;
        assert!(matches!(mismatch, Err(AppError::Validation(_))));
        assert!(std::fs::read_to_string(root.join("GOALS.md"))?.contains("- [ ] First"));

        let updated = module.toggle_goal(1, "First".to_string()).await?;
        assert!(updated.goals.first().is_some_and(|goal| goal.checked));
        assert!(std::fs::read_to_string(root.join("GOALS.md"))?.contains("- [x] First"));

        let non_checkbox = module.toggle_goal(0, "Goals".to_string()).await;
        assert!(matches!(non_checkbox, Err(AppError::Validation(_))));
        let _ = std::fs::remove_dir_all(&root);
        Ok(())
    }

    #[test]
    fn document_overwrite_keeps_a_non_clobbering_backup() -> AppResult<()> {
        let root = std::env::temp_dir().join(format!("daily_hub_{}", safe_io::now_ms()));
        std::fs::create_dir_all(&root)?;
        let canonical = std::fs::canonicalize(&root)?;
        let today = confined_child(&canonical, "TODAY.md")?;
        write_confined_text(&canonical, &today, "first")?;
        write_confined_text(&canonical, &today, "second")?;
        assert_eq!(std::fs::read_to_string(today)?, "second");
        let backups = std::fs::read_dir(&canonical)?
            .filter_map(Result::ok)
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "bak"))
            .count();
        assert_eq!(backups, 1);
        let _ = std::fs::remove_dir_all(root);
        Ok(())
    }

    #[test]
    fn daily_focus_warns_without_both_rule_of_two_items() -> AppResult<()> {
        let root = std::env::temp_dir().join(format!("daily_focus_{}", safe_io::now_ms()));
        std::fs::create_dir_all(&root)?;
        let path = root.join("TODAY.md");
        std::fs::write(&path, "Coding focus\n")?;
        let focus = read_daily_focus(&path)?;
        assert!(focus.rule_of_two_warning.is_some());
        std::fs::write(&path, "Coding focus\nBranding action\n")?;
        let focus = read_daily_focus(&path)?;
        assert!(focus.rule_of_two_warning.is_none());
        let _ = std::fs::remove_dir_all(root);
        Ok(())
    }
}
