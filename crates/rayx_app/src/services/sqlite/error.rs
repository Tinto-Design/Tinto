use crate::services::ContractFailure;

/// Why a relational SQLite storage call failed.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum SqlError {
    /// A database name is invalid (empty, traversal sequence, or reserved system name).
    #[error("invalid SQLite database name: {0}")]
    InvalidName(String),
    /// The named database has not been opened.
    #[error("SQLite database '{0}' is not open")]
    NotOpen(String),
    /// A schema migration failed.
    #[error("SQLite migration v{version} ({name}) failed: {message}")]
    MigrationFailed {
        version: u32,
        name: String,
        message: String,
    },
    /// A SQL statement or query failed.
    #[error("SQLite query failed: {0}")]
    Query(String),
    /// A SQL transaction failed.
    #[error("SQLite transaction failed: {0}")]
    Transaction(String),
    /// The database or engine is closed.
    #[error("SQLite database is closed: {0}")]
    Closed(String),
    /// The storage backend failed.
    #[error("SQLite backend failed: {0}")]
    Backend(String),
    /// The call failed (a TS implementation threw, the engine is gone).
    #[error("{0}")]
    Failed(ContractFailure),
}

impl From<ContractFailure> for SqlError {
    fn from(failure: ContractFailure) -> Self {
        Self::Failed(failure)
    }
}

/// The result of a relational SQLite call.
pub type Result<T, E = SqlError> = std::result::Result<T, E>;
