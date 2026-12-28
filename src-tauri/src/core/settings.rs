use crate::core::error::{AppError, AppResult};
use crate::storage::db::AppDb;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Serialize, Deserialize, Debug, Clone, TS)]
#[ts(export, export_to = "../../src/bindings/AppSettings.ts")]
pub struct AppSettings {
    pub theme: String,
    pub start_in_tray: bool,
    pub enable_telemetry: bool,
    pub enable_network_radar: bool,
    pub enable_port_hunter: bool,
    pub enable_cleaner: bool,
    pub enable_dev_toolkit: bool,
    pub enable_analytics: bool,
    pub enable_partitioner: bool,
    pub enable_ai_hub: bool,
    pub enable_ai_studio: bool,
    pub enable_daily_hub: bool,
    pub enable_dummy_test: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "luminex-emerald".to_string(),
            start_in_tray: false,
            enable_telemetry: true,
            enable_network_radar: true,
            enable_port_hunter: true,
            enable_cleaner: true,
            enable_dev_toolkit: true,
            enable_analytics: true,
            enable_partitioner: false, // Explicitly gated default OFF
            enable_ai_hub: true,
            enable_ai_studio: true,
            enable_daily_hub: true,
            enable_dummy_test: true,
        }
    }
}

impl AppSettings {
    /// Fail-safe settings with all background and destructive modules turned off.
    /// Used when persisted settings cannot be read from SQLite (A-26).
    pub fn all_disabled() -> Self {
        Self {
            theme: "luminex-emerald".to_string(),
            start_in_tray: false,
            enable_telemetry: false,
            enable_network_radar: false,
            enable_port_hunter: false,
            enable_cleaner: false,
            enable_dev_toolkit: false,
            enable_analytics: false,
            enable_partitioner: false,
            enable_ai_hub: false,
            enable_ai_studio: false,
            enable_daily_hub: false,
            enable_dummy_test: false,
        }
    }
}

#[derive(Clone)]
pub struct SettingsRepository {
    db: AppDb,
}

impl SettingsRepository {
    pub fn new(db: AppDb) -> Self {
        Self { db }
    }

    pub fn load(&self) -> AppResult<AppSettings> {
        let mut settings = AppSettings::default();

        if let Some(theme) = self.db.get_setting("theme")? {
            if theme == "luminex-emerald" || theme == "luminex-orange" {
                settings.theme = theme;
            }
        }
        if let Some(val) = self.db.get_setting("start_in_tray")? {
            settings.start_in_tray = val == "true";
        }
        if let Some(val) = self.db.get_setting("enable_telemetry")? {
            settings.enable_telemetry = val == "true";
        }
        if let Some(val) = self.db.get_setting("enable_network_radar")? {
            settings.enable_network_radar = val == "true";
        }
        if let Some(val) = self.db.get_setting("enable_port_hunter")? {
            settings.enable_port_hunter = val == "true";
        }
        if let Some(val) = self.db.get_setting("enable_cleaner")? {
            settings.enable_cleaner = val == "true";
        }
        if let Some(val) = self.db.get_setting("enable_dev_toolkit")? {
            settings.enable_dev_toolkit = val == "true";
        }
        if let Some(val) = self.db.get_setting("enable_analytics")? {
            settings.enable_analytics = val == "true";
        }
        if let Some(val) = self.db.get_setting("enable_partitioner")? {
            settings.enable_partitioner = val == "true";
        }
        if let Some(val) = self.db.get_setting("enable_ai_hub")? {
            settings.enable_ai_hub = val == "true";
        }
        if let Some(val) = self.db.get_setting("enable_ai_studio")? {
            settings.enable_ai_studio = val == "true";
        }
        if let Some(val) = self.db.get_setting("enable_daily_hub")? {
            settings.enable_daily_hub = val == "true";
        }
        if let Some(val) = self.db.get_setting("enable_dummy_test")? {
            settings.enable_dummy_test = val == "true";
        }

        Ok(settings)
    }

    /// Loads persisted settings or falls back to `AppSettings::all_disabled()` if the database
    /// cannot be read, preventing optional/destructive modules from starting unexpectedly (A-26).
    pub fn load_or_fail_safe(&self) -> AppSettings {
        match self.load() {
            Ok(settings) => settings,
            Err(e) => {
                tracing::error!(
                    "Failed to read settings from database; defaulting all modules OFF: {}",
                    e
                );
                AppSettings::all_disabled()
            }
        }
    }

    pub fn update(&self, key: &str, value: &str) -> AppResult<()> {
        // Validate key
        match key {
            "theme" => {
                if value != "luminex-emerald" && value != "luminex-orange" {
                    return Err(AppError::Validation(format!(
                        "Invalid theme name: {}",
                        value
                    )));
                }
            }
            "start_in_tray"
            | "enable_telemetry"
            | "enable_network_radar"
            | "enable_port_hunter"
            | "enable_cleaner"
            | "enable_dev_toolkit"
            | "enable_analytics"
            | "enable_partitioner"
            | "enable_ai_hub"
            | "enable_ai_studio"
            | "enable_daily_hub"
            | "enable_dummy_test" => {
                if value != "true" && value != "false" {
                    return Err(AppError::Validation(format!(
                        "Boolean string expected for {}: {}",
                        key, value
                    )));
                }
            }
            _ => {
                return Err(AppError::Validation(format!(
                    "Unknown settings key: {}",
                    key
                )));
            }
        }

        self.db.set_setting(key, value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn all_disabled_turns_every_module_off() {
        let disabled = AppSettings::all_disabled();
        assert!(!disabled.enable_telemetry);
        assert!(!disabled.enable_network_radar);
        assert!(!disabled.enable_port_hunter);
        assert!(!disabled.enable_cleaner);
        assert!(!disabled.enable_dev_toolkit);
        assert!(!disabled.enable_analytics);
        assert!(!disabled.enable_partitioner);
        assert!(!disabled.enable_ai_hub);
        assert!(!disabled.enable_ai_studio);
        assert!(!disabled.enable_daily_hub);
        assert!(!disabled.enable_dummy_test);
    }

    #[test]
    fn unreadable_settings_db_fails_safe_with_modules_disabled() -> AppResult<()> {
        let db_path = std::env::temp_dir().join(format!(
            "luminex_settings_unreadable_{}.db",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let db = AppDb::new(&db_path)?;
        let repo = SettingsRepository::new(db);

        // Corrupt/remove the DB file so read connections fail to find app_settings.
        let _ = std::fs::remove_file(&db_path);
        std::fs::write(&db_path, b"not a valid sqlite database")?;

        assert!(repo.load().is_err(), "load() must propagate DB read error");
        let safe = repo.load_or_fail_safe();
        assert!(!safe.enable_cleaner);
        assert!(!safe.enable_port_hunter);
        assert!(!safe.enable_telemetry);

        let _ = std::fs::remove_file(&db_path);
        Ok(())
    }
}
