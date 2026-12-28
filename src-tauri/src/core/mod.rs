pub mod bounded_process;
pub mod error;
pub mod module;
pub mod safe_io;
pub mod settings;
pub mod supervisor;

#[cfg(test)]
mod export_types {
    use super::error::IpcError;
    use super::module::ModuleHealth;
    use super::settings::AppSettings;
    use luminex_platform::{
        AnalyticsSummary, BuildThrottleStatus, CleanCandidate, CleanCategory, CleanExecutionReport,
        CleanPreviewResponse, CleanerAuditEntry, CleanerTrendPoint, GpuMetrics, HostsProfile,
        HostsRule, KillExecutionResult, KillPreviewResponse, NetworkTrendPoint, PathDoctorReport,
        PathEntry, ProcessDetails, PruneResult, RiskLevel, ShadowedBinary, SocketEntry,
        SocketProtocol, SystemTrendPoint,
    };
    use ts_rs::TS;

    #[test]
    fn export_typescript_bindings() {
        let _ = std::fs::create_dir_all("../src/bindings");
        let _ = IpcError::export_all();
        let _ = AppSettings::export_all();
        let _ = ModuleHealth::export_all();
        let _ = crate::modules::daily_hub::DailyHubStatus::export_all();
        let _ = crate::modules::daily_hub::DailyFocus::export_all();
        let _ = crate::modules::daily_hub::GoalItem::export_all();
        let _ = crate::modules::daily_hub::GoalsResponse::export_all();
        let _ = crate::modules::daily_hub::VpnServer::export_all();
        let _ = crate::modules::daily_hub::VpnServerInput::export_all();
        let _ = SocketProtocol::export_all();
        let _ = SocketEntry::export_all();
        let _ = ProcessDetails::export_all();
        let _ = KillPreviewResponse::export_all();
        let _ = KillExecutionResult::export_all();
        let _ = CleanCategory::export_all();
        let _ = RiskLevel::export_all();
        let _ = CleanCandidate::export_all();
        let _ = CleanPreviewResponse::export_all();
        let _ = CleanExecutionReport::export_all();
        let _ = CleanerAuditEntry::export_all();
        let _ = luminex_platform::DevArtifactCandidate::export_all();
        let _ = luminex_platform::ArtifactKind::export_all();
        let _ = PathEntry::export_all();
        let _ = ShadowedBinary::export_all();
        let _ = PathDoctorReport::export_all();
        let _ = HostsRule::export_all();
        let _ = HostsProfile::export_all();
        let _ = BuildThrottleStatus::export_all();
        let _ = GpuMetrics::export_all();
        let _ = AnalyticsSummary::export_all();
        let _ = NetworkTrendPoint::export_all();
        let _ = CleanerTrendPoint::export_all();
        let _ = SystemTrendPoint::export_all();
        let _ = PruneResult::export_all();
    }
}
