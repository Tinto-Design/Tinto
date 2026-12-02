//! Configuration options for [`crate::SQLiteAppBuilderExt`].

use tinto_app::services::sqlite::{SqlError, SqlMigration};
use tinto_sqlite_engine::validate_database_name;
use serde::{Deserialize, Serialize};

use crate::migrations::validate_migrations;

/// The default database name used when none is configured.
pub const DEFAULT_DATABASE_NAME: &str = "default";

/// SQLite Virtual File System used for persistent relational databases on Web (`wasm32`).
///
/// # Browser Persistence Notes
///
/// - [`WebVfsMode::RelaxedIdb`] *(default)*: persists database pages in IndexedDB via
///   `sqlite-wasm-vfs`'s `relaxed-idb` VFS. Works on the browser main thread without requiring
///   cross-origin isolation (`COOP`/`COEP`) headers. On open, database blocks are preloaded into
///   memory so SQLite operations run synchronously; on commit, changed blocks are flushed
///   asynchronously to IndexedDB (relaxed durability, `PRAGMA synchronous = OFF` in the VFS
///   layer). Avoid opening the same database concurrently from multiple browser tabs without a
///   SharedWorker.
/// - [`WebVfsMode::OpfsSahPool`]: persists database files in the Origin Private File System
///   (OPFS) via `FileSystemSyncAccessHandle` (`opfs-sahpool`). Provides full synchronous
///   durability without `COOP`/`COEP` headers, but **only works inside a Dedicated Worker**
///   because browsers do not expose `FileSystemSyncAccessHandle` on the main window thread.
///
/// In-memory databases (`add_in_memory_sqlite_storage` / `addInMemorySQLiteStorage`) always use
/// SQLite's built-in `:memory:` VFS and ignore this setting.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WebVfsMode {
    /// IndexedDB-backed VFS with relaxed durability; works on the browser main thread without
    /// `COOP`/`COEP` headers (default).
    #[default]
    RelaxedIdb,
    /// OPFS `SyncAccessHandle` pool VFS with full durability; requires a Dedicated Worker.
    OpfsSahPool,
}

/// Options for configuring [`crate::SQLiteAppBuilderExt::add_sqlite_storage`] and
/// [`crate::SQLiteAppBuilderExt::add_in_memory_sqlite_storage`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SQLiteStorageOptions {
    /// Base directory where named database files (`<name>.sqlite`) are stored on native targets.
    ///
    /// When omitted, falls back to the parent directory of [`Self::path`] (if set) or NSH's
    /// `data_dir()`.
    pub base_dir: Option<String>,
    /// Explicit file path for the default database on native targets.
    ///
    /// When set, the default database opens at this exact file path (parent directories are
    /// created automatically). Additional named databases opened via `open(name, ...)` are placed
    /// in [`Self::base_dir`] or this path's parent directory.
    pub path: Option<String>,
    /// Default database name (defaults to `"default"`).
    pub default_database: Option<String>,
    /// Declarative versioned schema migrations applied to the default database during startup.
    pub migrations: Vec<SqlMigration>,
    /// Persistent VFS backend on Web (`wasm32`); ignored in `:memory:` mode.
    pub web_vfs: WebVfsMode,
    /// Optional VFS pool/database namespace on Web (`wasm32`, e.g., IndexedDB VFS name or OPFS
    /// directory name).
    pub web_vfs_name: Option<String>,
}

impl SQLiteStorageOptions {
    /// Sets the default database name (defaults to `"default"`).
    pub fn name(&mut self, name: impl Into<String>) -> &mut Self {
        self.default_database = Some(name.into());
        self
    }

    /// Sets an explicit file path for the default database on native targets.
    pub fn path(&mut self, path: impl Into<String>) -> &mut Self {
        self.path = Some(path.into());
        self
    }

    /// Sets the base directory where named databases (`<name>.sqlite`) are placed on native
    /// targets.
    pub fn base_dir(&mut self, dir: impl Into<String>) -> &mut Self {
        self.base_dir = Some(dir.into());
        self
    }

    /// Appends a declarative schema migration (`version >= 1`, strictly monotonic) applied to the
    /// default database on startup.
    pub fn migration(
        &mut self,
        version: u32,
        name: impl Into<String>,
        sql: impl Into<String>,
    ) -> &mut Self {
        self.migrations.push(SqlMigration {
            version,
            name: name.into(),
            sql: sql.into(),
        });
        self
    }

    /// Appends multiple declarative schema migrations applied to the default database on startup.
    pub fn migrations<I>(&mut self, migrations: I) -> &mut Self
    where
        I: IntoIterator<Item = SqlMigration>,
    {
        self.migrations.extend(migrations);
        self
    }

    /// Configures the Web (`wasm32`) persistent VFS backend (`RelaxedIdb` by default, or
    /// `OpfsSahPool` for Dedicated Worker OPFS storage).
    pub fn web_vfs(&mut self, mode: WebVfsMode) -> &mut Self {
        self.web_vfs = mode;
        self
    }

    /// Configures an explicit Web (`wasm32`) VFS namespace (IndexedDB VFS name or OPFS pool
    /// directory).
    pub fn web_vfs_name(&mut self, name: impl Into<String>) -> &mut Self {
        self.web_vfs_name = Some(name.into());
        self
    }

    /// Returns the effective default database name (`"default"` when unset).
    pub fn resolved_default_name(&self) -> &str {
        self.default_database
            .as_deref()
            .unwrap_or(DEFAULT_DATABASE_NAME)
    }

    /// Validates the default database name and configured startup migrations.
    pub fn validate(&self) -> Result<(), SqlError> {
        validate_database_name(self.resolved_default_name())
            .map_err(|err| SqlError::InvalidName(err.to_string()))?;
        validate_migrations(&self.migrations)?;
        if let Some(path) = &self.path
            && path.trim().is_empty()
        {
            return Err(SqlError::InvalidName(
                "configured SQLite database path cannot be empty".into(),
            ));
        }
        Ok(())
    }
}
