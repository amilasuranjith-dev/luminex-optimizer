use crate::core::error::{AppError, AppResult};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::thread;

pub enum DbWriteTask {
    SetSetting {
        key: String,
        value: String,
        respond_to: SyncSender<AppResult<()>>,
    },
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

        let _ = user_version;
        Ok(())
    }

    fn writer_worker(path: PathBuf, rx: Receiver<DbWriteTask>) {
        let conn = match Self::open_connection(&path) {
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
            }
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
}
