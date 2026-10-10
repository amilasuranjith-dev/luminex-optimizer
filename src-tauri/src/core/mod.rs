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
        KillExecutionResult, KillPreviewResponse, ProcessDetails, SocketEntry, SocketProtocol,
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
    }
}
