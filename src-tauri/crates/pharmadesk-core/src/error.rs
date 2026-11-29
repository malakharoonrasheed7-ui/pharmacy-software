use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Authentication required")]
    Unauthenticated,

    #[error("Session is locked; unlock to continue")]
    SessionLocked,

    #[error("Permission denied: missing '{0}'")]
    PermissionDenied(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Conflict: {0}")]
    Conflict(String),

    #[error("Invalid credentials")]
    InvalidCredentials,

    #[error("Account temporarily locked until {0}")]
    AccountLocked(String),

    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Internal error: {0}")]
    Internal(String),
}

#[derive(Debug, Clone, Serialize)]
pub struct ApiError {
    pub code: &'static str,
    pub message: String,
}

impl From<&CoreError> for ApiError {
    fn from(err: &CoreError) -> Self {
        let code = match err {
            CoreError::Unauthenticated => "UNAUTHENTICATED",
            CoreError::SessionLocked => "SESSION_LOCKED",
            CoreError::PermissionDenied(_) => "PERMISSION_DENIED",
            CoreError::Validation(_) => "VALIDATION_ERROR",
            CoreError::NotFound(_) => "NOT_FOUND",
            CoreError::Conflict(_) => "CONFLICT",
            CoreError::InvalidCredentials => "INVALID_CREDENTIALS",
            CoreError::AccountLocked(_) => "ACCOUNT_LOCKED",
            CoreError::Database(_) => "DATABASE_ERROR",
            CoreError::Internal(_) => "INTERNAL_ERROR",
        };
        Self {
            code,
            message: err.to_string(),
        }
    }
}

pub type CoreResult<T> = Result<T, CoreError>;
