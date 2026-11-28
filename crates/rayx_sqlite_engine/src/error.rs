use crate::security::SecurityError;

/// Why a SQLite engine operation failed.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    /// Name or path validation failed.
    #[error("security validation failed: {0}")]
    Security(#[from] SecurityError),
    /// Filesystem or worker-thread creation failed.
    #[error("SQLite engine I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// A SQLite operation failed.
    #[cfg(not(target_arch = "wasm32"))]
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// An operation failed with a caller-defined message.
    #[error("{0}")]
    Custom(String),
    /// A transaction commit or rollback failed.
    #[error("SQLite transaction error: {0}")]
    Transaction(String),
    /// The engine has been shut down and no longer accepts operations.
    #[error("SQLite engine is closed")]
    Closed,
    /// The background worker thread exited unexpectedly before delivering a result.
    #[error("SQLite worker thread terminated unexpectedly")]
    WorkerExited,
}

/// The result of a SQLite engine call.
pub type Result<T, E = EngineError> = std::result::Result<T, E>;
