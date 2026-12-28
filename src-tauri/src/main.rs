#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::todo,
    clippy::unimplemented,
    clippy::dbg_macro
)]

mod core;
mod ipc;
mod modules;
mod storage;

use crate::core::settings::SettingsRepository;
use crate::core::supervisor::ModuleSupervisor;
use crate::modules::ai_hub::AiHubModule;
use crate::modules::ai_studio::AiStudioModule;
use crate::modules::analytics::AnalyticsModule;
use crate::modules::cleaner::CleanerModule;
use crate::modules::daily_hub::DailyHubModule;
use crate::modules::dev_toolkit::DevToolkitModule;
#[cfg(debug_assertions)]
use crate::modules::dummy_test::DummyTestModule;
use crate::modules::network_radar::NetworkRadarModule;
use crate::modules::partition::PartitionModule;
use crate::modules::port_hunter::PortHunterModule;
use crate::modules::telemetry::TelemetryModule;
use crate::storage::db::AppDb;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

pub struct AppState {
    pub db: AppDb,
    pub settings: SettingsRepository,
    pub supervisor: ModuleSupervisor,
    #[cfg(debug_assertions)]
    pub dummy_module: Arc<DummyTestModule>,
    pub telemetry_module: Arc<TelemetryModule>,
    pub network_module: Arc<NetworkRadarModule>,
    pub port_hunter_module: Arc<PortHunterModule>,
    pub cleaner_module: Arc<CleanerModule>,
    pub dev_toolkit_module: Arc<DevToolkitModule>,
    pub analytics_module: Arc<AnalyticsModule>,
    pub partition_module: Arc<PartitionModule>,
    pub ai_hub_module: Arc<AiHubModule>,
    pub ai_studio_module: Arc<AiStudioModule>,
    pub daily_hub_module: Arc<DailyHubModule>,
}

fn attach_window_handlers(window: &tauri::WebviewWindow, telemetry_module: Arc<TelemetryModule>) {
    let win_clone = window.clone();
    window.on_window_event(move |event| match event {
        tauri::WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            let _ = telemetry_module.set_visibility(false);
            let _ = win_clone.destroy();
        }
        tauri::WindowEvent::Focused(focused) => {
            let _ = telemetry_module.set_visibility(*focused);
        }
        _ => {}
    });
}

fn create_or_show_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    } else {
        let telemetry_module = app.state::<AppState>().telemetry_module.clone();
        if let Ok(window) =
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Luminex Optimizer")
                .inner_size(1100.0, 750.0)
                .min_inner_size(900.0, 600.0)
                .decorations(false)
                .resizable(true)
                .build()
        {
            attach_window_handlers(&window, telemetry_module);
            let _ = window.show();
            let _ = window.set_focus();
        }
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
    #[cfg(debug_assertions)]
    let dummy_module = Arc::new(DummyTestModule::new());
    let telemetry_module = Arc::new(TelemetryModule::new());
    let network_module = Arc::new(NetworkRadarModule::new());
    let port_hunter_module = Arc::new(PortHunterModule::new());
    let cleaner_module = Arc::new(CleanerModule::new(Arc::new(db.clone())));
    let dev_toolkit_module = Arc::new(DevToolkitModule::new(Arc::new(db.clone())));
    let analytics_module = Arc::new(AnalyticsModule::new(
        Arc::new(db.clone()),
        telemetry_module.clone(),
    ));
    let partition_module = Arc::new(PartitionModule::new());
    let ai_hub_module = Arc::new(AiHubModule::new(Arc::new(db.clone())));
    let ai_studio_module = Arc::new(AiStudioModule::new(Arc::new(db.clone())));
    let daily_hub_module = Arc::new(DailyHubModule::new(Arc::new(db.clone())));

    let state = AppState {
        db,
        settings,
        supervisor,
        #[cfg(debug_assertions)]
        dummy_module,
        telemetry_module,
        network_module,
        port_hunter_module,
        cleaner_module,
        dev_toolkit_module,
        analytics_module,
        partition_module,
        ai_hub_module,
        ai_studio_module,
        daily_hub_module,
    };

    let exiting = Arc::new(AtomicBool::new(false));
    let exiting_for_setup = exiting.clone();

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            create_or_show_window(app);
        }))
        .manage(state)
        .setup(move |app| {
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

            let mut tray_builder = TrayIconBuilder::new();
            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            let exiting_for_tray = exiting_for_setup.clone();
            let _tray = tray_builder
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "show" => {
                        create_or_show_window(app);
                    }
                    "quit" => {
                        exiting_for_tray.store(true, Ordering::SeqCst);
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

            // Register modules in supervisor
            let app_state = app.state::<AppState>();
            let supervisor = app_state.supervisor.clone();
            #[cfg(debug_assertions)]
            let dummy = app_state.dummy_module.clone();
            let telemetry = app_state.telemetry_module.clone();
            let network = app_state.network_module.clone();
            let port_hunter = app_state.port_hunter_module.clone();
            let cleaner = app_state.cleaner_module.clone();
            let dev_toolkit = app_state.dev_toolkit_module.clone();
            let analytics = app_state.analytics_module.clone();
            let partition = app_state.partition_module.clone();
            let ai_hub = app_state.ai_hub_module.clone();
            let ai_studio = app_state.ai_studio_module.clone();
            let daily_hub = app_state.daily_hub_module.clone();
            let settings_clone = app_state.settings.clone();
            let start_in_tray = app_state
                .settings
                .load()
                .map(|settings| settings.start_in_tray)
                .unwrap_or(false);

            tauri::async_runtime::spawn(async move {
                #[cfg(debug_assertions)]
                supervisor.register(Box::new(DummyTestAdapter(dummy))).await;
                supervisor
                    .register(Box::new(TelemetryAdapter(telemetry)))
                    .await;
                supervisor
                    .register(Box::new(NetworkRadarAdapter(network)))
                    .await;
                supervisor
                    .register(Box::new(PortHunterAdapter(port_hunter)))
                    .await;
                supervisor.register(Box::new(CleanerAdapter(cleaner))).await;
                supervisor
                    .register(Box::new(DevToolkitAdapter(dev_toolkit)))
                    .await;
                supervisor
                    .register(Box::new(AnalyticsAdapter(analytics)))
                    .await;
                supervisor
                    .register(Box::new(PartitionAdapter(partition)))
                    .await;
                supervisor.register(Box::new(AiHubAdapter(ai_hub))).await;
                supervisor
                    .register(Box::new(AiStudioAdapter(ai_studio)))
                    .await;
                supervisor
                    .register(Box::new(DailyHubAdapter(daily_hub)))
                    .await;
                let settings = settings_clone.load_or_fail_safe();
                let _ = supervisor.sync_with_settings(&settings).await;
            });

            // Listen to window events: destroy on close, throttle telemetry when unfocused
            let tel_for_win = app_state.telemetry_module.clone();
            if let Some(window) = app.get_webview_window("main") {
                if start_in_tray {
                    let _ = window.destroy();
                    let _ = tel_for_win.set_visibility(false);
                } else {
                    attach_window_handlers(&window, tel_for_win);
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ipc::get_settings,
            ipc::update_setting,
            ipc::get_modules_health,
            #[cfg(debug_assertions)]
            ipc::trigger_fault_injection,
            ipc::get_memory_baseline,
            ipc::get_telemetry_snapshot,
            ipc::get_telemetry_history,
            ipc::get_network_snapshot,
            ipc::get_network_history,
            ipc::get_daily_network_usage,
            ipc::refresh_socket_table,
            ipc::preview_kill_process,
            ipc::execute_kill_process,
            ipc::preview_clean_plan,
            ipc::execute_clean_plan,
            ipc::get_cleaner_audit_history,
            ipc::diagnose_path,
            ipc::apply_path_clean,
            ipc::rollback_path,
            ipc::get_hosts_profiles,
            ipc::save_hosts_profiles,
            ipc::preview_artifact_sweep,
            ipc::execute_artifact_sweep,
            ipc::get_build_throttle_status,
            ipc::get_analytics_summary,
            ipc::get_network_trends,
            ipc::get_cleaner_trends,
            ipc::get_system_trends,
            ipc::prune_analytics,
            ipc::export_analytics,
            ipc::get_disk_layouts,
            ipc::get_preflight_report,
            ipc::simulate_transfer_feasibility,
            ipc::list_claude_keys,
            ipc::upsert_claude_key,
            ipc::delete_claude_key,
            ipc::check_api_key_quota,
            ipc::activate_claude_key,
            ipc::auto_switch_healthiest_claude_key,
            ipc::get_ai_studio_status,
            ipc::save_ai_studio_config,
            ipc::save_gemini_key,
            ipc::preview_ai_studio_context,
            ipc::run_ai_studio_stage1,
            ipc::run_ai_studio_stage2,
            ipc::list_ai_studio_drafts,
            ipc::save_ai_studio_draft,
            ipc::get_daily_hub_status,
            ipc::get_daily_focus,
            ipc::save_today,
            ipc::get_goals,
            ipc::toggle_goal,
            ipc::list_vpn_servers,
            ipc::save_vpn_server,
            ipc::probe_vpn_server,
        ]);

    match builder.build(tauri::generate_context!()) {
        Ok(app) => {
            app.run(move |_app, event| {
                if let tauri::RunEvent::ExitRequested { api, .. } = event {
                    if !exiting.load(Ordering::SeqCst) {
                        api.prevent_exit();
                    }
                }
            });
        }
        Err(e) => {
            tracing::error!("Error building app: {}", e);
        }
    }
}

fn dirs_fallback() -> std::path::PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        std::path::PathBuf::from(appdata).join("LuminexOptimizer")
    } else {
        std::path::PathBuf::from(".").join(".luminex_data")
    }
}

// Adapter wrapper for dummy module (debug builds only)
#[cfg(debug_assertions)]
struct DummyTestAdapter(Arc<DummyTestModule>);

#[cfg(debug_assertions)]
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

// Adapter wrapper for telemetry module
struct TelemetryAdapter(Arc<TelemetryModule>);

#[async_trait::async_trait]
impl crate::core::module::LuminexModule for TelemetryAdapter {
    fn id(&self) -> &'static str {
        "telemetry"
    }
    fn setting_key(&self) -> &'static str {
        "enable_telemetry"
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

// Adapter wrapper for network radar module
struct NetworkRadarAdapter(Arc<NetworkRadarModule>);

#[async_trait::async_trait]
impl crate::core::module::LuminexModule for NetworkRadarAdapter {
    fn id(&self) -> &'static str {
        "network_radar"
    }
    fn setting_key(&self) -> &'static str {
        "enable_network_radar"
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

// Adapter wrapper for port hunter module
struct PortHunterAdapter(Arc<PortHunterModule>);

#[async_trait::async_trait]
impl crate::core::module::LuminexModule for PortHunterAdapter {
    fn id(&self) -> &'static str {
        "port_hunter"
    }
    fn setting_key(&self) -> &'static str {
        "enable_port_hunter"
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

// Adapter wrapper for cleaner module
struct CleanerAdapter(Arc<CleanerModule>);

#[async_trait::async_trait]
impl crate::core::module::LuminexModule for CleanerAdapter {
    fn id(&self) -> &'static str {
        "cleaner"
    }
    fn setting_key(&self) -> &'static str {
        "enable_cleaner"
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

// Adapter wrapper for dev toolkit module
struct DevToolkitAdapter(Arc<DevToolkitModule>);

#[async_trait::async_trait]
impl crate::core::module::LuminexModule for DevToolkitAdapter {
    fn id(&self) -> &'static str {
        "dev_toolkit"
    }
    fn setting_key(&self) -> &'static str {
        "enable_dev_toolkit"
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

// Adapter wrapper for analytics module
struct AnalyticsAdapter(Arc<AnalyticsModule>);

#[async_trait::async_trait]
impl crate::core::module::LuminexModule for AnalyticsAdapter {
    fn id(&self) -> &'static str {
        "analytics"
    }
    fn setting_key(&self) -> &'static str {
        "enable_analytics"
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

// Adapter wrapper for partition module
struct PartitionAdapter(Arc<PartitionModule>);

#[async_trait::async_trait]
impl crate::core::module::LuminexModule for PartitionAdapter {
    fn id(&self) -> &'static str {
        "partitioner"
    }
    fn setting_key(&self) -> &'static str {
        "enable_partitioner"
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

// Adapter wrapper for AI Studio module
struct AiStudioAdapter(Arc<AiStudioModule>);

#[async_trait::async_trait]
impl crate::core::module::LuminexModule for AiStudioAdapter {
    fn id(&self) -> &'static str {
        "ai_studio"
    }
    fn setting_key(&self) -> &'static str {
        "enable_ai_studio"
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

// Adapter wrapper for Daily Hub module
struct DailyHubAdapter(Arc<DailyHubModule>);

#[async_trait::async_trait]
impl crate::core::module::LuminexModule for DailyHubAdapter {
    fn id(&self) -> &'static str {
        "daily_hub"
    }
    fn setting_key(&self) -> &'static str {
        "enable_daily_hub"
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

// Adapter wrapper for AI Hub module
struct AiHubAdapter(Arc<AiHubModule>);

#[async_trait::async_trait]
impl crate::core::module::LuminexModule for AiHubAdapter {
    fn id(&self) -> &'static str {
        "ai_hub"
    }
    fn setting_key(&self) -> &'static str {
        "enable_ai_hub"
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
