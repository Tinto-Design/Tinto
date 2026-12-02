//! Tinto's schema-driven relational SQLite storage service (`sqlite` feature): implementations of
//! [`tinto_app::services::sqlite::SQLiteStorage`].
//!
//! - **Native (`cfg(not(target_arch = "wasm32"))`):** backed by `tinto_sqlite_engine` (one
//!   dedicated SQLite worker thread per opened database with WAL mode, `busy_timeout`,
//!   `foreign_keys = ON`, and prepared statement caching).
//! - **Web (`cfg(target_arch = "wasm32")`):** backed by `sqlite-wasm-rs` + `sqlite-wasm-vfs`,
//!   defaulting to `relaxed-idb` (IndexedDB VFS that runs on the browser main thread without
//!   `COOP`/`COEP` headers) with optional `opfs-sahpool` (OPFS VFS for Dedicated Workers) and
//!   `:memory:` (`MemoryVFS`) for in-memory mode.
//!
//! - Rust: `TintoAppBuilder::new().add_sqlite_storage(|opts| { opts.migration(1, "init", "..."); })`
//!   or `.add_in_memory_sqlite_storage(|opts| { ... })` ([`SQLiteAppBuilderExt`]), then
//!   `services.required_service::<dyn tinto_app::services::sqlite::SQLiteStorage>()`.
//! - TS: `new TintoAppBuilder().addSQLiteStorage(opts => { ... })` or
//!   `.addInMemorySQLiteStorage(opts => { ... })`, resolved via
//!   `services.getRequiredService(SQLiteStorage)` (with default-DB shortcuts and
//!   `sqlite.database(name)` scoped handles).
//! - The app's UI set: [`register`].

#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

mod builder;
mod migrations;
#[cfg(not(target_arch = "wasm32"))]
mod native;
mod options;
mod options_ts;
mod sqlite_ts;
#[cfg(target_arch = "wasm32")]
mod web;

use nsh_core::element::Registry;
use tinto_app_nsh::ts::ContractRegistryExt as _;

pub use builder::{SQLiteAppBuilderExt, SQLiteBuilder};
#[cfg(not(target_arch = "wasm32"))]
pub use native::NativeSQLiteStorage;
pub use options::{DEFAULT_DATABASE_NAME, SQLiteStorageOptions, WebVfsMode};
pub use options_ts::SQLiteOptions;
pub use sqlite_ts::{
    JsSqlExecResult, JsSqlMigration, JsSqlRow, JsSqlStatement, JsSqlValue, SQL_BATCH_STATEMENT,
    SQL_EXEC_RESULT, SQL_MIGRATION, SQL_PARAM, SQL_ROW, SQL_STATEMENT, SQL_VALUE, SQLiteDatabase,
    SQLiteStorage, SQLiteStorageContract, WEB_VFS_MODE,
};
#[cfg(target_arch = "wasm32")]
pub use web::WebSQLiteStorage;

/// Adds `tinto_services_sqlite`'s TS side to an app's set: the `SQLiteStorage` and `SQLiteDatabase`
/// classes, `SQLiteOptions`, `SQLiteStorageContract`, SQL type aliases, and
/// `builder.addSQLiteStorage(configure?)` / `builder.addInMemorySQLiteStorage(configure?)`.
pub fn register(registry: &mut Registry) {
    registry
        .ts_alias(SQL_VALUE)
        .ts_alias(SQL_PARAM)
        .ts_alias(SQL_ROW)
        .ts_alias(SQL_MIGRATION)
        .ts_alias(SQL_EXEC_RESULT)
        .ts_alias(SQL_STATEMENT)
        .ts_alias(SQL_BATCH_STATEMENT)
        .ts_alias(WEB_VFS_MODE)
        .class::<SQLiteOptions>()
        .class::<SQLiteDatabase>()
        .contract_class::<SQLiteStorageContract, SQLiteStorage>()
        .class_extension::<SQLiteBuilder>();
}
