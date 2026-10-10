use crate::core::error::AppResult;
use crate::storage::db::AppDb;
use serde::Serialize;
use tokio_util::sync::CancellationToken;
use ts_rs::TS;

#[derive(Serialize, Debug, Clone, PartialEq, Eq, TS)]
#[ts(export, export_to = "../../src/bindings/ModuleHealth.ts")]
pub enum ModuleHealth {
    Disabled,
    Starting,
    Running,
    Degraded(String),
    Failed(String),
}

#[derive(Clone)]
pub struct ModuleContext {
    pub cancel_token: CancellationToken,
    pub db: AppDb,
}

#[async_trait::async_trait]
pub trait LuminexModule: Send + Sync {
    fn id(&self) -> &'static str;
    fn setting_key(&self) -> &'static str;
    async fn start(&self, ctx: ModuleContext) -> AppResult<()>;
    async fn stop(&self) -> AppResult<()>;
    fn health(&self) -> ModuleHealth;
}
