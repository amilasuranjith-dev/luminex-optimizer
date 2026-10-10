use serde::Serialize;
use thiserror::Error;
use ts_rs::TS;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Platform error: {0}")]
    Platform(#[from] luminex_platform::PlatformError),

    #[error("Module error ({id}): {reason}")]
    Module { id: String, reason: String },

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

pub type AppResult<T> = Result<T, AppError>;

#[derive(Serialize, Debug, Clone, TS)]
#[ts(export, export_to = "../../src/bindings/IpcError.ts")]
pub struct IpcError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
}

impl From<AppError> for IpcError {
    fn from(err: AppError) -> Self {
        match err {
            AppError::Database(e) => Self {
                code: "DATABASE_ERROR".to_string(),
                message: e.to_string(),
                retryable: true,
            },
            AppError::Platform(e) => Self {
                code: "PLATFORM_ERROR".to_string(),
                message: e.to_string(),
                retryable: false,
            },
            AppError::Module { id, reason } => Self {
                code: format!("MODULE_ERROR_{}", id.to_uppercase()),
                message: reason,
                retryable: true,
            },
            AppError::Validation(msg) => Self {
                code: "VALIDATION_ERROR".to_string(),
                message: msg,
                retryable: false,
            },
            AppError::Serialization(e) => Self {
                code: "SERIALIZATION_ERROR".to_string(),
                message: e.to_string(),
                retryable: false,
            },
            AppError::Io(e) => Self {
                code: "IO_ERROR".to_string(),
                message: e.to_string(),
                retryable: true,
            },
            AppError::Internal(msg) => Self {
                code: "INTERNAL_ERROR".to_string(),
                message: msg,
                retryable: false,
            },
        }
    }
}
