use crate::core::error::IpcError;
use crate::core::module::ModuleHealth;
use crate::core::settings::AppSettings;
use crate::AppState;
use luminex_platform::{SystemProbe, WindowsSystemProbe};
use tauri::State;

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Result<AppSettings, IpcError> {
    state.settings.load().map_err(IpcError::from)
}

#[tauri::command]
pub async fn update_setting(
    key: String,
    value: String,
    state: State<'_, AppState>,
) -> Result<(), IpcError> {
    state
        .settings
        .update(&key, &value)
        .map_err(IpcError::from)?;
    let new_settings = state.settings.load().map_err(IpcError::from)?;
    state
        .supervisor
        .sync_with_settings(&new_settings)
        .await
        .map_err(IpcError::from)?;
    Ok(())
}

#[tauri::command]
pub async fn get_modules_health(
    state: State<'_, AppState>,
) -> Result<Vec<(String, ModuleHealth)>, IpcError> {
    Ok(state.supervisor.get_all_health().await)
}

#[cfg(debug_assertions)]
#[tauri::command]
pub fn trigger_fault_injection(state: State<AppState>) -> Result<(), IpcError> {
    state.dummy_module.trigger_fault();
    Ok(())
}

#[tauri::command]
pub fn get_memory_baseline() -> Result<usize, IpcError> {
    let probe = WindowsSystemProbe::new();
    probe.current_process_memory().map_err(|e| IpcError {
        code: "PLATFORM_ERROR".to_string(),
        message: e.to_string(),
        retryable: false,
    })
}

#[tauri::command]
pub fn get_telemetry_snapshot(
    state: State<'_, AppState>,
) -> Result<Option<luminex_platform::TelemetrySnapshot>, IpcError> {
    state
        .telemetry_module
        .get_snapshot()
        .map_err(IpcError::from)
}

#[tauri::command]
pub fn get_telemetry_history(
    state: State<'_, AppState>,
) -> Result<Vec<luminex_platform::TelemetrySnapshot>, IpcError> {
    state.telemetry_module.get_history().map_err(IpcError::from)
}

#[tauri::command]
pub fn get_network_snapshot(
    state: State<'_, AppState>,
) -> Result<Option<crate::modules::network_radar::NetworkSnapshot>, IpcError> {
    state.network_module.get_snapshot().map_err(IpcError::from)
}

#[tauri::command]
pub fn get_network_history(
    state: State<'_, AppState>,
) -> Result<Vec<crate::modules::network_radar::NetworkSnapshot>, IpcError> {
    state.network_module.get_history().map_err(IpcError::from)
}

#[tauri::command]
pub fn get_daily_network_usage(
    date: String,
    state: State<'_, AppState>,
) -> Result<Option<crate::storage::db::DailyNetworkUsage>, IpcError> {
    state
        .network_module
        .get_daily_usage(&state.db, &date)
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn refresh_socket_table(
    state: State<'_, AppState>,
) -> Result<Vec<luminex_platform::SocketEntry>, IpcError> {
    state
        .port_hunter_module
        .refresh_sockets_now()
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn preview_kill_process(
    pid: u32,
    state: State<'_, AppState>,
) -> Result<luminex_platform::KillPreviewResponse, IpcError> {
    state
        .port_hunter_module
        .preview_kill(pid)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn execute_kill_process(
    plan_id: String,
    force: bool,
    tree: bool,
    state: State<'_, AppState>,
) -> Result<luminex_platform::KillExecutionResult, IpcError> {
    state
        .port_hunter_module
        .execute_kill(&plan_id, force, tree)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn preview_clean_plan(
    categories: Vec<luminex_platform::CleanCategory>,
    state: State<'_, AppState>,
) -> Result<luminex_platform::CleanPreviewResponse, IpcError> {
    state
        .cleaner_module
        .preview_clean_plan(categories)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn execute_clean_plan(
    plan_id: String,
    selected_paths: Vec<String>,
    dry_run: bool,
    state: State<'_, AppState>,
) -> Result<luminex_platform::CleanExecutionReport, IpcError> {
    state
        .cleaner_module
        .execute_clean_plan(&plan_id, selected_paths, dry_run)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub fn get_cleaner_audit_history(
    limit: usize,
    state: State<'_, AppState>,
) -> Result<Vec<luminex_platform::CleanerAuditEntry>, IpcError> {
    state
        .cleaner_module
        .get_audit_history(limit)
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn diagnose_path(
    state: State<'_, AppState>,
) -> Result<luminex_platform::PathDoctorReport, IpcError> {
    state
        .dev_toolkit_module
        .diagnose_path()
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn apply_path_clean(
    proposed_path: String,
    state: State<'_, AppState>,
) -> Result<(), IpcError> {
    state
        .dev_toolkit_module
        .apply_path_clean(&proposed_path)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn rollback_path(state: State<'_, AppState>) -> Result<String, IpcError> {
    state
        .dev_toolkit_module
        .rollback_path()
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn get_hosts_profiles(
    state: State<'_, AppState>,
) -> Result<Vec<luminex_platform::HostsProfile>, IpcError> {
    state
        .dev_toolkit_module
        .get_hosts_profiles()
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn save_hosts_profiles(
    profiles: Vec<luminex_platform::HostsProfile>,
    state: State<'_, AppState>,
) -> Result<(), IpcError> {
    state
        .dev_toolkit_module
        .save_hosts_profiles(profiles)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn preview_artifact_sweep(
    search_roots: Vec<String>,
    staleness_days: u32,
    state: State<'_, AppState>,
) -> Result<crate::modules::dev_toolkit::ArtifactPreview, IpcError> {
    state
        .dev_toolkit_module
        .preview_artifact_sweep(search_roots, staleness_days)
        .await
        .map_err(IpcError::from)
}

/// Execute accepts only a plan id and candidate ids. Raw paths are never accepted.
#[tauri::command]
pub async fn execute_artifact_sweep(
    plan_id: String,
    artifact_ids: Vec<String>,
    dry_run: bool,
    state: State<'_, AppState>,
) -> Result<luminex_platform::CleanExecutionReport, IpcError> {
    state
        .dev_toolkit_module
        .execute_artifact_sweep(&plan_id, artifact_ids, dry_run)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn get_build_throttle_status(
    state: State<'_, AppState>,
) -> Result<luminex_platform::BuildThrottleStatus, IpcError> {
    state
        .dev_toolkit_module
        .get_build_throttle_status()
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn get_analytics_summary(
    state: State<'_, AppState>,
) -> Result<luminex_platform::AnalyticsSummary, IpcError> {
    state
        .analytics_module
        .get_summary()
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn get_network_trends(
    days: u32,
    state: State<'_, AppState>,
) -> Result<Vec<luminex_platform::NetworkTrendPoint>, IpcError> {
    state
        .analytics_module
        .get_network_trends(days)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn get_cleaner_trends(
    days: u32,
    state: State<'_, AppState>,
) -> Result<Vec<luminex_platform::CleanerTrendPoint>, IpcError> {
    state
        .analytics_module
        .get_cleaner_trends(days)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn get_system_trends(
    limit: u32,
    state: State<'_, AppState>,
) -> Result<Vec<luminex_platform::SystemTrendPoint>, IpcError> {
    state
        .analytics_module
        .get_system_trends(limit)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn prune_analytics(
    network_days: u32,
    cleaner_days: u32,
    telemetry_days: u32,
    state: State<'_, AppState>,
) -> Result<luminex_platform::PruneResult, IpcError> {
    state
        .analytics_module
        .prune(network_days, cleaner_days, telemetry_days)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn export_analytics(
    format: String,
    state: State<'_, AppState>,
) -> Result<String, IpcError> {
    state
        .analytics_module
        .export(&format)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn get_disk_layouts(
    state: State<'_, AppState>,
) -> Result<Vec<luminex_platform::DiskLayout>, IpcError> {
    state
        .partition_module
        .get_disk_layouts()
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn get_preflight_report(
    state: State<'_, AppState>,
) -> Result<luminex_platform::PartitionPreflightReport, IpcError> {
    state
        .partition_module
        .get_preflight_report()
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn simulate_transfer_feasibility(
    disk_index: u32,
    source_partition: Option<String>,
    target_partition: String,
    requested_bytes: u64,
    state: State<'_, AppState>,
) -> Result<luminex_platform::FeasibilityDryRunResult, IpcError> {
    state
        .partition_module
        .simulate_transfer(
            disk_index,
            source_partition,
            target_partition,
            requested_bytes,
        )
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn list_claude_keys(
    state: State<'_, AppState>,
) -> Result<Vec<crate::modules::ai_hub::ClaudeKeyProfile>, IpcError> {
    state
        .ai_hub_module
        .list_keys()
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn upsert_claude_key(
    input: crate::modules::ai_hub::ClaudeKeyInput,
    state: State<'_, AppState>,
) -> Result<crate::modules::ai_hub::ClaudeKeyProfile, IpcError> {
    state
        .ai_hub_module
        .upsert_key(input)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn delete_claude_key(
    key_id: String,
    state: State<'_, AppState>,
) -> Result<bool, IpcError> {
    state
        .ai_hub_module
        .delete_key(&key_id)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn check_api_key_quota(
    key_id: String,
    state: State<'_, AppState>,
) -> Result<crate::modules::ai_hub::ClaudeQuotaProbeResult, IpcError> {
    state
        .ai_hub_module
        .check_quota(&key_id)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn activate_claude_key(
    key_id: String,
    state: State<'_, AppState>,
) -> Result<crate::modules::ai_hub::ClaudeSwitchResult, IpcError> {
    state
        .ai_hub_module
        .activate_key(&key_id)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn get_ai_studio_status(
    state: State<'_, AppState>,
) -> Result<crate::modules::ai_studio::AiStudioStatus, IpcError> {
    state
        .ai_studio_module
        .status()
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn save_ai_studio_config(
    input: crate::modules::ai_studio::AiStudioConfig,
    state: State<'_, AppState>,
) -> Result<crate::modules::ai_studio::AiStudioConfig, IpcError> {
    state
        .ai_studio_module
        .save_config(input)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn save_gemini_key(
    input: crate::modules::ai_studio::GeminiKeyInput,
    state: State<'_, AppState>,
) -> Result<crate::modules::ai_studio::AiStudioStatus, IpcError> {
    state
        .ai_studio_module
        .save_gemini_key(input)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn preview_ai_studio_context(
    projects: Vec<String>,
    state: State<'_, AppState>,
) -> Result<crate::modules::ai_studio::ContextPreview, IpcError> {
    state
        .ai_studio_module
        .preview_context(projects)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn run_ai_studio_stage1(
    projects: Vec<String>,
    state: State<'_, AppState>,
) -> Result<crate::modules::ai_studio::CompressedHooks, IpcError> {
    state
        .ai_studio_module
        .compress_context(projects)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn run_ai_studio_stage2(
    input: crate::modules::ai_studio::StudioGenerateInput,
    state: State<'_, AppState>,
) -> Result<crate::modules::ai_studio::StudioDraft, IpcError> {
    state
        .ai_studio_module
        .generate_drafts(input)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn list_ai_studio_drafts(
    state: State<'_, AppState>,
) -> Result<Vec<crate::modules::ai_studio::StudioDraft>, IpcError> {
    state
        .ai_studio_module
        .list_drafts()
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn save_ai_studio_draft(
    input: crate::modules::ai_studio::SaveDraftInput,
    state: State<'_, AppState>,
) -> Result<crate::modules::ai_studio::SaveDraftResult, IpcError> {
    state
        .ai_studio_module
        .save_draft(input)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn auto_switch_healthiest_claude_key(
    state: State<'_, AppState>,
) -> Result<crate::modules::ai_hub::ClaudeSwitchResult, IpcError> {
    state
        .ai_hub_module
        .auto_switch_healthiest()
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn get_daily_hub_status(
    state: State<'_, AppState>,
) -> Result<crate::modules::daily_hub::DailyHubStatus, IpcError> {
    state
        .daily_hub_module
        .status()
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn get_daily_focus(
    state: State<'_, AppState>,
) -> Result<crate::modules::daily_hub::DailyFocus, IpcError> {
    state
        .daily_hub_module
        .get_daily_focus()
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn save_today(
    text: String,
    state: State<'_, AppState>,
) -> Result<crate::modules::daily_hub::DailyFocus, IpcError> {
    state
        .daily_hub_module
        .save_today(text)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn get_goals(
    state: State<'_, AppState>,
) -> Result<crate::modules::daily_hub::GoalsResponse, IpcError> {
    state
        .daily_hub_module
        .get_goals()
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn toggle_goal(
    line_index: u32,
    expected_text: String,
    state: State<'_, AppState>,
) -> Result<crate::modules::daily_hub::GoalsResponse, IpcError> {
    state
        .daily_hub_module
        .toggle_goal(line_index, expected_text)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn list_vpn_servers(
    state: State<'_, AppState>,
) -> Result<Vec<crate::modules::daily_hub::VpnServer>, IpcError> {
    state
        .daily_hub_module
        .list_vpn_servers()
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn save_vpn_server(
    input: crate::modules::daily_hub::VpnServerInput,
    state: State<'_, AppState>,
) -> Result<crate::modules::daily_hub::VpnServer, IpcError> {
    state
        .daily_hub_module
        .save_vpn_server(input)
        .await
        .map_err(IpcError::from)
}

#[tauri::command]
pub async fn probe_vpn_server(
    server_id: String,
    state: State<'_, AppState>,
) -> Result<crate::modules::daily_hub::VpnServer, IpcError> {
    state
        .daily_hub_module
        .probe_vpn_server(server_id)
        .await
        .map_err(IpcError::from)
}
