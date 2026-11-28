use thiserror::Error;

#[derive(Debug, Error)]
pub enum HgaError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Windows API error ({api}): {message}")]
    WindowsApi { api: &'static str, message: String },

    #[error("Database error: {0}")]
    Database(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Resource not found: {0}")]
    NotFound(String),

    #[error("Operation cancelled: {0}")]
    Cancelled(String),

    #[error("Operation requires elevated privileges: {0}")]
    ElevationRequired(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

pub type Result<T> = std::result::Result<T, HgaError>;
