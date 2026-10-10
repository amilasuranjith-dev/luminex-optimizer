#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod core;
mod ipc;
mod modules;
mod storage;

use crate::core::settings::SettingsRepository;
use crate::core::supervisor::ModuleSupervisor;
use crate::modules::dummy_test::DummyTestModule;
use crate::storage::db::AppDb;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

pub struct AppState {
    pub db: AppDb,
    pub settings: SettingsRepository,
    pub supervisor: ModuleSupervisor,
    pub dummy_module: Arc<DummyTestModule>,
}

fn create_or_show_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    } else {
        let _ = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
            .title("Luminex Optimizer")
            .inner_size(1100.0, 750.0)
            .min_inner_size(900.0, 600.0)
            .resizable(true)
            .build();
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter("luminex=info,warn")
        .init();

    let data_dir = dirs_fallback();
    let db_path = data_dir.join("luminex.db");

    let db = match AppDb::new(&db_path) {
        Ok(d) => d,
        Err(e) => {
            tracing::error!("Failed to initialize DB at {:?}: {}", db_path, e);
            match AppDb::new_in_memory() {
                Ok(mem) => mem,
                Err(err) => {
                    tracing::error!("Memory fallback DB also failed: {}", err);
                    return;
                }
            }
        }
    };

    let settings = SettingsRepository::new(db.clone());
    let supervisor = ModuleSupervisor::new(db.clone());
    let dummy_module = Arc::new(DummyTestModule::new());

    let state = AppState {
        db,
        settings,
        supervisor,
        dummy_module,
    };

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            create_or_show_window(app);
        }))
        .manage(state)
        .setup(|app| {
            // Setup system tray
            let show_i = match MenuItem::with_id(app, "show", "Show Window", true, None::<&str>) {
                Ok(item) => item,
                Err(e) => {
                    tracing::error!("Failed to create menu item: {}", e);
                    return Ok(());
                }
            };
            let quit_i = match MenuItem::with_id(app, "quit", "Exit", true, None::<&str>) {
                Ok(item) => item,
                Err(e) => {
                    tracing::error!("Failed to create menu item: {}", e);
                    return Ok(());
                }
            };

            let menu = match Menu::with_items(app, &[&show_i, &quit_i]) {
                Ok(m) => m,
                Err(e) => {
                    tracing::error!("Failed to create tray menu: {}", e);
                    return Ok(());
                }
            };

            let _tray = TrayIconBuilder::new()
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        create_or_show_window(app);
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { .. } = event {
                        let app = tray.app_handle();
                        create_or_show_window(app);
                    }
                })
                .build(app);

            // Register dummy module in supervisor
            let app_state = app.state::<AppState>();
            let supervisor = app_state.supervisor.clone();
            let dummy = app_state.dummy_module.clone();

            tauri::async_runtime::spawn(async move {
                supervisor.register(Box::new(DummyTestAdapter(dummy))).await;
            });

            // Listen to window close request to destroy window instead of hiding
            if let Some(window) = app.get_webview_window("main") {
                let win_clone = window.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = win_clone.destroy();
                    }
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ipc::get_settings,
            ipc::update_setting,
            ipc::get_modules_health,
            ipc::trigger_fault_injection,
            ipc::get_memory_baseline,
        ]);

    builder
        .run(tauri::generate_context!())
        .map_err(|e| tracing::error!("Error running app: {}", e))
        .ok();
}

fn dirs_fallback() -> std::path::PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        std::path::PathBuf::from(appdata).join("LuminexOptimizer")
    } else {
        std::path::PathBuf::from(".").join(".luminex_data")
    }
}

// Adapter wrapper for dummy module
struct DummyTestAdapter(Arc<DummyTestModule>);

#[async_trait::async_trait]
impl crate::core::module::LuminexModule for DummyTestAdapter {
    fn id(&self) -> &'static str {
        "dummy_test"
    }
    fn setting_key(&self) -> &'static str {
        "enable_dummy_test"
    }
    async fn start(
        &self,
        ctx: crate::core::module::ModuleContext,
    ) -> crate::core::error::AppResult<()> {
        self.0.start(ctx).await
    }
    async fn stop(&self) -> crate::core::error::AppResult<()> {
        self.0.stop().await
    }
    fn health(&self) -> crate::core::module::ModuleHealth {
        self.0.health()
    }
}
