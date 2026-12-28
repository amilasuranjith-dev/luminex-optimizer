use crate::core::error::{AppError, AppResult};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::thread;

use luminex_platform::{
    calculate_tunnel_overhead_ratio, format_cleaner_trends_csv, format_export_json,
    format_network_trends_csv, protect_secret, unprotect_secret, AnalyticsSummary,
    CleanerTrendPoint, NetworkTrendPoint, PruneResult, SystemTrendPoint,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../src/bindings/DailyNetworkUsage.ts")]
pub struct DailyNetworkUsage {
    pub date: String,
    #[ts(type = "number")]
    pub physical_in_bytes: u64,
    #[ts(type = "number")]
    pub physical_out_bytes: u64,
    #[ts(type = "number")]
    pub tunnel_in_bytes: u64,
    #[ts(type = "number")]
    pub tunnel_out_bytes: u64,
    #[ts(type = "number")]
    pub last_updated_ms: u64,
}

#[derive(Debug, Clone)]
pub struct AiStudioPostRow {
    pub id: i64,
    pub created_at_ms: u64,
    pub language: String,
    pub platform: String,
    pub content_json: String,
}

#[derive(Debug, Clone)]
pub struct VpnServerRow {
    pub id: String,
    pub label: String,
    pub host: String,
    pub port: u16,
    pub ssh_user: String,
    pub monthly_cap_gb: f64,
    pub last_used_gb: Option<f64>,
    pub last_checked_ms: Option<u64>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ClaudeKeyUpsert {
    pub id: String,
    pub label: String,
    pub account_email: String,
    pub base_url: String,
    pub api_key: String,
    pub default_model: String,
    pub budget_usd: f64,
}

#[derive(Debug, Clone)]
pub struct ClaudeKeyRow {
    pub id: String,
    pub label: String,
    pub account_email: String,
    pub base_url: String,
    pub api_key: String,
    pub default_model: String,
    pub budget_usd: f64,
    pub last_spend_usd: Option<f64>,
    pub last_remaining_pct: Option<f64>,
    pub last_status: String,
    pub last_checked_ms: Option<u64>,
    pub is_active: bool,
    pub created_at: u64,
    pub updated_at: u64,
}

pub enum DbWriteTask {
    SetAiStudioSecret {
        name: String,
        value: Option<String>,
        respond_to: SyncSender<AppResult<()>>,
    },
    InsertAiStudioPost {
        created_at_ms: u64,
        language: String,
        platform: String,
        content_json: String,
        respond_to: SyncSender<AppResult<i64>>,
    },
    SetSetting {
        key: String,
        value: String,
        respond_to: SyncSender<AppResult<()>>,
    },
    RecordNetworkDaily {
        date: String,
        physical_in_delta: u64,
        physical_out_delta: u64,
        tunnel_in_delta: u64,
        tunnel_out_delta: u64,
        respond_to: SyncSender<AppResult<()>>,
    },
    RecordCleanerAudit {
        timestamp_ms: u64,
        category: String,
        path: String,
        bytes_freed: u64,
        mode: String,
        success: bool,
        respond_to: SyncSender<AppResult<()>>,
    },
    RecordTelemetrySample {
        timestamp_ms: u64,
        cpu_percent: f32,
        ram_percent: f32,
        gpu_percent: Option<f32>,
        respond_to: SyncSender<AppResult<()>>,
    },
    PruneAnalytics {
        network_days: u32,
        cleaner_days: u32,
        telemetry_days: u32,
        respond_to: SyncSender<AppResult<PruneResult>>,
    },
    UpsertClaudeKey {
        id: String,
        label: String,
        account_email: String,
        base_url: String,
        api_key: String,
        default_model: String,
        budget_usd: f64,
        respond_to: SyncSender<AppResult<()>>,
    },
    DeleteClaudeKey {
        id: String,
        respond_to: SyncSender<AppResult<bool>>,
    },
    UpdateClaudeKeyQuota {
        id: String,
        spend_usd: Option<f64>,
        remaining_pct: Option<f64>,
        status: String,
        checked_at_ms: u64,
        respond_to: SyncSender<AppResult<()>>,
    },
    SetActiveClaudeKey {
        id: String,
        respond_to: SyncSender<AppResult<()>>,
    },
    RecordClaudeSwitchAudit {
        timestamp_ms: u64,
        key_id: String,
        settings_path: String,
        backup_path: Option<String>,
        success: bool,
        respond_to: SyncSender<AppResult<()>>,
    },
    ListVpnServers {
        respond_to: SyncSender<AppResult<Vec<VpnServerRow>>>,
    },
    UpsertVpnServer {
        row: VpnServerRow,
        respond_to: SyncSender<AppResult<()>>,
    },
    UpdateVpnServerProbe {
        id: String,
        used_gb: Option<f64>,
        checked_at_ms: u64,
        error: Option<String>,
        respond_to: SyncSender<AppResult<()>>,
    },
}

fn map_cleaner_audit_category(category: &str) -> luminex_platform::cleaner::CleanCategory {
    use luminex_platform::cleaner::CleanCategory;
    match category {
        "SystemJunk" => CleanCategory::SystemJunk,
        "BrowserCaches" => CleanCategory::BrowserCaches,
        "DevCaches" => CleanCategory::DevCaches,
        other if other == "DevArtifact" || other.starts_with("DevArtifact:") => {
            CleanCategory::DevCaches
        }
        _ => CleanCategory::OemLeftovers,
    }
}

fn cleaner_category_label(category: &str) -> String {
    match map_cleaner_audit_category(category) {
        luminex_platform::cleaner::CleanCategory::SystemJunk => "SystemJunk".to_string(),
        luminex_platform::cleaner::CleanCategory::BrowserCaches => "BrowserCaches".to_string(),
        luminex_platform::cleaner::CleanCategory::DevCaches => "DevCaches".to_string(),
        luminex_platform::cleaner::CleanCategory::OemLeftovers => "OemLeftovers".to_string(),
    }
}

#[derive(Clone)]
pub struct AppDb {
    write_tx: SyncSender<DbWriteTask>,
    db_path: PathBuf,
}

impl AppDb {
    pub fn new<P: AsRef<Path>>(path: P) -> AppResult<Self> {
        let db_path = path.as_ref().to_path_buf();
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        // Initialize connection and run migrations
        let mut conn = Self::open_connection(&db_path)?;
        Self::run_migrations(&mut conn)?;

        // Bounded channel with capacity 100 for write queue
        let (write_tx, write_rx) = sync_channel::<DbWriteTask>(100);
        let worker_path = db_path.clone();

        thread::Builder::new()
            .name("luminex-db-writer".to_string())
            .spawn(move || {
                Self::writer_worker(worker_path, write_rx);
            })?;

        Ok(Self { write_tx, db_path })
    }

    pub fn new_in_memory() -> AppResult<Self> {
        let (write_tx, write_rx) = sync_channel::<DbWriteTask>(100);
        thread::Builder::new()
            .name("luminex-db-writer-mem".to_string())
            .spawn(move || {
                let conn_res = Connection::open_in_memory();
                if let Ok(mut conn) = conn_res {
                    let _ = Self::run_migrations(&mut conn);
                    while let Ok(task) = write_rx.recv() {
                        match task {
                            DbWriteTask::SetSetting { key, value, respond_to } => {
                                let now = std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .unwrap_or_default()
                                    .as_secs() as i64;
                                let res = conn.execute(
                                    "INSERT OR REPLACE INTO app_settings (key, value, updated_at) VALUES (?1, ?2, ?3)",
                                    rusqlite::params![key, value, now],
                                ).map(|_| ()).map_err(AppError::from);
                                let _ = respond_to.send(res);
                            }
                            DbWriteTask::RecordNetworkDaily {
                                date,
                                physical_in_delta,
                                physical_out_delta,
                                tunnel_in_delta,
                                tunnel_out_delta,
                                respond_to,
                            } => {
                                let now = std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .unwrap_or_default()
                                    .as_millis() as i64;
                                let res = conn.execute(
                                    "INSERT INTO network_daily_usage (date, physical_in_bytes, physical_out_bytes, tunnel_in_bytes, tunnel_out_bytes, last_updated_ms)
                                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                                     ON CONFLICT(date) DO UPDATE SET
                                        physical_in_bytes = physical_in_bytes + excluded.physical_in_bytes,
                                        physical_out_bytes = physical_out_bytes + excluded.physical_out_bytes,
                                        tunnel_in_bytes = tunnel_in_bytes + excluded.tunnel_in_bytes,
                                        tunnel_out_bytes = tunnel_out_bytes + excluded.tunnel_out_bytes,
                                        last_updated_ms = excluded.last_updated_ms",
                                    rusqlite::params![
                                        date,
                                        physical_in_delta as i64,
                                        physical_out_delta as i64,
                                        tunnel_in_delta as i64,
                                        tunnel_out_delta as i64,
                                        now
                                    ],
                                ).map(|_| ()).map_err(AppError::from);
                                let _ = respond_to.send(res);
                            }
                            DbWriteTask::RecordCleanerAudit {
                                timestamp_ms,
                                category,
                                path,
                                bytes_freed,
                                mode,
                                success,
                                respond_to,
                            } => {
                                let res = conn.execute(
                                    "INSERT INTO cleaner_audit (timestamp_ms, category, path, bytes_freed, mode, success)
                                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                                    rusqlite::params![
                                        timestamp_ms as i64,
                                        category,
                                        path,
                                        bytes_freed as i64,
                                        mode,
                                        if success { 1 } else { 0 },
                                    ],
                                ).map(|_| ()).map_err(AppError::from);
                                let _ = respond_to.send(res);
                            }
                            DbWriteTask::RecordTelemetrySample {
                                timestamp_ms,
                                cpu_percent,
                                ram_percent,
                                gpu_percent,
                                respond_to,
                            } => {
                                let res = conn.execute(
                                    "INSERT INTO telemetry_rollups (timestamp_ms, cpu_percent, ram_percent, gpu_percent)
                                     VALUES (?1, ?2, ?3, ?4)",
                                    rusqlite::params![
                                        timestamp_ms as i64,
                                        cpu_percent as f64,
                                        ram_percent as f64,
                                        gpu_percent.map(f64::from),
                                    ],
                                ).map(|_| ()).map_err(AppError::from);
                                let _ = respond_to.send(res);
                            }
                            DbWriteTask::PruneAnalytics {
                                network_days,
                                cleaner_days,
                                telemetry_days,
                                respond_to,
                            } => {
                                let res = (|| -> AppResult<PruneResult> {
                                    let now_ms = std::time::SystemTime::now()
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .unwrap_or_default()
                                        .as_millis() as u64;

                                    let net_clause = format!("-{} days", network_days);
                                    let net_del = conn.execute(
                                        "DELETE FROM network_daily_usage WHERE date < date('now', ?1)",
                                        rusqlite::params![net_clause],
                                    )? as u64;

                                    let cleaner_cutoff = now_ms.saturating_sub((cleaner_days as u64) * 86_400_000);
                                    let cleaner_del = conn.execute(
                                        "DELETE FROM cleaner_audit WHERE timestamp_ms < ?1",
                                        rusqlite::params![cleaner_cutoff as i64],
                                    )? as u64;

                                    let telem_cutoff = now_ms.saturating_sub((telemetry_days as u64) * 86_400_000);
                                    let telem_del = conn.execute(
                                        "DELETE FROM telemetry_rollups WHERE timestamp_ms < ?1",
                                        rusqlite::params![telem_cutoff as i64],
                                    )? as u64;

                                    Ok(PruneResult {
                                        network_rows_deleted: net_del,
                                        cleaner_rows_deleted: cleaner_del,
                                        telemetry_rows_deleted: telem_del,
                                        db_size_before_bytes: 0,
                                        db_size_after_bytes: 0,
                                    })
                                })();
                                let _ = respond_to.send(res);
                            }
                            DbWriteTask::ListVpnServers { respond_to } => {
                                let _ = respond_to.send(Self::read_vpn_server_rows(&conn));
                            }
                            DbWriteTask::UpsertVpnServer { row, respond_to } => {
                                let _ = respond_to.send(Self::write_vpn_server(&conn, row));
                            }
                            DbWriteTask::UpdateVpnServerProbe {
                                id,
                                used_gb,
                                checked_at_ms,
                                error,
                                respond_to,
                            } => {
                                let _ = respond_to.send(Self::write_vpn_server_probe(
                                    &conn,
                                    &id,
                                    used_gb,
                                    checked_at_ms,
                                    error,
                                ));
                            }
                            other => {
                                Self::handle_claude_write_task(&mut conn, other);
                            }
                        }
                    }
                }
            })?;

        Ok(Self {
            write_tx,
            db_path: PathBuf::from(":memory:"),
        })
    }

    fn open_connection(path: &Path) -> AppResult<Connection> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "busy_timeout", 5000)?;
        Ok(conn)
    }

    fn run_migrations(conn: &mut Connection) -> AppResult<()> {
        let mut user_version: u32 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;

        if user_version == 0 {
            let tx = conn.transaction()?;
            tx.execute(
                "CREATE TABLE IF NOT EXISTS app_settings (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL,
                    updated_at INTEGER NOT NULL
                )",
                [],
            )?;
            tx.execute("PRAGMA user_version = 1", [])?;
            tx.commit()?;
            user_version = 1;
        }

        if user_version < 2 {
            let tx = conn.transaction()?;
            tx.execute(
                "CREATE TABLE IF NOT EXISTS network_daily_usage (
                    date TEXT PRIMARY KEY,
                    physical_in_bytes INTEGER NOT NULL,
                    physical_out_bytes INTEGER NOT NULL,
                    tunnel_in_bytes INTEGER NOT NULL,
                    tunnel_out_bytes INTEGER NOT NULL,
                    last_updated_ms INTEGER NOT NULL
                )",
                [],
            )?;
            tx.execute("PRAGMA user_version = 2", [])?;
            tx.commit()?;
            user_version = 2;
        }

        if user_version < 3 {
            let tx = conn.transaction()?;
            tx.execute(
                "CREATE TABLE IF NOT EXISTS cleaner_audit (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    timestamp_ms INTEGER NOT NULL,
                    category TEXT NOT NULL,
                    path TEXT NOT NULL,
                    bytes_freed INTEGER NOT NULL,
                    mode TEXT NOT NULL,
                    success INTEGER NOT NULL
                )",
                [],
            )?;
            tx.execute(
                "CREATE INDEX IF NOT EXISTS idx_cleaner_audit_time ON cleaner_audit (timestamp_ms)",
                [],
            )?;
            tx.execute("PRAGMA user_version = 3", [])?;
            tx.commit()?;
            user_version = 3;
        }

        if user_version < 4 {
            let tx = conn.transaction()?;
            tx.execute(
                "CREATE TABLE IF NOT EXISTS telemetry_rollups (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    timestamp_ms INTEGER NOT NULL,
                    cpu_percent REAL NOT NULL,
                    ram_percent REAL NOT NULL,
                    gpu_percent REAL
                )",
                [],
            )?;
            tx.execute(
                "CREATE INDEX IF NOT EXISTS idx_telemetry_rollups_time ON telemetry_rollups (timestamp_ms)",
                [],
            )?;
            tx.execute("PRAGMA user_version = 4", [])?;
            tx.commit()?;
            user_version = 4;
        }

        if user_version < 5 {
            let tx = conn.transaction()?;
            tx.execute(
                "CREATE TABLE IF NOT EXISTS claude_api_keys (
                    id TEXT PRIMARY KEY,
                    label TEXT NOT NULL,
                    account_email TEXT NOT NULL,
                    base_url TEXT NOT NULL,
                    api_key TEXT NOT NULL,
                    default_model TEXT NOT NULL,
                    budget_usd REAL NOT NULL DEFAULT 0.50,
                    last_spend_usd REAL,
                    last_remaining_pct REAL,
                    last_status TEXT NOT NULL DEFAULT 'Unknown',
                    last_checked_ms INTEGER,
                    is_active INTEGER NOT NULL DEFAULT 0,
                    created_at INTEGER NOT NULL,
                    updated_at INTEGER NOT NULL
                )",
                [],
            )?;
            tx.execute(
                "CREATE TABLE IF NOT EXISTS claude_switch_audit (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    timestamp_ms INTEGER NOT NULL,
                    key_id TEXT NOT NULL,
                    settings_path TEXT NOT NULL,
                    backup_path TEXT,
                    success INTEGER NOT NULL
                )",
                [],
            )?;
            tx.execute("PRAGMA user_version = 5", [])?;
            tx.commit()?;
            user_version = 5;
        }

        if user_version < 6 {
            let tx = conn.transaction()?;
            tx.execute(
                "CREATE TABLE IF NOT EXISTS ai_studio_secrets (
                    name TEXT PRIMARY KEY,
                    value TEXT NOT NULL,
                    updated_at INTEGER NOT NULL
                )",
                [],
            )?;
            tx.execute(
                "CREATE TABLE IF NOT EXISTS ai_studio_posts (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    created_at_ms INTEGER NOT NULL,
                    language TEXT NOT NULL,
                    platform TEXT NOT NULL,
                    content_json TEXT NOT NULL
                )",
                [],
            )?;
            tx.execute("PRAGMA user_version = 6", [])?;
            tx.commit()?;
            user_version = 6;
        }

        if user_version < 7 {
            let tx = conn.transaction()?;
            tx.execute(
                "CREATE TABLE IF NOT EXISTS vpn_servers (
                    id TEXT PRIMARY KEY,
                    label TEXT NOT NULL,
                    host TEXT NOT NULL,
                    port INTEGER NOT NULL DEFAULT 22,
                    ssh_user TEXT NOT NULL DEFAULT '',
                    monthly_cap_gb REAL NOT NULL DEFAULT 95.0,
                    last_used_gb REAL NULL,
                    last_checked_ms INTEGER NULL,
                    last_error TEXT NULL
                )",
                [],
            )?;
            // No personal server IPs are seeded in source (A-31); users add their own servers via Settings/Daily Hub.
            tx.execute("PRAGMA user_version = 7", [])?;
            tx.commit()?;
            user_version = 7;
        }

        if user_version < 8 {
            let tx = conn.transaction()?;
            tx.execute(
                "CREATE TABLE IF NOT EXISTS telemetry_rollups_v8 (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    timestamp_ms INTEGER NOT NULL,
                    cpu_percent REAL NOT NULL,
                    ram_percent REAL NOT NULL,
                    gpu_percent REAL
                )",
                [],
            )?;
            tx.execute(
                "INSERT INTO telemetry_rollups_v8 (id, timestamp_ms, cpu_percent, ram_percent, gpu_percent)
                 SELECT id, timestamp_ms, cpu_percent, ram_percent, gpu_percent FROM telemetry_rollups",
                [],
            )?;
            tx.execute("DROP TABLE telemetry_rollups", [])?;
            tx.execute(
                "ALTER TABLE telemetry_rollups_v8 RENAME TO telemetry_rollups",
                [],
            )?;
            tx.execute(
                "CREATE INDEX IF NOT EXISTS idx_telemetry_rollups_time ON telemetry_rollups (timestamp_ms)",
                [],
            )?;
            tx.execute("PRAGMA user_version = 8", [])?;
            tx.commit()?;
            user_version = 8;
        }

        let _ = user_version;
        Ok(())
    }

    fn writer_worker(path: PathBuf, rx: Receiver<DbWriteTask>) {
        let mut conn = match Self::open_connection(&path) {
            Ok(c) => c,
            Err(e) => {
                tracing::error!("Failed to open DB writer connection: {}", e);
                return;
            }
        };

        while let Ok(task) = rx.recv() {
            match task {
                DbWriteTask::SetSetting {
                    key,
                    value,
                    respond_to,
                } => {
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs() as i64;
                    let res = conn.execute(
                        "INSERT OR REPLACE INTO app_settings (key, value, updated_at) VALUES (?1, ?2, ?3)",
                        rusqlite::params![key, value, now],
                    ).map(|_| ()).map_err(AppError::from);
                    let _ = respond_to.send(res);
                }
                DbWriteTask::RecordNetworkDaily {
                    date,
                    physical_in_delta,
                    physical_out_delta,
                    tunnel_in_delta,
                    tunnel_out_delta,
                    respond_to,
                } => {
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis() as i64;
                    let res = conn.execute(
                        "INSERT INTO network_daily_usage (date, physical_in_bytes, physical_out_bytes, tunnel_in_bytes, tunnel_out_bytes, last_updated_ms)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                         ON CONFLICT(date) DO UPDATE SET
                            physical_in_bytes = physical_in_bytes + excluded.physical_in_bytes,
                            physical_out_bytes = physical_out_bytes + excluded.physical_out_bytes,
                            tunnel_in_bytes = tunnel_in_bytes + excluded.tunnel_in_bytes,
                            tunnel_out_bytes = tunnel_out_bytes + excluded.tunnel_out_bytes,
                            last_updated_ms = excluded.last_updated_ms",
                        rusqlite::params![
                            date,
                            physical_in_delta as i64,
                            physical_out_delta as i64,
                            tunnel_in_delta as i64,
                            tunnel_out_delta as i64,
                            now
                        ],
                    ).map(|_| ()).map_err(AppError::from);
                    let _ = respond_to.send(res);
                }
                DbWriteTask::RecordCleanerAudit {
                    timestamp_ms,
                    category,
                    path,
                    bytes_freed,
                    mode,
                    success,
                    respond_to,
                } => {
                    let res = conn.execute(
                        "INSERT INTO cleaner_audit (timestamp_ms, category, path, bytes_freed, mode, success)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        rusqlite::params![
                            timestamp_ms as i64,
                            category,
                            path,
                            bytes_freed as i64,
                            mode,
                            if success { 1 } else { 0 },
                        ],
                    ).map(|_| ()).map_err(AppError::from);
                    let _ = respond_to.send(res);
                }
                DbWriteTask::RecordTelemetrySample {
                    timestamp_ms,
                    cpu_percent,
                    ram_percent,
                    gpu_percent,
                    respond_to,
                } => {
                    let res = conn.execute(
                        "INSERT INTO telemetry_rollups (timestamp_ms, cpu_percent, ram_percent, gpu_percent)
                         VALUES (?1, ?2, ?3, ?4)",
                        rusqlite::params![
                            timestamp_ms as i64,
                            cpu_percent as f64,
                            ram_percent as f64,
                            gpu_percent.map(f64::from),
                        ],
                    ).map(|_| ()).map_err(AppError::from);
                    let _ = respond_to.send(res);
                }
                DbWriteTask::PruneAnalytics {
                    network_days,
                    cleaner_days,
                    telemetry_days,
                    respond_to,
                } => {
                    let res = (|| -> AppResult<PruneResult> {
                        let size_before = if path.to_string_lossy() == ":memory:" {
                            0
                        } else {
                            std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0)
                        };

                        let now_ms = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_millis() as u64;

                        let net_clause = format!("-{} days", network_days);
                        let net_del = conn.execute(
                            "DELETE FROM network_daily_usage WHERE date < date('now', ?1)",
                            rusqlite::params![net_clause],
                        )? as u64;

                        let cleaner_cutoff =
                            now_ms.saturating_sub((cleaner_days as u64) * 86_400_000);
                        let cleaner_del = conn.execute(
                            "DELETE FROM cleaner_audit WHERE timestamp_ms < ?1",
                            rusqlite::params![cleaner_cutoff as i64],
                        )? as u64;

                        let telem_cutoff =
                            now_ms.saturating_sub((telemetry_days as u64) * 86_400_000);
                        let telem_del = conn.execute(
                            "DELETE FROM telemetry_rollups WHERE timestamp_ms < ?1",
                            rusqlite::params![telem_cutoff as i64],
                        )? as u64;

                        // Bound claude_switch_audit retention alongside cleaner audit rows (A-29).
                        let _ = conn.execute(
                            "DELETE FROM claude_switch_audit WHERE timestamp_ms < ?1",
                            rusqlite::params![cleaner_cutoff as i64],
                        );

                        let _ = conn.execute("VACUUM", []);

                        let size_after = if path.to_string_lossy() == ":memory:" {
                            0
                        } else {
                            std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0)
                        };

                        Ok(PruneResult {
                            network_rows_deleted: net_del,
                            cleaner_rows_deleted: cleaner_del,
                            telemetry_rows_deleted: telem_del,
                            db_size_before_bytes: size_before,
                            db_size_after_bytes: size_after,
                        })
                    })();
                    let _ = respond_to.send(res);
                }
                other => {
                    Self::handle_claude_write_task(&mut conn, other);
                }
            }
        }
    }

    fn handle_claude_write_task(conn: &mut Connection, task: DbWriteTask) {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        match task {
            DbWriteTask::UpsertClaudeKey {
                id,
                label,
                account_email,
                base_url,
                api_key,
                default_model,
                budget_usd,
                respond_to,
            } => {
                let res = (|| -> AppResult<()> {
                    let stored_api_key = if api_key.is_empty() {
                        String::new()
                    } else {
                        protect_secret(&api_key)?
                    };
                    conn.execute(
                        "INSERT INTO claude_api_keys (
                            id, label, account_email, base_url, api_key, default_model,
                            budget_usd, last_status, is_active, created_at, updated_at
                        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'Unknown', 0, ?8, ?8)
                        ON CONFLICT(id) DO UPDATE SET
                            label = excluded.label,
                            account_email = excluded.account_email,
                            base_url = excluded.base_url,
                            api_key = CASE WHEN excluded.api_key = '' THEN claude_api_keys.api_key ELSE excluded.api_key END,
                            default_model = excluded.default_model,
                            budget_usd = excluded.budget_usd,
                            updated_at = excluded.updated_at",
                        rusqlite::params![
                            id,
                            label,
                            account_email,
                            base_url,
                            stored_api_key,
                            default_model,
                            budget_usd,
                            now_ms
                        ],
                    )
                    .map(|_| ())?;
                    Ok(())
                })();
                let _ = respond_to.send(res);
            }
            DbWriteTask::DeleteClaudeKey { id, respond_to } => {
                let res = conn
                    .execute(
                        "DELETE FROM claude_api_keys WHERE id = ?1",
                        rusqlite::params![id],
                    )
                    .map(|rows| rows > 0)
                    .map_err(AppError::from);
                let _ = respond_to.send(res);
            }
            DbWriteTask::UpdateClaudeKeyQuota {
                id,
                spend_usd,
                remaining_pct,
                status,
                checked_at_ms,
                respond_to,
            } => {
                let res = conn
                    .execute(
                        "UPDATE claude_api_keys
                         SET last_spend_usd = ?2,
                             last_remaining_pct = ?3,
                             last_status = ?4,
                             last_checked_ms = ?5,
                             updated_at = ?6
                         WHERE id = ?1",
                        rusqlite::params![
                            id,
                            spend_usd,
                            remaining_pct,
                            status,
                            checked_at_ms as i64,
                            now_ms
                        ],
                    )
                    .map(|_| ())
                    .map_err(AppError::from);
                let _ = respond_to.send(res);
            }
            DbWriteTask::SetActiveClaudeKey { id, respond_to } => {
                let res = (|| -> AppResult<()> {
                    // Explicit SQLite transaction so a missing key id rolls back cleanly
                    // without leaving zero active keys (A-27).
                    let tx = conn.transaction()?;
                    tx.execute("UPDATE claude_api_keys SET is_active = 0", [])?;
                    let updated = tx.execute(
                        "UPDATE claude_api_keys SET is_active = 1, updated_at = ?2 WHERE id = ?1",
                        rusqlite::params![id, now_ms],
                    )?;
                    if updated == 0 {
                        return Err(AppError::Validation(format!(
                            "Claude API key profile not found: {}",
                            id
                        )));
                    }
                    tx.commit()?;
                    Ok(())
                })();
                let _ = respond_to.send(res);
            }
            DbWriteTask::SetAiStudioSecret {
                name,
                value,
                respond_to,
            } => {
                let outcome: AppResult<()> = match value {
                    Some(secret) => match protect_secret(&secret) {
                        Ok(protected) => conn
                            .execute(
                                "INSERT INTO ai_studio_secrets (name, value, updated_at) VALUES (?1, ?2, ?3)
                                 ON CONFLICT(name) DO UPDATE SET
                                    value = excluded.value,
                                    updated_at = excluded.updated_at",
                                rusqlite::params![name, protected, now_ms],
                            )
                            .map(|_| ())
                            .map_err(AppError::from),
                        Err(err) => Err(AppError::Platform(err)),
                    },
                    None => conn
                        .execute(
                            "DELETE FROM ai_studio_secrets WHERE name = ?1",
                            rusqlite::params![name],
                        )
                        .map(|_| ())
                        .map_err(AppError::from),
                };
                let _ = respond_to.send(outcome);
            }
            DbWriteTask::InsertAiStudioPost {
                created_at_ms,
                language,
                platform,
                content_json,
                respond_to,
            } => {
                let created = i64::try_from(created_at_ms).unwrap_or(i64::MAX);
                let outcome = conn
                    .execute(
                        "INSERT INTO ai_studio_posts (created_at_ms, language, platform, content_json)
                         VALUES (?1, ?2, ?3, ?4)",
                        rusqlite::params![created, language, platform, content_json],
                    )
                    .map(|_| conn.last_insert_rowid())
                    .and_then(|id| {
                        // Bounded history: keep the newest 100 drafts only.
                        conn.execute(
                            "DELETE FROM ai_studio_posts WHERE id NOT IN (
                                SELECT id FROM ai_studio_posts ORDER BY id DESC LIMIT 100
                             )",
                            [],
                        )
                        .map(|_| id)
                    });
                let _ = respond_to.send(outcome.map_err(AppError::from));
            }
            DbWriteTask::RecordClaudeSwitchAudit {
                timestamp_ms,
                key_id,
                settings_path,
                backup_path,
                success,
                respond_to,
            } => {
                let res = conn
                    .execute(
                        "INSERT INTO claude_switch_audit (timestamp_ms, key_id, settings_path, backup_path, success)
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        rusqlite::params![
                            timestamp_ms as i64,
                            key_id,
                            settings_path,
                            backup_path,
                            if success { 1 } else { 0 }
                        ],
                    )
                    .map(|_| ())
                    .map_err(AppError::from);
                let _ = respond_to.send(res);
            }
            DbWriteTask::ListVpnServers { respond_to } => {
                let _ = respond_to.send(AppDb::read_vpn_server_rows(conn));
            }
            DbWriteTask::UpsertVpnServer { row, respond_to } => {
                let _ = respond_to.send(AppDb::write_vpn_server(conn, row));
            }
            DbWriteTask::UpdateVpnServerProbe {
                id,
                used_gb,
                checked_at_ms,
                error,
                respond_to,
            } => {
                let _ = respond_to.send(AppDb::write_vpn_server_probe(
                    conn,
                    &id,
                    used_gb,
                    checked_at_ms,
                    error,
                ));
            }
            _ => {}
        }
    }

    pub fn record_network_daily(
        &self,
        date: &str,
        p_in: u64,
        p_out: u64,
        t_in: u64,
        t_out: u64,
    ) -> AppResult<()> {
        let (tx, rx) = sync_channel(1);
        self.write_tx
            .send(DbWriteTask::RecordNetworkDaily {
                date: date.to_string(),
                physical_in_delta: p_in,
                physical_out_delta: p_out,
                tunnel_in_delta: t_in,
                tunnel_out_delta: t_out,
                respond_to: tx,
            })
            .map_err(|e| AppError::Internal(format!("DB writer channel send failed: {}", e)))?;
        rx.recv()
            .map_err(|e| AppError::Internal(format!("DB writer response recv failed: {}", e)))?
    }

    pub fn get_daily_network_usage(&self, date: &str) -> AppResult<Option<DailyNetworkUsage>> {
        if self.db_path.to_string_lossy() == ":memory:" {
            return Ok(None);
        }
        let conn = Self::open_connection(&self.db_path)?;
        let mut stmt = conn.prepare(
            "SELECT date, physical_in_bytes, physical_out_bytes, tunnel_in_bytes, tunnel_out_bytes, last_updated_ms
             FROM network_daily_usage WHERE date = ?1",
        )?;
        let mut rows = stmt.query([date])?;
        if let Some(row) = rows.next()? {
            let p_in: i64 = row.get(1)?;
            let p_out: i64 = row.get(2)?;
            let t_in: i64 = row.get(3)?;
            let t_out: i64 = row.get(4)?;
            let updated: i64 = row.get(5)?;
            Ok(Some(DailyNetworkUsage {
                date: row.get(0)?,
                physical_in_bytes: p_in as u64,
                physical_out_bytes: p_out as u64,
                tunnel_in_bytes: t_in as u64,
                tunnel_out_bytes: t_out as u64,
                last_updated_ms: updated as u64,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn set_setting(&self, key: &str, value: &str) -> AppResult<()> {
        let (tx, rx) = sync_channel(1);
        self.write_tx
            .send(DbWriteTask::SetSetting {
                key: key.to_string(),
                value: value.to_string(),
                respond_to: tx,
            })
            .map_err(|e| AppError::Internal(format!("DB writer channel send failed: {}", e)))?;
        rx.recv()
            .map_err(|e| AppError::Internal(format!("DB writer response recv failed: {}", e)))?
    }

    pub fn get_setting(&self, key: &str) -> AppResult<Option<String>> {
        if self.db_path.to_string_lossy() == ":memory:" {
            return Ok(None);
        }
        let conn = Self::open_connection(&self.db_path)?;
        let mut stmt = conn.prepare("SELECT value FROM app_settings WHERE key = ?1")?;
        let mut rows = stmt.query([key])?;
        if let Some(row) = rows.next()? {
            let val: String = row.get(0)?;
            Ok(Some(val))
        } else {
            Ok(None)
        }
    }

    pub fn record_cleaner_audit(
        &self,
        category: &str,
        path: &str,
        bytes_freed: u64,
        mode: &str,
        success: bool,
    ) -> AppResult<()> {
        let (tx, rx) = sync_channel(1);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        self.write_tx
            .send(DbWriteTask::RecordCleanerAudit {
                timestamp_ms: now,
                category: category.to_string(),
                path: path.to_string(),
                bytes_freed,
                mode: mode.to_string(),
                success,
                respond_to: tx,
            })
            .map_err(|e| AppError::Internal(format!("DB writer channel send failed: {}", e)))?;
        rx.recv()
            .map_err(|e| AppError::Internal(format!("DB writer response recv failed: {}", e)))?
    }

    pub fn get_cleaner_audit_history(
        &self,
        limit: usize,
    ) -> AppResult<Vec<luminex_platform::cleaner::CleanerAuditEntry>> {
        if self.db_path.to_string_lossy() == ":memory:" {
            return Ok(Vec::new());
        }
        let conn = Self::open_connection(&self.db_path)?;
        let mut stmt = conn.prepare(
            "SELECT id, timestamp_ms, category, path, bytes_freed, mode, success
             FROM cleaner_audit ORDER BY timestamp_ms DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit as i64], |row| {
            let cat_str: String = row.get(2)?;
            let category = map_cleaner_audit_category(&cat_str);
            let id: i64 = row.get(0)?;
            let ts: i64 = row.get(1)?;
            let path: String = row.get(3)?;
            let freed: i64 = row.get(4)?;
            let mode: String = row.get(5)?;
            let success_int: i32 = row.get(6)?;

            Ok(luminex_platform::cleaner::CleanerAuditEntry {
                id,
                timestamp_ms: ts as u64,
                category,
                path,
                bytes_freed: freed as u64,
                mode,
                success: success_int == 1,
            })
        })?;

        let mut res = Vec::new();
        for r in rows {
            res.push(r?);
        }
        Ok(res)
    }

    pub fn record_telemetry_sample(
        &self,
        cpu_percent: f32,
        ram_percent: f32,
        gpu_percent: Option<f32>,
    ) -> AppResult<()> {
        let (tx, rx) = sync_channel(1);
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        self.write_tx
            .send(DbWriteTask::RecordTelemetrySample {
                timestamp_ms: now_ms,
                cpu_percent,
                ram_percent,
                gpu_percent,
                respond_to: tx,
            })
            .map_err(|e| AppError::Internal(format!("DB writer channel send failed: {}", e)))?;
        rx.recv()
            .map_err(|e| AppError::Internal(format!("DB writer response recv failed: {}", e)))?
    }

    pub fn get_network_trends(&self, days: u32) -> AppResult<Vec<NetworkTrendPoint>> {
        if self.db_path.to_string_lossy() == ":memory:" {
            return Ok(Vec::new());
        }
        let conn = Self::open_connection(&self.db_path)?;
        let limit = days.clamp(1, 365) as i64;
        let mut stmt = conn.prepare(
            "SELECT date, physical_in_bytes, physical_out_bytes, tunnel_in_bytes, tunnel_out_bytes
             FROM network_daily_usage
             ORDER BY date DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |row| {
            let date: String = row.get(0)?;
            let p_in: i64 = row.get(1)?;
            let p_out: i64 = row.get(2)?;
            let t_in: i64 = row.get(3)?;
            let t_out: i64 = row.get(4)?;
            Ok(NetworkTrendPoint {
                date,
                physical_rx: p_in as u64,
                physical_tx: p_out as u64,
                tunnel_rx: t_in as u64,
                tunnel_tx: t_out as u64,
            })
        })?;
        let mut list = Vec::new();
        for r in rows {
            list.push(r?);
        }
        list.reverse();
        Ok(list)
    }

    pub fn get_cleaner_trends(&self, days: u32) -> AppResult<Vec<CleanerTrendPoint>> {
        if self.db_path.to_string_lossy() == ":memory:" {
            return Ok(Vec::new());
        }
        let conn = Self::open_connection(&self.db_path)?;
        let limit = days.clamp(1, 365) as i64;
        let mut stmt = conn.prepare(
            "SELECT
                strftime('%Y-%m-%d', timestamp_ms / 1000, 'unixepoch') AS log_date,
                SUM(bytes_freed) AS total_freed,
                COUNT(id) AS run_count,
                category
             FROM cleaner_audit
             WHERE success = 1 AND mode != 'dry_run'
             GROUP BY log_date
             ORDER BY log_date DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |row| {
            let date: String = row.get(0)?;
            let freed: i64 = row.get(1)?;
            let count: i64 = row.get(2)?;
            let category: String = row.get(3)?;
            Ok(CleanerTrendPoint {
                date,
                bytes_freed: freed as u64,
                run_count: count as u32,
                top_category: cleaner_category_label(&category),
            })
        })?;
        let mut list = Vec::new();
        for r in rows {
            list.push(r?);
        }
        list.reverse();
        Ok(list)
    }

    pub fn get_system_trends(&self, limit: u32) -> AppResult<Vec<SystemTrendPoint>> {
        if self.db_path.to_string_lossy() == ":memory:" {
            return Ok(Vec::new());
        }
        let conn = Self::open_connection(&self.db_path)?;
        let count = limit.clamp(1, 1000) as i64;
        let mut stmt = conn.prepare(
            "SELECT timestamp_ms, cpu_percent, ram_percent, gpu_percent
             FROM telemetry_rollups
             ORDER BY timestamp_ms DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map([count], |row| {
            let ts: i64 = row.get(0)?;
            let cpu: f64 = row.get(1)?;
            let ram: f64 = row.get(2)?;
            let gpu: Option<f64> = row.get(3)?;
            Ok(SystemTrendPoint {
                timestamp_ms: ts as u64,
                cpu_percent: cpu as f32,
                ram_percent: ram as f32,
                gpu_percent: gpu.map(|value| value as f32),
            })
        })?;
        let mut list = Vec::new();
        for r in rows {
            list.push(r?);
        }
        list.reverse();
        Ok(list)
    }

    pub fn get_analytics_summary(&self) -> AppResult<AnalyticsSummary> {
        if self.db_path.to_string_lossy() == ":memory:" {
            return Ok(AnalyticsSummary {
                total_physical_bytes: 0,
                total_tunnel_bytes: 0,
                tunnel_overhead_ratio: 0.0,
                total_cleaned_bytes: 0,
                total_clean_runs: 0,
                avg_cpu_percent: 0.0,
                avg_ram_percent: 0.0,
                avg_gpu_percent: None,
                db_size_bytes: 0,
                total_network_days: 0,
            });
        }
        let conn = Self::open_connection(&self.db_path)?;

        let (phys_bytes, tun_bytes, net_days) = {
            let mut stmt = conn.prepare(
                "SELECT
                    COALESCE(SUM(physical_in_bytes + physical_out_bytes), 0),
                    COALESCE(SUM(tunnel_in_bytes + tunnel_out_bytes), 0),
                    COUNT(DISTINCT date)
                 FROM network_daily_usage",
            )?;
            stmt.query_row([], |row| {
                let p: i64 = row.get(0)?;
                let t: i64 = row.get(1)?;
                let days: i64 = row.get(2)?;
                Ok((p as u64, t as u64, days as u32))
            })?
        };

        let (cleaned_bytes, clean_runs) = {
            let mut stmt = conn.prepare(
                "SELECT
                    COALESCE(SUM(bytes_freed), 0),
                    COUNT(id)
                 FROM cleaner_audit
                 WHERE success = 1 AND mode != 'dry_run'",
            )?;
            stmt.query_row([], |row| {
                let freed: i64 = row.get(0)?;
                let runs: i64 = row.get(1)?;
                Ok((freed as u64, runs as u32))
            })?
        };

        let (avg_cpu, avg_ram, avg_gpu) = {
            let mut stmt = conn.prepare(
                "SELECT
                    COALESCE(AVG(cpu_percent), 0.0),
                    COALESCE(AVG(ram_percent), 0.0),
                    AVG(gpu_percent)
                 FROM telemetry_rollups",
            )?;
            stmt.query_row([], |row| {
                let c: f64 = row.get(0)?;
                let r: f64 = row.get(1)?;
                let g: Option<f64> = row.get(2)?;
                Ok((c as f32, r as f32, g.map(|value| value as f32)))
            })?
        };

        let db_size = std::fs::metadata(&self.db_path)
            .map(|m| m.len())
            .unwrap_or(0);
        let tunnel_overhead = calculate_tunnel_overhead_ratio(phys_bytes, tun_bytes);

        Ok(AnalyticsSummary {
            total_physical_bytes: phys_bytes,
            total_tunnel_bytes: tun_bytes,
            tunnel_overhead_ratio: tunnel_overhead,
            total_cleaned_bytes: cleaned_bytes,
            total_clean_runs: clean_runs,
            avg_cpu_percent: avg_cpu,
            avg_ram_percent: avg_ram,
            avg_gpu_percent: avg_gpu,
            db_size_bytes: db_size,
            total_network_days: net_days,
        })
    }

    pub fn prune_analytics(
        &self,
        network_days: u32,
        cleaner_days: u32,
        telemetry_days: u32,
    ) -> AppResult<PruneResult> {
        let (tx, rx) = sync_channel(1);
        self.write_tx
            .send(DbWriteTask::PruneAnalytics {
                network_days,
                cleaner_days,
                telemetry_days,
                respond_to: tx,
            })
            .map_err(|e| AppError::Internal(format!("DB writer channel send failed: {}", e)))?;
        rx.recv()
            .map_err(|e| AppError::Internal(format!("DB writer response recv failed: {}", e)))?
    }

    pub fn export_analytics_data(&self, format: &str) -> AppResult<String> {
        let summary = self.get_analytics_summary()?;
        let net_trends = self.get_network_trends(90)?;
        let cleaner_trends = self.get_cleaner_trends(90)?;
        let sys_trends = self.get_system_trends(100)?;

        if format == "csv" {
            let mut csv = String::new();
            csv.push_str("# LUMINEX OPTIMIZER ANALYTICS EXPORT\r\n");
            csv.push_str("# NETWORK DAILY TRENDS\r\n");
            csv.push_str(&format_network_trends_csv(&net_trends));
            csv.push_str("\r\n# CLEANER RECLAMATION TRENDS\r\n");
            csv.push_str(&format_cleaner_trends_csv(&cleaner_trends));
            Ok(csv)
        } else {
            format_export_json(&summary, &net_trends, &cleaner_trends, &sys_trends).map_err(|e| {
                AppError::Internal(format!("Failed to serialize analytics json: {}", e))
            })
        }
    }

    pub fn upsert_claude_key(&self, item: ClaudeKeyUpsert) -> AppResult<()> {
        let (tx, rx) = sync_channel(1);
        self.write_tx
            .send(DbWriteTask::UpsertClaudeKey {
                id: item.id,
                label: item.label,
                account_email: item.account_email,
                base_url: item.base_url,
                api_key: item.api_key,
                default_model: item.default_model,
                budget_usd: item.budget_usd,
                respond_to: tx,
            })
            .map_err(|e| AppError::Internal(format!("DB writer channel send failed: {}", e)))?;
        rx.recv()
            .map_err(|e| AppError::Internal(format!("DB writer response recv failed: {}", e)))?
    }

    pub fn delete_claude_key(&self, id: &str) -> AppResult<bool> {
        let (tx, rx) = sync_channel(1);
        self.write_tx
            .send(DbWriteTask::DeleteClaudeKey {
                id: id.to_string(),
                respond_to: tx,
            })
            .map_err(|e| AppError::Internal(format!("DB writer channel send failed: {}", e)))?;
        rx.recv()
            .map_err(|e| AppError::Internal(format!("DB writer response recv failed: {}", e)))?
    }

    pub fn update_claude_key_quota(
        &self,
        id: &str,
        spend_usd: Option<f64>,
        remaining_pct: Option<f64>,
        status: &str,
        checked_at_ms: u64,
    ) -> AppResult<()> {
        let (tx, rx) = sync_channel(1);
        self.write_tx
            .send(DbWriteTask::UpdateClaudeKeyQuota {
                id: id.to_string(),
                spend_usd,
                remaining_pct,
                status: status.to_string(),
                checked_at_ms,
                respond_to: tx,
            })
            .map_err(|e| AppError::Internal(format!("DB writer channel send failed: {}", e)))?;
        rx.recv()
            .map_err(|e| AppError::Internal(format!("DB writer response recv failed: {}", e)))?
    }

    pub fn set_active_claude_key(&self, id: &str) -> AppResult<()> {
        let (tx, rx) = sync_channel(1);
        self.write_tx
            .send(DbWriteTask::SetActiveClaudeKey {
                id: id.to_string(),
                respond_to: tx,
            })
            .map_err(|e| AppError::Internal(format!("DB writer channel send failed: {}", e)))?;
        rx.recv()
            .map_err(|e| AppError::Internal(format!("DB writer response recv failed: {}", e)))?
    }

    pub fn record_claude_switch_audit(
        &self,
        timestamp_ms: u64,
        key_id: &str,
        settings_path: &str,
        backup_path: Option<&str>,
        success: bool,
    ) -> AppResult<()> {
        let (tx, rx) = sync_channel(1);
        self.write_tx
            .send(DbWriteTask::RecordClaudeSwitchAudit {
                timestamp_ms,
                key_id: key_id.to_string(),
                settings_path: settings_path.to_string(),
                backup_path: backup_path.map(|s| s.to_string()),
                success,
                respond_to: tx,
            })
            .map_err(|e| AppError::Internal(format!("DB writer channel send failed: {}", e)))?;
        rx.recv()
            .map_err(|e| AppError::Internal(format!("DB writer response recv failed: {}", e)))?
    }

    pub fn list_vpn_servers(&self) -> AppResult<Vec<VpnServerRow>> {
        if self.db_path.to_string_lossy() == ":memory:" {
            let (tx, rx) = sync_channel(1);
            self.write_tx
                .send(DbWriteTask::ListVpnServers { respond_to: tx })
                .map_err(|e| AppError::Internal(format!("DB writer channel send failed: {}", e)))?;
            return rx.recv().map_err(|e| {
                AppError::Internal(format!("DB writer response recv failed: {}", e))
            })?;
        }
        let conn = Self::open_connection(&self.db_path)?;
        Self::read_vpn_server_rows(&conn)
    }

    pub fn get_vpn_server(&self, id: &str) -> AppResult<Option<VpnServerRow>> {
        Ok(self
            .list_vpn_servers()?
            .into_iter()
            .find(|server| server.id == id))
    }

    pub fn upsert_vpn_server(&self, row: VpnServerRow) -> AppResult<()> {
        let (tx, rx) = sync_channel(1);
        self.write_tx
            .send(DbWriteTask::UpsertVpnServer {
                row,
                respond_to: tx,
            })
            .map_err(|e| AppError::Internal(format!("DB writer channel send failed: {}", e)))?;
        rx.recv()
            .map_err(|e| AppError::Internal(format!("DB writer response recv failed: {}", e)))?
    }

    pub fn update_vpn_server_probe(
        &self,
        id: &str,
        used_gb: Option<f64>,
        checked_at_ms: u64,
        error: Option<&str>,
    ) -> AppResult<()> {
        let (tx, rx) = sync_channel(1);
        self.write_tx
            .send(DbWriteTask::UpdateVpnServerProbe {
                id: id.to_string(),
                used_gb,
                checked_at_ms,
                error: error.map(str::to_string),
                respond_to: tx,
            })
            .map_err(|e| AppError::Internal(format!("DB writer channel send failed: {}", e)))?;
        rx.recv()
            .map_err(|e| AppError::Internal(format!("DB writer response recv failed: {}", e)))?
    }

    fn read_vpn_server_rows(conn: &Connection) -> AppResult<Vec<VpnServerRow>> {
        let mut stmt = conn.prepare(
            "SELECT id, label, host, port, ssh_user, monthly_cap_gb,
                    last_used_gb, last_checked_ms, last_error
             FROM vpn_servers ORDER BY id",
        )?;
        let rows = stmt.query_map([], |row| {
            let port_value: i64 = row.get(3)?;
            let port = u16::try_from(port_value).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    3,
                    rusqlite::types::Type::Integer,
                    Box::new(error),
                )
            })?;
            let checked: Option<i64> = row.get(7)?;
            Ok(VpnServerRow {
                id: row.get(0)?,
                label: row.get(1)?,
                host: row.get(2)?,
                port,
                ssh_user: row.get(4)?,
                monthly_cap_gb: row.get(5)?,
                last_used_gb: row.get(6)?,
                last_checked_ms: checked.map(|value| value.max(0) as u64),
                last_error: row.get(8)?,
            })
        })?;
        let mut servers = Vec::new();
        for row in rows {
            servers.push(row?);
        }
        Ok(servers)
    }

    fn write_vpn_server(conn: &Connection, row: VpnServerRow) -> AppResult<()> {
        conn.execute(
            "INSERT INTO vpn_servers (id, label, host, port, ssh_user, monthly_cap_gb)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
                label = excluded.label,
                host = excluded.host,
                port = excluded.port,
                ssh_user = excluded.ssh_user,
                monthly_cap_gb = excluded.monthly_cap_gb,
                last_used_gb = CASE
                    WHEN vpn_servers.host != excluded.host
                      OR vpn_servers.port != excluded.port
                      OR vpn_servers.ssh_user != excluded.ssh_user
                    THEN NULL ELSE vpn_servers.last_used_gb END,
                last_checked_ms = CASE
                    WHEN vpn_servers.host != excluded.host
                      OR vpn_servers.port != excluded.port
                      OR vpn_servers.ssh_user != excluded.ssh_user
                    THEN NULL ELSE vpn_servers.last_checked_ms END,
                last_error = CASE
                    WHEN vpn_servers.host != excluded.host
                      OR vpn_servers.port != excluded.port
                      OR vpn_servers.ssh_user != excluded.ssh_user
                    THEN NULL ELSE vpn_servers.last_error END",
            rusqlite::params![
                row.id,
                row.label,
                row.host,
                i64::from(row.port),
                row.ssh_user,
                row.monthly_cap_gb,
            ],
        )?;
        Ok(())
    }

    fn write_vpn_server_probe(
        conn: &Connection,
        id: &str,
        used_gb: Option<f64>,
        checked_at_ms: u64,
        error: Option<String>,
    ) -> AppResult<()> {
        let checked_at = i64::try_from(checked_at_ms)
            .map_err(|_| AppError::Validation("Probe timestamp is out of range".to_string()))?;
        conn.execute(
            "UPDATE vpn_servers
             SET last_used_gb = COALESCE(?2, last_used_gb),
                 last_checked_ms = ?3,
                 last_error = ?4
             WHERE id = ?1",
            rusqlite::params![id, used_gb, checked_at, error],
        )?;
        Ok(())
    }

    pub fn list_claude_keys(&self) -> AppResult<Vec<ClaudeKeyRow>> {
        if self.db_path.to_string_lossy() == ":memory:" {
            return Ok(Vec::new());
        }
        let conn = Self::open_connection(&self.db_path)?;
        let mut stmt = conn.prepare(
            "SELECT id, label, account_email, base_url, api_key, default_model,
                    budget_usd, last_spend_usd, last_remaining_pct, last_status,
                    last_checked_ms, is_active, created_at, updated_at
             FROM claude_api_keys
             ORDER BY is_active DESC, created_at ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let last_checked: Option<i64> = row.get(10)?;
            let is_active_int: i64 = row.get(11)?;
            let created_at: i64 = row.get(12)?;
            let updated_at: i64 = row.get(13)?;
            Ok(ClaudeKeyRow {
                id: row.get(0)?,
                label: row.get(1)?,
                account_email: row.get(2)?,
                base_url: row.get(3)?,
                api_key: row.get(4)?,
                default_model: row.get(5)?,
                budget_usd: row.get(6)?,
                last_spend_usd: row.get(7)?,
                last_remaining_pct: row.get(8)?,
                last_status: row.get(9)?,
                last_checked_ms: last_checked.map(|v| v.max(0) as u64),
                is_active: is_active_int != 0,
                created_at: created_at.max(0) as u64,
                updated_at: updated_at.max(0) as u64,
            })
        })?;
        let mut results = Vec::new();
        for item in rows {
            let mut row = item?;
            row.api_key = unprotect_secret(&row.api_key)?;
            results.push(row);
        }
        Ok(results)
    }

    pub fn get_claude_key(&self, id: &str) -> AppResult<Option<ClaudeKeyRow>> {
        if self.db_path.to_string_lossy() == ":memory:" {
            return Ok(None);
        }
        let conn = Self::open_connection(&self.db_path)?;
        let mut stmt = conn.prepare(
            "SELECT id, label, account_email, base_url, api_key, default_model,
                    budget_usd, last_spend_usd, last_remaining_pct, last_status,
                    last_checked_ms, is_active, created_at, updated_at
             FROM claude_api_keys
             WHERE id = ?1",
        )?;
        let mut rows = stmt.query(rusqlite::params![id])?;
        if let Some(row) = rows.next()? {
            let last_checked: Option<i64> = row.get(10)?;
            let is_active_int: i64 = row.get(11)?;
            let created_at: i64 = row.get(12)?;
            let updated_at: i64 = row.get(13)?;
            let stored_key: String = row.get(4)?;
            Ok(Some(ClaudeKeyRow {
                id: row.get(0)?,
                label: row.get(1)?,
                account_email: row.get(2)?,
                base_url: row.get(3)?,
                api_key: unprotect_secret(&stored_key)?,
                default_model: row.get(5)?,
                budget_usd: row.get(6)?,
                last_spend_usd: row.get(7)?,
                last_remaining_pct: row.get(8)?,
                last_status: row.get(9)?,
                last_checked_ms: last_checked.map(|v| v.max(0) as u64),
                is_active: is_active_int != 0,
                created_at: created_at.max(0) as u64,
                updated_at: updated_at.max(0) as u64,
            }))
        } else {
            Ok(None)
        }
    }

    /// Stores (or with `None` deletes) a named AI Studio secret such as the Gemini key.
    pub fn set_ai_studio_secret(&self, name: &str, value: Option<&str>) -> AppResult<()> {
        let (tx, rx) = sync_channel(1);
        self.write_tx
            .send(DbWriteTask::SetAiStudioSecret {
                name: name.to_string(),
                value: value.map(|v| v.to_string()),
                respond_to: tx,
            })
            .map_err(|e| AppError::Internal(format!("DB writer channel send failed: {}", e)))?;
        rx.recv()
            .map_err(|e| AppError::Internal(format!("DB writer response recv failed: {}", e)))?
    }

    pub fn get_ai_studio_secret(&self, name: &str) -> AppResult<Option<String>> {
        if self.db_path.to_string_lossy() == ":memory:" {
            return Ok(None);
        }
        let conn = Self::open_connection(&self.db_path)?;
        let mut stmt = conn.prepare("SELECT value FROM ai_studio_secrets WHERE name = ?1")?;
        let mut rows = stmt.query(rusqlite::params![name])?;
        match rows.next()? {
            Some(row) => {
                let stored: String = row.get(0)?;
                Ok(Some(unprotect_secret(&stored)?))
            }
            None => Ok(None),
        }
    }

    pub fn insert_ai_studio_post(
        &self,
        created_at_ms: u64,
        language: &str,
        platform: &str,
        content_json: &str,
    ) -> AppResult<i64> {
        let (tx, rx) = sync_channel(1);
        self.write_tx
            .send(DbWriteTask::InsertAiStudioPost {
                created_at_ms,
                language: language.to_string(),
                platform: platform.to_string(),
                content_json: content_json.to_string(),
                respond_to: tx,
            })
            .map_err(|e| AppError::Internal(format!("DB writer channel send failed: {}", e)))?;
        rx.recv()
            .map_err(|e| AppError::Internal(format!("DB writer response recv failed: {}", e)))?
    }

    pub fn list_ai_studio_posts(&self, limit: u32) -> AppResult<Vec<AiStudioPostRow>> {
        if self.db_path.to_string_lossy() == ":memory:" {
            return Ok(Vec::new());
        }
        let conn = Self::open_connection(&self.db_path)?;
        let mut stmt = conn.prepare(
            "SELECT id, created_at_ms, language, platform, content_json
             FROM ai_studio_posts
             ORDER BY id DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(rusqlite::params![limit], |row| {
            let created: i64 = row.get(1)?;
            Ok(AiStudioPostRow {
                id: row.get(0)?,
                created_at_ms: u64::try_from(created).unwrap_or(0),
                language: row.get(2)?,
                platform: row.get(3)?,
                content_json: row.get(4)?,
            })
        })?;
        let mut results = Vec::new();
        for item in rows {
            results.push(item?);
        }
        Ok(results)
    }

    /// The Claude profile flagged active in `claude_api_keys` (the key AI Studio reuses).
    pub fn get_active_claude_key(&self) -> AppResult<Option<ClaudeKeyRow>> {
        Ok(self
            .list_claude_keys()?
            .into_iter()
            .find(|row| row.is_active))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cleaner_audit_storage() -> AppResult<()> {
        let db_path = std::env::temp_dir().join(format!(
            "luminex_cleaner_test_{}.db",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let db = AppDb::new(&db_path)?;

        db.record_cleaner_audit("SystemJunk", "C:\\Temp\\foo.tmp", 1024, "dry_run", true)?;

        let history = db.get_cleaner_audit_history(10)?;

        assert_eq!(history.len(), 1);
        if let Some(entry) = history.first() {
            assert_eq!(
                entry.category,
                luminex_platform::cleaner::CleanCategory::SystemJunk
            );
            assert_eq!(entry.path, "C:\\Temp\\foo.tmp");
            assert_eq!(entry.bytes_freed, 1024);
            assert_eq!(entry.mode, "dry_run");
            assert!(entry.success);
        }

        let _ = std::fs::remove_file(&db_path);
        Ok(())
    }

    #[test]
    fn vpn_server_migration_starts_empty_and_keeps_user_editable() -> AppResult<()> {
        let db = AppDb::new_in_memory()?;
        assert!(
            db.list_vpn_servers()?.is_empty(),
            "fresh DB must not seed personal server IPs (A-31)"
        );

        db.upsert_vpn_server(VpnServerRow {
            id: "vpn-1".to_string(),
            label: "Test VPN".to_string(),
            host: "203.0.113.10".to_string(),
            port: 22,
            ssh_user: "vpnuser".to_string(),
            monthly_cap_gb: 95.0,
            last_used_gb: None,
            last_checked_ms: None,
            last_error: None,
        })?;

        let servers = db.list_vpn_servers()?;
        assert_eq!(servers.len(), 1);
        let first = servers
            .first()
            .ok_or_else(|| AppError::Internal("Inserted VPN row missing".to_string()))?;
        assert_eq!(first.host, "203.0.113.10");
        assert_eq!(first.port, 22);
        assert_eq!(first.monthly_cap_gb, 95.0);
        Ok(())
    }

    #[test]
    fn set_active_claude_key_rolls_back_on_missing_id() -> AppResult<()> {
        let db_path = std::env::temp_dir().join(format!(
            "luminex_active_key_tx_{}.db",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let db = AppDb::new(&db_path)?;
        db.upsert_claude_key(ClaudeKeyUpsert {
            id: "k1".to_string(),
            label: "Key 1".to_string(),
            account_email: "dev@example.com".to_string(),
            base_url: "https://api.anthropic.com".to_string(),
            api_key: "sk-ant-test-11111111".to_string(),
            default_model: "claude-haiku-5-5".to_string(),
            budget_usd: 0.5,
        })?;
        db.set_active_claude_key("k1")?;
        assert_eq!(
            db.get_active_claude_key()?.map(|k| k.id),
            Some("k1".to_string())
        );

        // Attempting to activate a non-existent id must roll back and leave k1 active (A-27).
        assert!(db.set_active_claude_key("does-not-exist").is_err());
        assert_eq!(
            db.get_active_claude_key()?.map(|k| k.id),
            Some("k1".to_string())
        );
        let _ = std::fs::remove_file(&db_path);
        Ok(())
    }

    #[test]
    fn test_analytics_trends_and_prune() -> AppResult<()> {
        let db_path = std::env::temp_dir().join(format!(
            "luminex_analytics_test_{}.db",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let db = AppDb::new(&db_path)?;

        // Record network usage
        db.record_network_daily("2026-10-01", 1000, 500, 800, 400)?;
        db.record_network_daily("2026-10-02", 2000, 1000, 1600, 800)?;

        // Record cleaner audit
        db.record_cleaner_audit("DevCaches", "C:\\Dev\\target", 2048, "execute", true)?;

        // Record telemetry sample
        db.record_telemetry_sample(25.0, 60.0, Some(15.0))?;
        db.record_telemetry_sample(35.0, 70.0, None)?;

        let net_trends = db.get_network_trends(7)?;
        assert_eq!(net_trends.len(), 2);

        let clean_trends = db.get_cleaner_trends(7)?;
        assert_eq!(clean_trends.len(), 1);

        let sys_trends = db.get_system_trends(10)?;
        assert_eq!(sys_trends.len(), 2);
        assert_eq!(
            sys_trends.first().map(|point| point.gpu_percent),
            Some(Some(15.0))
        );
        assert_eq!(sys_trends.get(1).map(|point| point.gpu_percent), Some(None));

        let summary = db.get_analytics_summary()?;
        assert_eq!(summary.total_physical_bytes, 4500);
        assert_eq!(summary.total_tunnel_bytes, 3600);
        assert_eq!(summary.total_cleaned_bytes, 2048);
        assert_eq!(summary.avg_gpu_percent, Some(15.0));

        db.record_telemetry_sample(45.0, 80.0, None)?;
        let summary_after = db.get_analytics_summary()?;
        assert_eq!(summary_after.avg_gpu_percent, Some(15.0));

        let csv_export = db.export_analytics_data("csv")?;
        assert!(csv_export.contains("2026-10-01,1000,500,800,400"));

        let json_export = db.export_analytics_data("json")?;
        assert!(json_export.contains("\"total_physical_bytes\": 4500"));

        // Test pruning
        let prune_res = db.prune_analytics(365, 365, 365)?;
        assert_eq!(prune_res.network_rows_deleted, 0);

        let _ = std::fs::remove_file(&db_path);
        Ok(())
    }

    #[test]
    fn test_dry_run_excluded_and_dev_artifact_category_mapped() -> AppResult<()> {
        let db_path = std::env::temp_dir().join(format!(
            "luminex_cleaner_dryrun_test_{}.db",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let db = AppDb::new(&db_path)?;

        db.record_cleaner_audit(
            "DevArtifact:NodeModules",
            "E:\\Projects\\app\\node_modules",
            4096,
            "permanent",
            true,
        )?;
        db.record_cleaner_audit("SystemJunk", "C:\\Temp\\preview.tmp", 9999, "dry_run", true)?;

        let summary = db.get_analytics_summary()?;
        assert_eq!(summary.total_cleaned_bytes, 4096);
        assert_eq!(summary.total_clean_runs, 1);

        let trends = db.get_cleaner_trends(7)?;
        assert_eq!(trends.len(), 1);
        if let Some(trend) = trends.first() {
            assert_eq!(trend.bytes_freed, 4096);
            assert_eq!(trend.top_category, "DevCaches");
        }

        let history = db.get_cleaner_audit_history(10)?;
        let dev_entry = history
            .iter()
            .find(|entry| entry.path.contains("node_modules"))
            .ok_or_else(|| AppError::Internal("missing dev artifact audit entry".to_string()))?;
        assert_eq!(
            dev_entry.category,
            luminex_platform::cleaner::CleanCategory::DevCaches
        );

        let dry_run_entry = history
            .iter()
            .find(|entry| entry.mode == "dry_run")
            .ok_or_else(|| AppError::Internal("missing dry_run audit entry".to_string()))?;
        assert_eq!(dry_run_entry.bytes_freed, 9999);

        let _ = std::fs::remove_file(&db_path);
        Ok(())
    }

    #[test]
    fn test_secrets_are_encrypted_at_rest_and_legacy_plaintext_still_reads() -> AppResult<()> {
        let db_path = std::env::temp_dir().join(format!(
            "luminex_secrets_test_{}.db",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let db = AppDb::new(&db_path)?;
        db.upsert_claude_key(ClaudeKeyUpsert {
            id: "k1".to_string(),
            label: "Key 1".to_string(),
            account_email: "dev@example.com".to_string(),
            base_url: "https://api.ai.kodekloud.com".to_string(),
            api_key: "sk-ant-db-secret-1234".to_string(),
            default_model: "claude-haiku-5-5".to_string(),
            budget_usd: 0.5,
        })?;
        db.set_ai_studio_secret("gemini", Some("AIza-secret-db-5678"))?;

        let conn = Connection::open(&db_path)?;
        let stored_key: String = conn.query_row(
            "SELECT api_key FROM claude_api_keys WHERE id = 'k1'",
            [],
            |row| row.get(0),
        )?;
        let stored_gemini: String = conn.query_row(
            "SELECT value FROM ai_studio_secrets WHERE name = 'gemini'",
            [],
            |row| row.get(0),
        )?;
        assert!(stored_key.starts_with("dpapi:v1:"));
        assert!(!stored_key.contains("sk-ant-db-secret-1234"));
        assert!(stored_gemini.starts_with("dpapi:v1:"));
        assert!(!stored_gemini.contains("AIza-secret-db-5678"));

        let row = db
            .get_claude_key("k1")?
            .ok_or_else(|| AppError::Internal("missing claude key".to_string()))?;
        assert_eq!(row.api_key, "sk-ant-db-secret-1234");
        assert_eq!(
            db.list_claude_keys()?
                .first()
                .map(|entry| entry.api_key.as_str()),
            Some("sk-ant-db-secret-1234")
        );
        assert_eq!(
            db.get_ai_studio_secret("gemini")?,
            Some("AIza-secret-db-5678".to_string())
        );

        // Legacy plaintext rows keep working until re-saved.
        conn.execute(
            "UPDATE claude_api_keys SET api_key = ?1 WHERE id = 'k1'",
            rusqlite::params!["legacy-plain-key"],
        )?;
        conn.execute(
            "UPDATE ai_studio_secrets SET value = ?1 WHERE name = 'gemini'",
            rusqlite::params!["legacy-gemini"],
        )?;
        assert_eq!(
            db.get_claude_key("k1")?.map(|entry| entry.api_key),
            Some("legacy-plain-key".to_string())
        );
        assert_eq!(
            db.get_ai_studio_secret("gemini")?,
            Some("legacy-gemini".to_string())
        );

        drop(conn);
        drop(db);
        let _ = std::fs::remove_file(&db_path);
        Ok(())
    }
}
