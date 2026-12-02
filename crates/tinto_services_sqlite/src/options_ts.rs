//! Relational SQLite storage options for TSX (`addSQLiteStorage` / `addInMemorySQLiteStorage`).

use nsh_core::prelude::*;
use tinto_app::services::sqlite::SqlMigration;
use tinto_app_nsh::ts::push;

use crate::options::{SQLiteStorageOptions, WebVfsMode};

/// What one `SQLiteOptions` method configured in TSX.
#[derive(Clone, Debug)]
pub(crate) enum SQLiteOptionStep {
    Name(String),
    Path(String),
    BaseDir(String),
    Migration(SqlMigration),
    WebVfs(WebVfsMode),
    WebVfsName(String),
}

impl SQLiteOptionStep {
    pub(crate) fn apply(&self, options: &mut SQLiteStorageOptions) {
        match self {
            Self::Name(name) => {
                options.name(name.clone());
            }
            Self::Path(path) => {
                options.path(path.clone());
            }
            Self::BaseDir(dir) => {
                options.base_dir(dir.clone());
            }
            Self::Migration(migration) => {
                options.migrations.push(migration.clone());
            }
            Self::WebVfs(mode) => {
                options.web_vfs(*mode);
            }
            Self::WebVfsName(name) => {
                options.web_vfs_name(name.clone());
            }
        }
    }
}

/// Relational SQLite storage options (`addSQLiteStorage` / `addInMemorySQLiteStorage`), mirroring
/// Rust's `SQLiteStorageOptions`: each method records a setting and returns `this` so calls chain.
#[class]
pub struct SQLiteOptions {
    steps: Vec<SQLiteOptionStep>,
}

impl SQLiteOptions {
    pub(crate) fn new() -> Self {
        Self { steps: Vec::new() }
    }

    pub(crate) fn take(&mut self) -> Vec<SQLiteOptionStep> {
        std::mem::take(&mut self.steps)
    }
}

#[class]
impl SQLiteOptions {
    /// Sets the default database name (`"default"` by default).
    pub fn name(this: Instance<Self>, name: String) -> Instance<Self> {
        push(this, |o| o.steps.push(SQLiteOptionStep::Name(name)))
    }

    /// Sets an explicit file path for the default database on native targets.
    pub fn path(this: Instance<Self>, path: String) -> Instance<Self> {
        push(this, |o| o.steps.push(SQLiteOptionStep::Path(path)))
    }

    /// Sets the base directory where named databases (`<name>.sqlite`) are stored on native
    /// targets.
    pub fn base_dir(this: Instance<Self>, dir: String) -> Instance<Self> {
        push(this, |o| o.steps.push(SQLiteOptionStep::BaseDir(dir)))
    }

    /// Appends a declarative schema migration (`version >= 1`, strictly monotonic) applied to the
    /// default database during startup.
    pub fn migration(
        this: Instance<Self>,
        version: u32,
        name: String,
        sql: String,
    ) -> Instance<Self> {
        push(this, |o| {
            o.steps.push(SQLiteOptionStep::Migration(SqlMigration {
                version,
                name,
                sql,
            }));
        })
    }

    /// Selects the Web (`wasm32`) persistent VFS backend: `"relaxedIdb"` (default; IndexedDB on
    /// main thread without COOP/COEP) or `"opfsSahPool"` (OPFS in a Dedicated Worker).
    #[ts("(mode: WebVfsMode): SQLiteOptions")]
    pub fn web_vfs(this: Instance<Self>, mode: String) -> Result<Instance<Self>, String> {
        let parsed = match mode.as_str() {
            "relaxedIdb" | "relaxed-idb" => WebVfsMode::RelaxedIdb,
            "opfsSahPool" | "opfs-sahpool" | "sahpool" => WebVfsMode::OpfsSahPool,
            other => {
                return Err(format!(
                    "webVfs takes \"relaxedIdb\" or \"opfsSahPool\", not {other:?}"
                ));
            }
        };
        Ok(push(this, |o| {
            o.steps.push(SQLiteOptionStep::WebVfs(parsed))
        }))
    }

    /// Sets an explicit VFS namespace on Web (`wasm32`, e.g. IndexedDB VFS name or OPFS pool
    /// directory).
    pub fn web_vfs_name(this: Instance<Self>, name: String) -> Instance<Self> {
        push(this, |o| o.steps.push(SQLiteOptionStep::WebVfsName(name)))
    }
}
