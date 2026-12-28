use crate::core::error::{AppError, AppResult};
use crate::core::module::{LuminexModule, ModuleContext, ModuleHealth};
use crate::storage::db::{AppDb, ClaudeKeyRow, ClaudeKeyUpsert};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio_util::sync::CancellationToken;
use ts_rs::TS;
use url::Url;

pub const DEFAULT_BUDGET_USD: f64 = 0.50;
pub const DEFAULT_CLAUDE_BASE_URL: &str = "https://api.ai.kodekloud.com";
pub const DEFAULT_CLAUDE_MODEL: &str = "claude-haiku-5-5";
const EST_TOKENS_PER_USD: f64 = 2_600_000.0; // ~$0.50 cap ≈ 1.3M Haiku tokens
const HTTP_TIMEOUT_SECS: u64 = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/bindings/ClaudeKeyStatus.ts")]
pub enum ClaudeKeyStatus {
    Unknown,
    Healthy,
    Warning,
    Exhausted,
    Invalid,
    Error,
}

impl ClaudeKeyStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Healthy => "Healthy",
            Self::Warning => "Warning",
            Self::Exhausted => "Exhausted",
            Self::Invalid => "Invalid",
            Self::Error => "Error",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "Healthy" => Self::Healthy,
            "Warning" => Self::Warning,
            "Exhausted" => Self::Exhausted,
            "Invalid" => Self::Invalid,
            "Error" => Self::Error,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/bindings/ClaudeKeyProfile.ts")]
pub struct ClaudeKeyProfile {
    pub id: String,
    pub label: String,
    pub account_email: String,
    pub base_url: String,
    pub api_key_masked: String,
    pub default_model: String,
    pub budget_usd: f64,
    pub last_spend_usd: Option<f64>,
    pub last_remaining_pct: Option<f64>,
    #[ts(type = "number | null")]
    pub est_tokens_left: Option<u64>,
    pub last_status: ClaudeKeyStatus,
    #[ts(type = "number | null")]
    pub last_checked_ms: Option<u64>,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/bindings/ClaudeKeyInput.ts")]
pub struct ClaudeKeyInput {
    pub id: Option<String>,
    pub label: String,
    pub account_email: String,
    pub base_url: String,
    pub api_key: String,
    pub default_model: String,
    pub budget_usd: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/bindings/ClaudeQuotaProbeResult.ts")]
pub struct ClaudeQuotaProbeResult {
    pub key_id: String,
    pub spend_usd: Option<f64>,
    pub budget_usd: f64,
    pub remaining_pct: Option<f64>,
    #[ts(type = "number | null")]
    pub est_tokens_left: Option<u64>,
    pub status: ClaudeKeyStatus,
    pub http_status: Option<u16>,
    #[ts(type = "number")]
    pub checked_at_ms: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/bindings/ClaudeSwitchResult.ts")]
pub struct ClaudeSwitchResult {
    pub key_id: String,
    pub label: String,
    pub settings_path: String,
    pub backup_path: Option<String>,
    #[ts(type = "number")]
    pub switched_at_ms: u64,
}

#[derive(Debug, Clone)]
pub struct RawQuotaResponse {
    pub status_code: u16,
    pub spend_header: Option<String>,
    pub body_snippet: String,
}

#[async_trait::async_trait]
pub trait QuotaHttpClient: Send + Sync {
    async fn probe_quota(
        &self,
        base_url: &str,
        api_key: &str,
        model: &str,
    ) -> AppResult<RawQuotaResponse>;
}

pub struct ReqwestQuotaClient {
    client: reqwest::Client,
}

impl ReqwestQuotaClient {
    pub fn new() -> AppResult<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(HTTP_TIMEOUT_SECS))
            // Never follow redirects: x-api-key must not be re-sent to any other origin (F-02).
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("LuminexOptimizer/3.0")
            .build()
            .map_err(|e| AppError::Internal(format!("Failed to initialize HTTP client: {}", e)))?;
        Ok(Self { client })
    }
}

#[async_trait::async_trait]
impl QuotaHttpClient for ReqwestQuotaClient {
    async fn probe_quota(
        &self,
        base_url: &str,
        api_key: &str,
        model: &str,
    ) -> AppResult<RawQuotaResponse> {
        let endpoint = format!("{}/v1/messages", base_url.trim_end_matches('/'));
        let payload = serde_json::json!({
            "model": model,
            "max_tokens": 1,
            "messages": [
                { "role": "user", "content": "ping" }
            ]
        });

        let response = self
            .client
            .post(&endpoint)
            .header("x-api-key", api_key)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
            .json(&payload)
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    AppError::Module {
                        id: "ai_hub".to_string(),
                        reason: format!("Quota probe timed out after {}s", HTTP_TIMEOUT_SECS),
                    }
                } else {
                    AppError::Module {
                        id: "ai_hub".to_string(),
                        reason: format!("Quota probe network failure: {}", e),
                    }
                }
            })?;

        let status_code = response.status().as_u16();
        let spend_header = response
            .headers()
            .get("x-litellm-key-spend")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        let body_snippet = read_capped_snippet(response).await;

        Ok(RawQuotaResponse {
            status_code,
            spend_header,
            body_snippet,
        })
    }
}

/// Upper bound on bytes read from any remote response body (F-11).
const MAX_RESPONSE_BYTES: usize = 4096;
const MAX_SNIPPET_CHARS: usize = 200;

/// Appends `chunk` to `buf` without letting `buf` grow past `cap` bytes.
fn append_capped(buf: &mut Vec<u8>, chunk: &[u8], cap: usize) {
    let take = cap.saturating_sub(buf.len()).min(chunk.len());
    if let Some(slice) = chunk.get(..take) {
        buf.extend_from_slice(slice);
    }
}

/// Reads at most `MAX_RESPONSE_BYTES` of a response body and returns a short text snippet.
async fn read_capped_snippet(mut response: reqwest::Response) -> String {
    let mut buf: Vec<u8> = Vec::with_capacity(MAX_RESPONSE_BYTES);
    while buf.len() < MAX_RESPONSE_BYTES {
        match response.chunk().await {
            Ok(Some(chunk)) => append_capped(&mut buf, &chunk, MAX_RESPONSE_BYTES),
            _ => break,
        }
    }
    String::from_utf8_lossy(&buf)
        .chars()
        .take(MAX_SNIPPET_CHARS)
        .collect()
}

pub fn mask_api_key(key: &str) -> String {
    let trimmed = key.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        return "****".to_string();
    }
    let prefix: String = chars.iter().take(5).collect();
    let suffix: String = chars.iter().skip(chars.len().saturating_sub(4)).collect();
    format!("{}...{}", prefix, suffix)
}

pub fn validate_base_url(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Base URL cannot be empty".to_string()));
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::Validation(
            "Base URL contains invalid whitespace or control characters".to_string(),
        ));
    }
    // Parse as a real URL: prefix checks like starts_with("http://localhost") accepted
    // "http://localhost.attacker.tld" and "http://localhost:8080@attacker.tld" (F-01).
    let url = Url::parse(trimmed)
        .map_err(|_| AppError::Validation("Base URL is not a valid absolute URL".to_string()))?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(AppError::Validation(
            "Base URL must not embed credentials (user:pass@)".to_string(),
        ));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(AppError::Validation(
            "Base URL must not contain a query string or fragment".to_string(),
        ));
    }
    let host = url.host_str().unwrap_or_default();
    let allowed = match url.scheme() {
        "https" => !host.is_empty(),
        "http" => host == "localhost" || host == "127.0.0.1",
        _ => false,
    };
    if !allowed {
        return Err(AppError::Validation(
            "Base URL must use https://, or http:// only for localhost or 127.0.0.1".to_string(),
        ));
    }
    Ok(url.as_str().trim_end_matches('/').to_string())
}

/// Returns the healthiest key using only verified probe results (F-08).
///
/// Keys that were never probed, or that have no finite remaining percentage, are ignored, so a
/// default value can never outrank a measured one. Exhausted and invalid keys are excluded.
pub fn pick_healthiest_profile(profiles: &[ClaudeKeyProfile]) -> Option<&ClaudeKeyProfile> {
    profiles
        .iter()
        .filter_map(
            |p| match (p.last_checked_ms, p.last_remaining_pct, &p.last_status) {
                (Some(_), Some(pct), ClaudeKeyStatus::Healthy | ClaudeKeyStatus::Warning)
                    if pct.is_finite() =>
                {
                    Some((pct, p))
                }
                _ => None,
            },
        )
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p)| p)
}

const MAX_ROTATED_SETTINGS_BACKUPS: usize = 5;

/// Deletes older rotated `settings.json.*.bak` backups, keeping the original
/// `settings.json.bak` plus at most `keep_rotated` newest rotated backups.
fn prune_rotated_backups(settings_path: &Path, keep_rotated: usize) -> AppResult<()> {
    let parent = match settings_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let file_name = match settings_path.file_name().and_then(|name| name.to_str()) {
        Some(name) => name,
        None => return Ok(()),
    };
    let prefix = format!("{}.", file_name);
    let primary_name = format!("{}.bak", file_name);
    let entries = match std::fs::read_dir(parent) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };

    let mut rotated: Vec<(std::time::SystemTime, String, PathBuf)> = Vec::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if name_str == primary_name || !name_str.starts_with(&prefix) || !name_str.ends_with(".bak")
        {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .unwrap_or(std::time::UNIX_EPOCH);
        rotated.push((modified, name_str.to_string(), entry.path()));
    }
    rotated.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    for (_, name, path) in rotated.into_iter().skip(keep_rotated) {
        if let Err(e) = std::fs::remove_file(&path) {
            if e.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!("Failed to prune settings backup {}: {}", name, e);
            }
        }
    }
    Ok(())
}

/// Writes `original` to a backup that never overwrites an existing file (F-09).
/// The first backup is `settings.json.bak`; later ones get a unique suffix.
fn create_unique_backup(settings_path: &Path, original: &[u8]) -> AppResult<PathBuf> {
    let primary = settings_path.with_extension("json.bak");
    for attempt in 0u32..100 {
        let candidate = if attempt == 0 {
            primary.clone()
        } else {
            settings_path.with_extension(format!("json.{}-{}.bak", now_ms(), attempt))
        };
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                file.write_all(original)?;
                file.sync_all()?;
                if let Err(e) = prune_rotated_backups(settings_path, MAX_ROTATED_SETTINGS_BACKUPS) {
                    tracing::warn!("Failed to prune old Claude settings backups: {}", e);
                }
                return Ok(candidate);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(AppError::Internal(
        "Could not allocate a unique settings backup name".to_string(),
    ))
}

pub fn compute_quota_metrics(spend_usd: f64, budget_usd: f64) -> (f64, u64) {
    let safe_budget = if budget_usd > 0.0 && budget_usd.is_finite() {
        budget_usd
    } else {
        DEFAULT_BUDGET_USD
    };
    let safe_spend = if spend_usd.is_finite() && spend_usd >= 0.0 {
        spend_usd
    } else {
        0.0
    };
    let remaining_usd = (safe_budget - safe_spend).max(0.0);
    let remaining_pct = ((remaining_usd / safe_budget) * 100.0).clamp(0.0, 100.0);
    let est_tokens_left = (remaining_usd * EST_TOKENS_PER_USD).round().max(0.0) as u64;
    (remaining_pct, est_tokens_left)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn default_claude_settings_path() -> AppResult<PathBuf> {
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        return Ok(PathBuf::from(profile).join(".claude").join("settings.json"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        return Ok(PathBuf::from(home).join(".claude").join("settings.json"));
    }
    Err(AppError::Validation(
        "Unable to resolve user home directory for .claude/settings.json".to_string(),
    ))
}

fn row_to_profile(row: ClaudeKeyRow) -> ClaudeKeyProfile {
    let est_tokens_left = row.last_spend_usd.map(|spend| {
        let (_, tokens) = compute_quota_metrics(spend, row.budget_usd);
        tokens
    });
    ClaudeKeyProfile {
        id: row.id,
        label: row.label,
        account_email: row.account_email,
        base_url: row.base_url,
        api_key_masked: mask_api_key(&row.api_key),
        default_model: row.default_model,
        budget_usd: row.budget_usd,
        last_spend_usd: row.last_spend_usd,
        last_remaining_pct: row.last_remaining_pct,
        est_tokens_left,
        last_status: ClaudeKeyStatus::from_db_str(&row.last_status),
        last_checked_ms: row.last_checked_ms,
        is_active: row.is_active,
    }
}

pub fn write_claude_settings_atomic(
    settings_path: &Path,
    api_key: &str,
    base_url: &str,
    model: &str,
) -> AppResult<Option<PathBuf>> {
    if let Some(parent) = settings_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mut backup_path: Option<PathBuf> = None;
    let mut root_value = if settings_path.exists() {
        let raw_content = std::fs::read_to_string(settings_path)?;
        let parsed: serde_json::Value = if raw_content.trim().is_empty() {
            serde_json::json!({})
        } else {
            serde_json::from_str(&raw_content).map_err(|e| {
                AppError::Validation(format!(
                    "Existing Claude settings.json is malformed JSON; refusing to overwrite: {}",
                    e
                ))
            })?
        };
        if !parsed.is_object() {
            return Err(AppError::Validation(
                "Existing Claude settings.json root must be a JSON object".to_string(),
            ));
        }

        let bak = create_unique_backup(settings_path, raw_content.as_bytes())?;
        backup_path = Some(bak);
        parsed
    } else {
        serde_json::json!({})
    };

    let root_obj = root_value.as_object_mut().ok_or_else(|| {
        AppError::Internal("Expected JSON object for Claude settings".to_string())
    })?;

    let env_entry = root_obj
        .entry("env".to_string())
        .or_insert_with(|| serde_json::json!({}));
    if !env_entry.is_object() {
        *env_entry = serde_json::json!({});
    }

    if let Some(env_obj) = env_entry.as_object_mut() {
        env_obj.insert(
            "ANTHROPIC_AUTH_TOKEN".to_string(),
            serde_json::Value::String(api_key.to_string()),
        );
        env_obj.insert(
            "ANTHROPIC_BASE_URL".to_string(),
            serde_json::Value::String(base_url.to_string()),
        );
        env_obj.insert(
            "ANTHROPIC_MODEL".to_string(),
            serde_json::Value::String(model.to_string()),
        );
    }

    root_obj.insert(
        "model".to_string(),
        serde_json::Value::String(model.to_string()),
    );

    let serialized = serde_json::to_string_pretty(&root_value)?;
    // Unique temp name per writer, fsynced before the atomic rename (F-10).
    let tmp_path =
        settings_path.with_extension(format!("json.{}.{}.tmp", std::process::id(), now_ms()));
    {
        let mut tmp = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        tmp.write_all(serialized.as_bytes())?;
        tmp.sync_all()?;
    }
    if let Err(e) = std::fs::rename(&tmp_path, settings_path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(e.into());
    }

    Ok(backup_path)
}

pub struct AiHubModule {
    db: Arc<AppDb>,
    http_client: Arc<dyn QuotaHttpClient>,
    settings_path_override: Option<PathBuf>,
    health: Arc<RwLock<ModuleHealth>>,
    cancel_token: Arc<RwLock<Option<CancellationToken>>>,
}

impl AiHubModule {
    pub fn new(db: Arc<AppDb>) -> Self {
        let client: Arc<dyn QuotaHttpClient> = match ReqwestQuotaClient::new() {
            Ok(c) => Arc::new(c),
            Err(e) => {
                tracing::error!("Failed to build ReqwestQuotaClient: {}", e);
                Arc::new(FallbackErrorQuotaClient(e.to_string()))
            }
        };
        Self {
            db,
            http_client: client,
            settings_path_override: None,
            health: Arc::new(RwLock::new(ModuleHealth::Disabled)),
            cancel_token: Arc::new(RwLock::new(None)),
        }
    }

    #[cfg(test)]
    pub fn with_dependencies(
        db: Arc<AppDb>,
        http_client: Arc<dyn QuotaHttpClient>,
        settings_path: PathBuf,
    ) -> Self {
        Self {
            db,
            http_client,
            settings_path_override: Some(settings_path),
            health: Arc::new(RwLock::new(ModuleHealth::Running)),
            cancel_token: Arc::new(RwLock::new(Some(CancellationToken::new()))),
        }
    }

    fn ensure_running(&self) -> AppResult<()> {
        let state = self.health.read().clone();
        if state == ModuleHealth::Disabled {
            return Err(AppError::Module {
                id: "ai_hub".to_string(),
                reason: "AI Hub module is disabled in Settings".to_string(),
            });
        }
        Ok(())
    }

    fn resolve_settings_path(&self) -> AppResult<PathBuf> {
        if let Some(ref p) = self.settings_path_override {
            return Ok(p.clone());
        }
        default_claude_settings_path()
    }

    pub async fn list_keys(&self) -> AppResult<Vec<ClaudeKeyProfile>> {
        self.ensure_running()?;
        let db = self.db.clone();
        let rows = tokio::task::spawn_blocking(move || db.list_claude_keys())
            .await
            .map_err(|e| AppError::Internal(format!("Join error: {}", e)))??;
        Ok(rows.into_iter().map(row_to_profile).collect())
    }

    pub async fn upsert_key(&self, input: ClaudeKeyInput) -> AppResult<ClaudeKeyProfile> {
        self.ensure_running()?;

        let label = input.label.trim().to_string();
        if label.is_empty() || label.len() > 80 {
            return Err(AppError::Validation(
                "Profile label must be between 1 and 80 characters".to_string(),
            ));
        }

        let account_email = input.account_email.trim().to_string();
        if account_email.len() > 160 {
            return Err(AppError::Validation(
                "Account email is too long".to_string(),
            ));
        }

        let base_url = if input.base_url.trim().is_empty() {
            DEFAULT_CLAUDE_BASE_URL.to_string()
        } else {
            validate_base_url(&input.base_url)?
        };

        let default_model = if input.default_model.trim().is_empty() {
            DEFAULT_CLAUDE_MODEL.to_string()
        } else {
            input.default_model.trim().to_string()
        };

        let budget_usd = input.budget_usd.unwrap_or(DEFAULT_BUDGET_USD);
        if !budget_usd.is_finite() || budget_usd <= 0.0 || budget_usd > 10_000.0 {
            return Err(AppError::Validation(
                "Budget USD must be greater than 0 and at most 10000".to_string(),
            ));
        }

        let is_new = input
            .id
            .as_ref()
            .map(|s| s.trim().is_empty())
            .unwrap_or(true);
        let api_key = input.api_key.trim().to_string();
        if is_new && api_key.is_empty() {
            return Err(AppError::Validation(
                "API key is required when creating a new profile".to_string(),
            ));
        }

        let id = match input.id {
            Some(existing) if !existing.trim().is_empty() => existing.trim().to_string(),
            _ => format!("claude-key-{}", now_ms()),
        };

        let db = self.db.clone();
        let id_clone = id.clone();
        tokio::task::spawn_blocking(move || {
            db.upsert_claude_key(ClaudeKeyUpsert {
                id: id_clone,
                label,
                account_email,
                base_url,
                api_key,
                default_model,
                budget_usd,
            })
        })
        .await
        .map_err(|e| AppError::Internal(format!("Join error: {}", e)))??;

        let db_read = self.db.clone();
        let id_fetch = id.clone();
        let row = tokio::task::spawn_blocking(move || db_read.get_claude_key(&id_fetch))
            .await
            .map_err(|e| AppError::Internal(format!("Join error: {}", e)))??
            .ok_or_else(|| AppError::Internal("Saved Claude API key not found".to_string()))?;

        Ok(row_to_profile(row))
    }

    pub async fn delete_key(&self, key_id: &str) -> AppResult<bool> {
        self.ensure_running()?;
        let trimmed = key_id.trim().to_string();
        if trimmed.is_empty() {
            return Err(AppError::Validation("Key ID cannot be empty".to_string()));
        }
        let db = self.db.clone();
        tokio::task::spawn_blocking(move || db.delete_claude_key(&trimmed))
            .await
            .map_err(|e| AppError::Internal(format!("Join error: {}", e)))?
    }

    pub async fn check_quota(&self, key_id: &str) -> AppResult<ClaudeQuotaProbeResult> {
        self.ensure_running()?;
        let id_str = key_id.trim().to_string();
        if id_str.is_empty() {
            return Err(AppError::Validation("Key ID cannot be empty".to_string()));
        }

        let db_read = self.db.clone();
        let id_lookup = id_str.clone();
        let row = tokio::task::spawn_blocking(move || db_read.get_claude_key(&id_lookup))
            .await
            .map_err(|e| AppError::Internal(format!("Join error: {}", e)))??
            .ok_or_else(|| {
                AppError::Validation(format!("Claude API key profile not found: {}", id_str))
            })?;

        let checked_at_ms = now_ms();
        let cancel_opt = self.cancel_token.read().clone();
        let probe_res = if let Some(token) = cancel_opt {
            tokio::select! {
                _ = token.cancelled() => Err(AppError::Module {
                    id: "ai_hub".to_string(),
                    reason: "Quota probe cancelled because AI Hub was disabled".to_string(),
                }),
                res = self.http_client.probe_quota(&row.base_url, &row.api_key, &row.default_model) => res,
            }
        } else {
            self.http_client
                .probe_quota(&row.base_url, &row.api_key, &row.default_model)
                .await
        };

        let result = match probe_res {
            Ok(raw) => {
                let spend_usd = raw
                    .spend_header
                    .as_deref()
                    .and_then(|s| s.trim().parse::<f64>().ok())
                    .filter(|v| v.is_finite() && *v >= 0.0);

                if raw.status_code == 422 {
                    let body_lower = raw.body_snippet.to_ascii_lowercase();
                    let budget_related = [
                        "budget",
                        "exceeded",
                        "quota",
                        "credit",
                        "limit",
                        "insufficient",
                    ]
                    .iter()
                    .any(|keyword| body_lower.contains(keyword));
                    if budget_related {
                        let effective_spend = spend_usd.unwrap_or(row.budget_usd);
                        let (rem_pct, tokens) =
                            compute_quota_metrics(effective_spend, row.budget_usd);
                        ClaudeQuotaProbeResult {
                            key_id: row.id.clone(),
                            spend_usd: Some(effective_spend),
                            budget_usd: row.budget_usd,
                            remaining_pct: Some(rem_pct),
                            est_tokens_left: Some(tokens),
                            status: ClaudeKeyStatus::Exhausted,
                            http_status: Some(raw.status_code),
                            checked_at_ms,
                            message: "422 ExceededBudget — key budget exhausted".to_string(),
                        }
                    } else {
                        ClaudeQuotaProbeResult {
                            key_id: row.id.clone(),
                            spend_usd,
                            budget_usd: row.budget_usd,
                            remaining_pct: spend_usd
                                .map(|s| compute_quota_metrics(s, row.budget_usd).0),
                            est_tokens_left: spend_usd
                                .map(|s| compute_quota_metrics(s, row.budget_usd).1),
                            status: ClaudeKeyStatus::Error,
                            http_status: Some(raw.status_code),
                            checked_at_ms,
                            message: format!(
                                "HTTP 422 request validation error: {}",
                                raw.body_snippet
                            ),
                        }
                    }
                } else if raw.status_code == 401 || raw.status_code == 403 {
                    ClaudeQuotaProbeResult {
                        key_id: row.id.clone(),
                        spend_usd,
                        budget_usd: row.budget_usd,
                        remaining_pct: None,
                        est_tokens_left: None,
                        status: ClaudeKeyStatus::Invalid,
                        http_status: Some(raw.status_code),
                        checked_at_ms,
                        message: format!("Authentication rejected (HTTP {})", raw.status_code),
                    }
                } else if (200..300).contains(&raw.status_code) {
                    let (rem_pct, tokens, status, msg) = if let Some(spend) = spend_usd {
                        let (pct, est) = compute_quota_metrics(spend, row.budget_usd);
                        let st = if pct <= 10.0 {
                            ClaudeKeyStatus::Exhausted
                        } else if pct <= 25.0 {
                            ClaudeKeyStatus::Warning
                        } else {
                            ClaudeKeyStatus::Healthy
                        };
                        (
                            Some(pct),
                            Some(est),
                            st,
                            format!(
                                "Live spend ${:.4} / ${:.2} ({:.1}% remaining)",
                                spend, row.budget_usd, pct
                            ),
                        )
                    } else {
                        (
                            None,
                            None,
                            ClaudeKeyStatus::Unknown,
                            "Key reachable but x-litellm-key-spend header was missing; spend and remaining quota are unknown".to_string(),
                        )
                    };
                    ClaudeQuotaProbeResult {
                        key_id: row.id.clone(),
                        spend_usd,
                        budget_usd: row.budget_usd,
                        remaining_pct: rem_pct,
                        est_tokens_left: tokens,
                        status,
                        http_status: Some(raw.status_code),
                        checked_at_ms,
                        message: msg,
                    }
                } else {
                    ClaudeQuotaProbeResult {
                        key_id: row.id.clone(),
                        spend_usd,
                        budget_usd: row.budget_usd,
                        remaining_pct: spend_usd
                            .map(|s| compute_quota_metrics(s, row.budget_usd).0),
                        est_tokens_left: spend_usd
                            .map(|s| compute_quota_metrics(s, row.budget_usd).1),
                        status: ClaudeKeyStatus::Error,
                        http_status: Some(raw.status_code),
                        checked_at_ms,
                        message: format!(
                            "Unexpected HTTP {}: {}",
                            raw.status_code, raw.body_snippet
                        ),
                    }
                }
            }
            Err(e) => ClaudeQuotaProbeResult {
                key_id: row.id.clone(),
                spend_usd: row.last_spend_usd,
                budget_usd: row.budget_usd,
                remaining_pct: row.last_remaining_pct,
                est_tokens_left: row
                    .last_spend_usd
                    .map(|s| compute_quota_metrics(s, row.budget_usd).1),
                status: ClaudeKeyStatus::Error,
                http_status: None,
                checked_at_ms,
                message: e.to_string(),
            },
        };

        let db_write = self.db.clone();
        let save_id = result.key_id.clone();
        let save_spend = result.spend_usd;
        let save_pct = result.remaining_pct;
        let save_status = result.status.as_str().to_string();
        let _ = tokio::task::spawn_blocking(move || {
            db_write.update_claude_key_quota(
                &save_id,
                save_spend,
                save_pct,
                &save_status,
                checked_at_ms,
            )
        })
        .await;

        Ok(result)
    }

    pub async fn activate_key(&self, key_id: &str) -> AppResult<ClaudeSwitchResult> {
        self.ensure_running()?;
        let id_str = key_id.trim().to_string();
        if id_str.is_empty() {
            return Err(AppError::Validation("Key ID cannot be empty".to_string()));
        }

        let db_read = self.db.clone();
        let id_lookup = id_str.clone();
        let row = tokio::task::spawn_blocking(move || db_read.get_claude_key(&id_lookup))
            .await
            .map_err(|e| AppError::Internal(format!("Join error: {}", e)))??
            .ok_or_else(|| {
                AppError::Validation(format!("Claude API key profile not found: {}", id_str))
            })?;

        let settings_path = self.resolve_settings_path()?;
        let settings_path_for_fs = settings_path.clone();
        let api_key = row.api_key.clone();
        let base_url = row.base_url.clone();
        let model = row.default_model.clone();

        let backup_res = tokio::task::spawn_blocking(move || {
            write_claude_settings_atomic(&settings_path_for_fs, &api_key, &base_url, &model)
        })
        .await
        .map_err(|e| AppError::Internal(format!("Join error: {}", e)))?;

        let switched_at_ms = now_ms();
        let settings_path_str = settings_path.to_string_lossy().to_string();

        match backup_res {
            Ok(backup_path) => {
                let backup_str = backup_path.map(|p| p.to_string_lossy().to_string());
                let db_write = self.db.clone();
                let active_id = row.id.clone();
                let audit_path = settings_path_str.clone();
                let audit_bak = backup_str.clone();
                tokio::task::spawn_blocking(move || -> AppResult<()> {
                    db_write.set_active_claude_key(&active_id)?;
                    db_write.record_claude_switch_audit(
                        switched_at_ms,
                        &active_id,
                        &audit_path,
                        audit_bak.as_deref(),
                        true,
                    )?;
                    Ok(())
                })
                .await
                .map_err(|e| AppError::Internal(format!("Join error: {}", e)))??;

                tracing::info!("Switched active Claude Code key profile to {}", row.id);

                Ok(ClaudeSwitchResult {
                    key_id: row.id,
                    label: row.label,
                    settings_path: settings_path_str,
                    backup_path: backup_str,
                    switched_at_ms,
                })
            }
            Err(e) => {
                let db_audit = self.db.clone();
                let fail_id = row.id.clone();
                let fail_path = settings_path_str.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    db_audit.record_claude_switch_audit(
                        switched_at_ms,
                        &fail_id,
                        &fail_path,
                        None,
                        false,
                    )
                })
                .await;
                Err(e)
            }
        }
    }

    pub async fn auto_switch_healthiest(&self) -> AppResult<ClaudeSwitchResult> {
        self.ensure_running()?;
        let profiles = self.list_keys().await?;
        if profiles.is_empty() {
            return Err(AppError::Validation(
                "No Claude API key profiles configured".to_string(),
            ));
        }

        let best = pick_healthiest_profile(&profiles).ok_or_else(|| {
            AppError::Validation(
                "No key has a verified healthy quota result. Run a quota check first.".to_string(),
            )
        })?;

        self.activate_key(&best.id).await
    }
}

struct FallbackErrorQuotaClient(String);

#[async_trait::async_trait]
impl QuotaHttpClient for FallbackErrorQuotaClient {
    async fn probe_quota(
        &self,
        _base_url: &str,
        _api_key: &str,
        _model: &str,
    ) -> AppResult<RawQuotaResponse> {
        Err(AppError::Internal(self.0.clone()))
    }
}

#[async_trait::async_trait]
impl LuminexModule for AiHubModule {
    fn id(&self) -> &'static str {
        "ai_hub"
    }

    fn setting_key(&self) -> &'static str {
        "enable_ai_hub"
    }

    async fn start(&self, ctx: ModuleContext) -> AppResult<()> {
        *self.cancel_token.write() = Some(ctx.cancel_token);
        *self.health.write() = ModuleHealth::Running;
        tracing::info!("AI Hub module started");
        Ok(())
    }

    async fn stop(&self) -> AppResult<()> {
        if let Some(token) = self.cancel_token.write().take() {
            token.cancel();
        }
        *self.health.write() = ModuleHealth::Disabled;
        tracing::info!("AI Hub module stopped");
        Ok(())
    }

    fn health(&self) -> ModuleHealth {
        self.health.read().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct MockQuotaClient {
        response: Mutex<Option<AppResult<RawQuotaResponse>>>,
    }

    impl MockQuotaClient {
        fn returning(res: AppResult<RawQuotaResponse>) -> Self {
            Self {
                response: Mutex::new(Some(res)),
            }
        }
    }

    #[async_trait::async_trait]
    impl QuotaHttpClient for MockQuotaClient {
        async fn probe_quota(
            &self,
            _base_url: &str,
            _api_key: &str,
            _model: &str,
        ) -> AppResult<RawQuotaResponse> {
            let mut guard = self
                .response
                .lock()
                .map_err(|_| AppError::Internal("mock lock poisoned".to_string()))?;
            guard.take().unwrap_or_else(|| {
                Err(AppError::Internal(
                    "no mock response configured".to_string(),
                ))
            })
        }
    }

    fn temp_test_dir(prefix: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("{}_{}", prefix, now_ms()));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn test_mask_api_key_and_url_validation() {
        assert_eq!(mask_api_key("sk-ant-1234567890abcd"), "sk-an...abcd");
        assert_eq!(mask_api_key("short"), "****");
        assert!(validate_base_url("https://api.ai.kodekloud.com/").is_ok());
        assert!(validate_base_url("http://localhost:8080").is_ok());
        assert!(validate_base_url("file:///etc/passwd").is_err());
        assert!(validate_base_url("http://evil.example.com").is_err());
    }

    #[test]
    fn test_compute_quota_metrics() {
        let (pct, tokens) = compute_quota_metrics(0.25, 0.50);
        assert!((pct - 50.0).abs() < 0.01);
        assert_eq!(tokens, 650_000);

        let (pct_over, tokens_over) = compute_quota_metrics(0.75, 0.50);
        assert_eq!(pct_over, 0.0);
        assert_eq!(tokens_over, 0);
    }

    #[tokio::test]
    async fn test_crud_quota_probe_and_atomic_switch() -> AppResult<()> {
        let dir = temp_test_dir("luminex_ai_hub_crud");
        let db = Arc::new(AppDb::new(dir.join("test.db"))?);
        let settings_path = dir.join(".claude").join("settings.json");

        // Seed existing settings with unrelated keys to verify preservation
        if let Some(parent) = settings_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(
            &settings_path,
            r#"{"permissions":{"allow":["Bash"]},"theme":"dark"}"#,
        )?;

        let mock = Arc::new(MockQuotaClient::returning(Ok(RawQuotaResponse {
            status_code: 200,
            spend_header: Some("0.10".to_string()),
            body_snippet: "{}".to_string(),
        })));
        let module = AiHubModule::with_dependencies(db, mock, settings_path.clone());

        let saved = module
            .upsert_key(ClaudeKeyInput {
                id: Some("kk-1".to_string()),
                label: "KodeKloud #1".to_string(),
                account_email: "dev1@gmail.com".to_string(),
                base_url: "https://api.ai.kodekloud.com".to_string(),
                api_key: "sk-kk-secret-9999".to_string(),
                default_model: "claude-haiku-5-5".to_string(),
                budget_usd: Some(0.50),
            })
            .await?;
        assert_eq!(saved.api_key_masked, "sk-kk...9999");

        let probe = module.check_quota("kk-1").await?;
        assert_eq!(probe.status, ClaudeKeyStatus::Healthy);
        assert_eq!(probe.spend_usd, Some(0.10));
        assert_eq!(probe.remaining_pct, Some(80.0));

        let switched = module.activate_key("kk-1").await?;
        assert_eq!(switched.key_id, "kk-1");
        assert!(switched.backup_path.is_some());
        assert!(settings_path.with_extension("json.bak").exists());

        let updated_json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&settings_path)?)?;
        assert_eq!(
            updated_json.get("theme").and_then(|v| v.as_str()),
            Some("dark")
        );
        assert_eq!(
            updated_json.get("model").and_then(|v| v.as_str()),
            Some("claude-haiku-5-5")
        );
        assert_eq!(
            updated_json
                .get("env")
                .and_then(|e| e.get("ANTHROPIC_AUTH_TOKEN"))
                .and_then(|v| v.as_str()),
            Some("sk-kk-secret-9999")
        );

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    async fn seed_single_key_module(
        prefix: &str,
        key_id: &str,
        raw: RawQuotaResponse,
    ) -> AppResult<(Arc<AppDb>, std::path::PathBuf, AiHubModule)> {
        let dir = temp_test_dir(prefix);
        let db = Arc::new(AppDb::new(dir.join("test.db"))?);
        let settings_path = dir.join(".claude").join("settings.json");
        let mock = Arc::new(MockQuotaClient::returning(Ok(raw)));
        let module = AiHubModule::with_dependencies(db.clone(), mock, settings_path.clone());
        module
            .upsert_key(ClaudeKeyInput {
                id: Some(key_id.to_string()),
                label: "Probe Key".to_string(),
                account_email: "dev@gmail.com".to_string(),
                base_url: "https://api.ai.kodekloud.com".to_string(),
                api_key: "sk-kk-probe-0001".to_string(),
                default_model: "claude-haiku-5-5".to_string(),
                budget_usd: Some(0.50),
            })
            .await?;
        Ok((db, dir, module))
    }

    #[tokio::test]
    async fn test_200_without_spend_header_is_unknown_not_full_quota() -> AppResult<()> {
        let (_db, dir, module) = seed_single_key_module(
            "luminex_ai_hub_no_spend",
            "kk-nospend",
            RawQuotaResponse {
                status_code: 200,
                spend_header: None,
                body_snippet: "{}".to_string(),
            },
        )
        .await?;

        let probe = module.check_quota("kk-nospend").await?;
        assert_eq!(probe.status, ClaudeKeyStatus::Unknown);
        assert_eq!(probe.spend_usd, None);
        assert_eq!(probe.remaining_pct, None);
        assert!(probe.est_tokens_left.is_none());
        assert!(probe.message.contains("missing"));

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[tokio::test]
    async fn test_422_validation_error_is_error_not_exhausted() -> AppResult<()> {
        let (_db, dir, module) = seed_single_key_module(
            "luminex_ai_hub_422_validation",
            "kk-invalid-req",
            RawQuotaResponse {
                status_code: 422,
                spend_header: None,
                body_snippet: "{\"error\":\"messages: field required\"}".to_string(),
            },
        )
        .await?;

        let probe = module.check_quota("kk-invalid-req").await?;
        assert_eq!(probe.status, ClaudeKeyStatus::Error);
        assert_eq!(probe.remaining_pct, None);
        assert!(probe.message.contains("validation"));

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[tokio::test]
    async fn test_fault_injection_422_and_malformed_settings_refusal() -> AppResult<()> {
        let dir = temp_test_dir("luminex_ai_hub_fault");
        let db = Arc::new(AppDb::new(dir.join("test.db"))?);
        let settings_path = dir.join(".claude").join("settings.json");
        if let Some(parent) = settings_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&settings_path, "{ malformed json !!!")?;

        let mock = Arc::new(MockQuotaClient::returning(Ok(RawQuotaResponse {
            status_code: 422,
            spend_header: Some("0.50".to_string()),
            body_snippet: "ExceededBudget".to_string(),
        })));
        let module = AiHubModule::with_dependencies(db, mock, settings_path.clone());

        module
            .upsert_key(ClaudeKeyInput {
                id: Some("kk-exhausted".to_string()),
                label: "Exhausted Key".to_string(),
                account_email: "dev2@gmail.com".to_string(),
                base_url: "https://api.ai.kodekloud.com".to_string(),
                api_key: "sk-kk-exhausted-0001".to_string(),
                default_model: "claude-haiku-5-5".to_string(),
                budget_usd: Some(0.50),
            })
            .await?;

        let probe = module.check_quota("kk-exhausted").await?;
        assert_eq!(probe.status, ClaudeKeyStatus::Exhausted);
        assert_eq!(probe.remaining_pct, Some(0.0));

        // Refuses to overwrite malformed settings.json
        let switch_err = module.activate_key("kk-exhausted").await;
        assert!(switch_err.is_err());

        // Auto-switch rejects when all keys are exhausted
        let auto_err = module.auto_switch_healthiest().await;
        assert!(auto_err.is_err());

        // Stop releases module and blocks calls
        module.stop().await?;
        assert_eq!(module.health(), ModuleHealth::Disabled);
        assert!(module.list_keys().await.is_err());

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}

#[cfg(test)]
mod hardening_regression_tests {
    use super::*;

    fn profile(
        id: &str,
        pct: Option<f64>,
        status: ClaudeKeyStatus,
        checked: Option<u64>,
    ) -> ClaudeKeyProfile {
        ClaudeKeyProfile {
            id: id.to_string(),
            label: id.to_string(),
            account_email: String::new(),
            base_url: String::new(),
            api_key_masked: String::new(),
            default_model: String::new(),
            budget_usd: 0.5,
            last_spend_usd: None,
            last_remaining_pct: pct,
            est_tokens_left: None,
            last_status: status,
            last_checked_ms: checked,
            is_active: false,
        }
    }

    #[test]
    fn base_url_rejects_key_exfiltration_bypasses() {
        for bad in [
            "http://localhost.attacker.tld",
            "http://localhost:8080@attacker.tld",
            "http://127.0.0.1.nip.io",
            "http://127.0.0.1@attacker.tld",
            "http://attacker.tld",
            "https://user:pw@api.example.com",
            "https://api.example.com/?leak=1",
            "https://api.example.com/#frag",
            "ftp://api.example.com",
            "localhost:8080",
            "https://",
        ] {
            assert!(validate_base_url(bad).is_err(), "must reject {bad}");
        }
    }

    #[test]
    fn base_url_accepts_https_and_exact_loopback() {
        assert_eq!(
            validate_base_url("https://api.ai.kodekloud.com/")
                .ok()
                .as_deref(),
            Some("https://api.ai.kodekloud.com")
        );
        assert_eq!(
            validate_base_url("http://localhost:4000").ok().as_deref(),
            Some("http://localhost:4000")
        );
        assert_eq!(
            validate_base_url("http://127.0.0.1:8080/").ok().as_deref(),
            Some("http://127.0.0.1:8080")
        );
    }

    #[test]
    fn auto_switch_ignores_unprobed_keys_and_prefers_verified_healthy() {
        let unprobed = profile("unprobed", None, ClaudeKeyStatus::Unknown, None);
        let low = profile("low", Some(40.0), ClaudeKeyStatus::Healthy, Some(1));
        let high = profile("high", Some(70.0), ClaudeKeyStatus::Warning, Some(2));
        let exhausted = profile("exhausted", Some(95.0), ClaudeKeyStatus::Exhausted, Some(3));
        let all = vec![unprobed.clone(), low, high, exhausted.clone()];
        assert_eq!(
            pick_healthiest_profile(&all).map(|p| p.id.as_str()),
            Some("high")
        );

        assert!(pick_healthiest_profile(&[unprobed]).is_none());
        assert!(pick_healthiest_profile(&[exhausted]).is_none());
    }

    #[test]
    fn capped_append_never_exceeds_cap() {
        let mut buf = Vec::new();
        for _ in 0..10 {
            append_capped(&mut buf, &[b'x'; 1000], MAX_RESPONSE_BYTES);
        }
        assert_eq!(buf.len(), MAX_RESPONSE_BYTES);
    }

    #[test]
    fn prune_rotated_backups_keeps_primary_and_newest_five() -> AppResult<()> {
        let dir = std::env::temp_dir().join(format!("luminex_prune_bak_{}", now_ms()));
        std::fs::create_dir_all(&dir)?;
        let settings = dir.join("settings.json");
        std::fs::write(&settings, "{}")?;
        let primary = dir.join("settings.json.bak");
        std::fs::write(&primary, "PRIMARY")?;

        let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        for index in 0..8u64 {
            let path = dir.join(format!("settings.json.{index}.bak"));
            std::fs::write(&path, format!("rotated-{index}"))?;
            let modified = base + Duration::from_secs(index * 60);
            std::fs::File::options()
                .write(true)
                .open(&path)?
                .set_modified(modified)?;
        }

        prune_rotated_backups(&settings, MAX_ROTATED_SETTINGS_BACKUPS)?;

        assert_eq!(std::fs::read_to_string(&primary)?, "PRIMARY");
        assert_eq!(std::fs::read_to_string(&settings)?, "{}");
        for index in 0..3u64 {
            assert!(!dir.join(format!("settings.json.{index}.bak")).exists());
        }
        for index in 3..8u64 {
            assert!(dir.join(format!("settings.json.{index}.bak")).exists());
        }
        let remaining_rotated = std::fs::read_dir(&dir)?
            .filter_map(|entry| entry.ok())
            .filter(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.starts_with("settings.json.")
                    && name != "settings.json.bak"
                    && name.ends_with(".bak")
            })
            .count();
        assert_eq!(remaining_rotated, MAX_ROTATED_SETTINGS_BACKUPS);

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn backup_never_clobbers_an_existing_backup() -> AppResult<()> {
        let dir = std::env::temp_dir().join(format!("luminex_bak_{}", now_ms()));
        std::fs::create_dir_all(&dir)?;
        let settings = dir.join("settings.json");
        std::fs::write(&settings, "{}")?;
        let primary = settings.with_extension("json.bak");
        std::fs::write(&primary, "ORIGINAL")?;

        let created = create_unique_backup(&settings, b"{\"a\":1}")?;
        assert_ne!(created, primary);
        assert_eq!(std::fs::read_to_string(&primary)?, "ORIGINAL");
        assert_eq!(std::fs::read_to_string(&created)?, "{\"a\":1}");

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
