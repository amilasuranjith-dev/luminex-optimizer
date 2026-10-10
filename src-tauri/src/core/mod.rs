pub mod error;
pub mod module;
pub mod settings;
pub mod supervisor;

#[cfg(test)]
mod export_types {
    use super::error::IpcError;
    use super::module::ModuleHealth;
    use super::settings::AppSettings;
    use luminex_platform::{
        CleanCandidate, CleanCategory, CleanExecutionReport, CleanPreviewResponse,
        CleanerAuditEntry, KillExecutionResult, KillPreviewResponse, ProcessDetails, RiskLevel,
        SocketEntry, SocketProtocol,
    };
    use ts_rs::TS;

    #[test]
    fn export_typescript_bindings() {
        let _ = std::fs::create_dir_all("../src/bindings");
        let _ = IpcError::export_all();
        let _ = AppSettings::export_all();
        let _ = ModuleHealth::export_all();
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
    }
}
