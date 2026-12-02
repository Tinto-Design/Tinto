//! Relational SQLite storage: schema-driven multi-database access with versioned migrations,
//! parameterized queries, atomic statement batches, checkpointing, and vacuuming, kept by a
//! [`SQLiteStorage`] implementation.

mod error;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use error::{Result, SqlError};

/// A column-name → value row returned by a SQLite query.
pub type SqlRow = BTreeMap<String, SqlValue>;

/// A typed SQL parameter or column value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum SqlValue {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

/// A declarative versioned schema migration applied in ascending `version` order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlMigration {
    pub version: u32,
    pub name: String,
    pub sql: String,
}

/// The outcome of executing a SQL statement.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlExecResult {
    pub rows_affected: u64,
    pub last_insert_row_id: i64,
}

/// A parameterized SQL statement inside an atomic batch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlStatement {
    pub sql: String,
    pub params: Vec<SqlValue>,
}

/// Relational SQLite storage managing one or more named databases. The default database uses
/// name `"default"` (or a configured default).
#[tinto_app_macros::contract(ts = "SQLiteStorageContract")]
pub trait SQLiteStorage {
    /// Opens (or ensures open) the named database and applies any pending `migrations`.
    #[ts("(name: string, migrations: SqlMigration[])")]
    async fn open(&self, name: String, migrations: Vec<SqlMigration>) -> Result<(), SqlError>;

    /// Executes a parameterized SQL statement against `db`.
    #[ts("(db: string, sql: string, params: SqlValue[]): SqlExecResult")]
    async fn execute(
        &self,
        db: String,
        sql: String,
        params: Vec<SqlValue>,
    ) -> Result<SqlExecResult, SqlError>;

    /// Runs a parameterized SQL query against `db`, returning all rows.
    #[ts("(db: string, sql: string, params: SqlValue[]): Record<string, SqlValue>[]")]
    async fn query(
        &self,
        db: String,
        sql: String,
        params: Vec<SqlValue>,
    ) -> Result<Vec<BTreeMap<String, SqlValue>>, SqlError>;

    /// Runs a parameterized SQL query against `db`, returning the first row if any.
    #[ts("(db: string, sql: string, params: SqlValue[]): Record<string, SqlValue> | null")]
    async fn query_one(
        &self,
        db: String,
        sql: String,
        params: Vec<SqlValue>,
    ) -> Result<Option<BTreeMap<String, SqlValue>>, SqlError>;

    /// Executes `statements` atomically inside a single transaction on `db`.
    #[ts("(db: string, statements: SqlStatement[]): SqlExecResult[]")]
    async fn execute_batch(
        &self,
        db: String,
        statements: Vec<SqlStatement>,
    ) -> Result<Vec<SqlExecResult>, SqlError>;

    /// Runs a WAL checkpoint on `db`.
    async fn checkpoint(&self, db: String) -> Result<(), SqlError>;

    /// Reclaims unused space in `db` via `VACUUM`.
    async fn vacuum(&self, db: String) -> Result<(), SqlError>;

    /// Drains pending operations and closes `db`.
    async fn close(&self, db: String) -> Result<(), SqlError>;
}
