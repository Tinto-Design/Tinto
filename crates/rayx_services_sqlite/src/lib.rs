//! RayX's schema-driven relational SQLite storage service (`sqlite` feature).
//!
//! Wave 0 compiling stub: Wave 1 (`sqlite-db`) replaces the placeholder implementation with the
//! full multi-DB relational `SQLiteStorage` (native `rayx_sqlite_engine`, Web `sqlite-wasm-rs` +
//! `sqlite-wasm-vfs`) and TS `SQLiteStorage` / `SQLiteDatabase` ergonomic wrapper classes.

#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

use std::collections::BTreeMap;
use std::sync::Arc;

use nsh_core::element::{Registry, TsAlias};
use nsh_core::prelude::*;
use rayx_app::AppBuilder;
use rayx_app::services::sqlite::{
    SQLiteStorage as SQLiteStorageTrait, SqlError, SqlExecResult, SqlMigration, SqlStatement,
    SqlValue,
};
use rayx_app_nsh::ts::{ContractRegistryExt as _, RayXAppBuilder, ServiceClass};

rayx_app_nsh::contract_nsh!(rayx_app::services::sqlite::SQLiteStorage as SQLiteStorageContract);

/// A typed SQL parameter or column value, in TS.
pub const SQL_VALUE: TsAlias = TsAlias {
    name: "SqlValue",
    ts: "{ type: \"null\" } | { type: \"integer\"; value: number } | { type: \"real\"; value: number } | { type: \"text\"; value: string } | { type: \"blob\"; value: number[] }",
    doc: "Typed SQL parameter or column value matching Rust's `SqlValue`.",
};

/// A declarative versioned schema migration, in TS.
pub const SQL_MIGRATION: TsAlias = TsAlias {
    name: "SqlMigration",
    ts: "{ version: number; name: string; sql: string }",
    doc: "Versioned SQL schema migration matching Rust's `SqlMigration`.",
};

/// Outcome of executing a SQL statement, in TS.
pub const SQL_EXEC_RESULT: TsAlias = TsAlias {
    name: "SqlExecResult",
    ts: "{ rowsAffected: number; lastInsertRowId: number }",
    doc: "Outcome of executing a SQL statement matching Rust's `SqlExecResult`.",
};

/// A parameterized SQL statement in a batch, in TS.
pub const SQL_STATEMENT: TsAlias = TsAlias {
    name: "SqlStatement",
    ts: "{ sql: string; params: SqlValue[] }",
    doc: "Parameterized SQL statement inside a batch matching Rust's `SqlStatement`.",
};

/// Options for configuring [`SQLiteAppBuilderExt::add_sqlite_storage`] and
/// [`SQLiteAppBuilderExt::add_in_memory_sqlite_storage`].
#[derive(Clone, Debug, Default)]
pub struct SQLiteStorageOptions {
    /// Base directory where named database files are stored (native targets).
    pub base_dir: Option<String>,
    /// Default database name (defaults to `"default"`).
    pub default_database: Option<String>,
}

/// Registers RayX's relational SQLite storage service on an app builder.
pub trait SQLiteAppBuilderExt: AppBuilder {
    /// Registers a persistent relational `dyn SQLiteStorage`, replacing any previously
    /// registered implementation.
    fn add_sqlite_storage(
        self,
        configure: impl Fn(&mut SQLiteStorageOptions) + Send + Sync + 'static,
    ) -> Self {
        let mut options = SQLiteStorageOptions::default();
        configure(&mut options);
        self
    }

    /// Registers an in-memory relational `dyn SQLiteStorage`, replacing any previously
    /// registered implementation.
    fn add_in_memory_sqlite_storage(
        self,
        configure: impl Fn(&mut SQLiteStorageOptions) + Send + Sync + 'static,
    ) -> Self {
        let mut options = SQLiteStorageOptions::default();
        configure(&mut options);
        self
    }
}

impl<T> SQLiteAppBuilderExt for T where T: AppBuilder {}

/// The app's relational SQLite storage service, for TSX.
#[class]
pub struct SQLiteStorage {
    _service: Arc<dyn SQLiteStorageTrait>,
}

impl ServiceClass for SQLiteStorage {
    type Service = dyn SQLiteStorageTrait;

    fn wrap(service: Arc<dyn SQLiteStorageTrait>) -> Self {
        Self { _service: service }
    }
}

#[class]
impl SQLiteStorage {
    /// The contract this class is the token of (TS types only: `null` at run time).
    #[getter]
    #[ts("(): SQLiteStorageContract | null")]
    pub fn contract(&self) -> Option<bool> {
        None
    }
}

/// The methods `rayx_services_sqlite` adds to TS's `RayXAppBuilder`.
pub struct SQLiteBuilder;

#[class_extension(RayXAppBuilder)]
impl SQLiteBuilder {
    /// Registers a persistent relational SQLite storage service as the app's `SQLiteStorage`,
    /// replacing any other.
    #[allow(non_snake_case)]
    pub fn addSQLiteStorage(
        this: Instance<RayXAppBuilder>,
    ) -> Result<Instance<RayXAppBuilder>, String> {
        RayXAppBuilder::extend_with(this, |builder| builder.add_sqlite_storage(|_| {}))
    }

    /// Registers an in-memory relational SQLite storage service as the app's `SQLiteStorage`,
    /// replacing any other.
    #[allow(non_snake_case)]
    pub fn addInMemorySQLiteStorage(
        this: Instance<RayXAppBuilder>,
    ) -> Result<Instance<RayXAppBuilder>, String> {
        RayXAppBuilder::extend_with(this, |builder| builder.add_in_memory_sqlite_storage(|_| {}))
    }
}

/// Adds `rayx_services_sqlite`'s TS side to an app's set: the `SQLiteStorage` class, its
/// `SQLiteStorageContract`, SQL type aliases, and `builder.addSQLiteStorage()` /
/// `builder.addInMemorySQLiteStorage()`.
pub fn register(registry: &mut Registry) {
    registry
        .ts_alias(SQL_VALUE)
        .ts_alias(SQL_MIGRATION)
        .ts_alias(SQL_EXEC_RESULT)
        .ts_alias(SQL_STATEMENT)
        .contract_class::<SQLiteStorageContract, SQLiteStorage>()
        .class_extension::<SQLiteBuilder>();
}
