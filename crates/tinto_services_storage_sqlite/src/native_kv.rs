//! Native (`cfg(not(target_arch = "wasm32"))`) SQLite-backed [`KeyValueStore`] over
//! [`tinto_sqlite_engine::SqliteEngine`].

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use futures::FutureExt as _;
use futures::future::{BoxFuture, LocalBoxFuture};
use nsh_core::prelude::runtime_entered;
use tinto_app::di::{
    AsyncInitializable, StartupInitializable, StartupInitializationContext,
    StartupInitializationResult, StartupInitializationState, StartupServiceType,
};
use tinto_app::services::storage::{
    KeyValueStore, Result, StorageCapabilities, StorageError, StorageSecurityLevel,
};
use tinto_app_nsh::EngineRunner;
use tinto_sqlite_engine::rusqlite::{OptionalExtension as _, params};
use tinto_sqlite_engine::{
    CheckpointMode, CheckpointResult, EngineError, SqliteEngine, SqliteEngineConfig,
    safe_path_combine, validate_database_name,
};

use crate::options::SQLiteKeyValueOptions;

const CREATE_KV_TABLE_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS kv_entries (
    bucket     TEXT NOT NULL,
    key        TEXT NOT NULL,
    value      BLOB NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (bucket, key)
) WITHOUT ROWID;
"#;

/// Persistent SQLite-backed [`KeyValueStore`] on native targets (Windows, macOS, Linux, iOS,
/// Android) using [`SqliteEngine`] in WAL mode with coalescable writes.
pub struct SQLiteKeyValueStore {
    options: SQLiteKeyValueOptions,
    runner: Option<EngineRunner>,
    engine: Arc<Mutex<Option<SqliteEngine>>>,
}

impl SQLiteKeyValueStore {
    /// Creates a store configured by `options`, resolving NSH's `data_dir()` via `runner` during
    /// startup initialization when no explicit `path` is given.
    pub(crate) fn new(options: SQLiteKeyValueOptions, runner: Option<EngineRunner>) -> Self {
        Self {
            options,
            runner,
            engine: Arc::new(Mutex::new(None)),
        }
    }

    /// Opens a standalone [`SQLiteKeyValueStore`] immediately with `options` (requires an explicit
    /// `path`, `in_memory(true)`, or an active NSH runtime with a `data_dir()`).
    pub async fn open(options: SQLiteKeyValueOptions) -> Result<Self> {
        let store = Self::new(options, None);
        store.ensure_open().await?;
        Ok(store)
    }

    /// Runs `PRAGMA wal_checkpoint(mode)` against the underlying SQLite database.
    pub async fn checkpoint(&self, mode: CheckpointMode) -> Result<CheckpointResult> {
        let engine = self.ensure_open().await?;
        engine.checkpoint(mode).await.map_err(map_engine_error)
    }

    /// Runs `VACUUM` against the underlying SQLite database.
    pub async fn vacuum(&self) -> Result<()> {
        let engine = self.ensure_open().await?;
        engine.vacuum().await.map_err(map_engine_error)
    }

    /// Drains pending operations and closes the underlying SQLite worker thread.
    pub async fn shutdown(&self) -> Result<()> {
        let engine = {
            let mut guard = self.engine.lock().map_err(|_| StorageError::Poisoned)?;
            guard.take()
        };
        if let Some(engine) = engine {
            engine.shutdown().await.map_err(map_engine_error)?;
        }
        Ok(())
    }

    pub(crate) async fn ensure_open(&self) -> Result<SqliteEngine> {
        {
            let guard = self.engine.lock().map_err(|_| StorageError::Poisoned)?;
            if let Some(engine) = guard.as_ref() {
                return Ok(engine.clone());
            }
        }

        let config = self.build_engine_config().await?;
        let opened = SqliteEngine::open(config).map_err(map_engine_error)?;
        opened
            .execute_exclusive(|conn| {
                conn.execute_batch(CREATE_KV_TABLE_SQL)?;
                Ok(())
            })
            .await
            .map_err(map_engine_error)?;

        let existing = {
            let mut guard = self.engine.lock().map_err(|_| StorageError::Poisoned)?;
            if let Some(current) = guard.as_ref() {
                Some(current.clone())
            } else {
                *guard = Some(opened.clone());
                None
            }
        };

        if let Some(current) = existing {
            let _ = opened.shutdown().await;
            Ok(current)
        } else {
            Ok(opened)
        }
    }

    async fn build_engine_config(&self) -> Result<SqliteEngineConfig> {
        if self.options.in_memory {
            return Ok(SqliteEngineConfig::in_memory().with_thread_name("tinto-sqlite-kv-mem"));
        }
        let path = resolve_db_path(
            self.options.path.as_ref(),
            self.options.resolved_file_name(),
            self.runner.as_ref(),
        )
        .await?;
        Ok(SqliteEngineConfig::file(path).with_thread_name("tinto-sqlite-kv"))
    }
}

impl KeyValueStore for SQLiteKeyValueStore {
    fn capabilities(&self) -> StorageCapabilities {
        StorageCapabilities {
            persistent: !self.options.in_memory,
            secure: false,
            security_level: StorageSecurityLevel::None,
            hardware_backed: false,
        }
    }

    fn get(&self, bucket: String, key: String) -> BoxFuture<'_, Result<Option<Vec<u8>>>> {
        async move {
            let engine = self.ensure_open().await?;
            engine
                .read(move |conn| {
                    let mut stmt = conn.prepare_cached(
                        "SELECT value FROM kv_entries WHERE bucket = ?1 AND key = ?2",
                    )?;
                    let value = stmt
                        .query_row(params![bucket, key], |row| row.get::<_, Vec<u8>>(0))
                        .optional()?;
                    Ok(value)
                })
                .await
                .map_err(map_engine_error)
        }
        .boxed()
    }

    fn set(&self, bucket: String, key: String, value: Vec<u8>) -> BoxFuture<'_, Result<()>> {
        async move {
            let engine = self.ensure_open().await?;
            let now = unix_millis();
            engine
                .write(move |conn| {
                    let mut stmt = conn.prepare_cached(
                        "INSERT INTO kv_entries (bucket, key, value, updated_at) \
                         VALUES (?1, ?2, ?3, ?4) \
                         ON CONFLICT(bucket, key) DO UPDATE SET \
                             value = excluded.value, \
                             updated_at = excluded.updated_at",
                    )?;
                    stmt.execute(params![bucket, key, value, now])?;
                    Ok(())
                })
                .await
                .map_err(map_engine_error)
        }
        .boxed()
    }

    fn remove(&self, bucket: String, key: String) -> BoxFuture<'_, Result<bool>> {
        async move {
            let engine = self.ensure_open().await?;
            engine
                .write(move |conn| {
                    let mut stmt = conn
                        .prepare_cached("DELETE FROM kv_entries WHERE bucket = ?1 AND key = ?2")?;
                    let affected = stmt.execute(params![bucket, key])?;
                    Ok(affected > 0)
                })
                .await
                .map_err(map_engine_error)
        }
        .boxed()
    }

    fn keys(&self, bucket: String) -> BoxFuture<'_, Result<Vec<String>>> {
        async move {
            let engine = self.ensure_open().await?;
            engine
                .read(move |conn| {
                    let mut stmt = conn.prepare_cached(
                        "SELECT key FROM kv_entries WHERE bucket = ?1 ORDER BY key ASC",
                    )?;
                    let mut rows = stmt.query(params![bucket])?;
                    let mut keys = Vec::new();
                    while let Some(row) = rows.next()? {
                        keys.push(row.get::<_, String>(0)?);
                    }
                    Ok(keys)
                })
                .await
                .map_err(map_engine_error)
        }
        .boxed()
    }

    fn clear(&self, bucket: String) -> BoxFuture<'_, Result<()>> {
        async move {
            let engine = self.ensure_open().await?;
            engine
                .write(move |conn| {
                    let mut stmt =
                        conn.prepare_cached("DELETE FROM kv_entries WHERE bucket = ?1")?;
                    stmt.execute(params![bucket])?;
                    Ok(())
                })
                .await
                .map_err(map_engine_error)
        }
        .boxed()
    }
}

/// Startup initializer for [`SQLiteKeyValueStore`], keyed by `dyn KeyValueStore` so downstream
/// services (`InputMapService`, `HistoryService`, etc.) wait until the database is open and ready.
pub(crate) struct SQLiteKeyValueStartup {
    store: Arc<SQLiteKeyValueStore>,
    initialization: StartupInitializationState,
}

impl SQLiteKeyValueStartup {
    pub(crate) fn new(store: Arc<SQLiteKeyValueStore>) -> Self {
        Self {
            store,
            initialization: StartupInitializationState::default(),
        }
    }
}

impl AsyncInitializable for SQLiteKeyValueStartup {
    fn is_initialized(&self) -> bool {
        self.initialization.is_initialized()
    }

    fn initialize(
        &self,
        _context: StartupInitializationContext,
    ) -> LocalBoxFuture<'static, StartupInitializationResult> {
        let store = Arc::clone(&self.store);
        let initialization = self.initialization.clone();
        async move {
            store
                .ensure_open()
                .await
                .map_err(|error| error.to_string())?;
            initialization.mark_initialized();
            Ok(())
        }
        .boxed_local()
    }
}

impl StartupInitializable for SQLiteKeyValueStartup {
    fn startup_service_type(&self) -> Option<StartupServiceType> {
        Some(StartupServiceType::of::<dyn KeyValueStore>())
    }
}

pub(crate) async fn resolve_db_path(
    explicit_path: Option<&PathBuf>,
    file_name: &str,
    runner: Option<&EngineRunner>,
) -> Result<PathBuf> {
    if let Some(path) = explicit_path {
        if path.as_os_str().is_empty() {
            return Err(StorageError::Backend(
                "configured SQLite database path is empty".into(),
            ));
        }
        return Ok(path.clone());
    }

    let validated_name = validate_database_name(file_name)
        .map_err(|error| StorageError::Backend(format!("invalid SQLite filename: {error}")))?;
    let data_dir = resolve_nsh_data_dir(runner).await?;
    safe_path_combine(&data_dir, &validated_name)
        .map_err(|error| StorageError::Backend(format!("invalid SQLite database path: {error}")))
}

pub(crate) async fn resolve_nsh_data_dir(runner: Option<&EngineRunner>) -> Result<PathBuf> {
    let dir = if runtime_entered() && runner.is_none_or(EngineRunner::is_engine_thread) {
        nsh_core::element::data_dir()
    } else if let Some(runner) = runner {
        runner
            .run(|| async { nsh_core::element::data_dir() })
            .await
            .map_err(|error| StorageError::Backend(format!("engine runner failed: {error}")))?
    } else {
        None
    };

    dir.ok_or_else(|| {
        StorageError::Backend(
            "NSH app data directory is unavailable; configure an explicit path in options".into(),
        )
    })
}

pub(crate) async fn resolve_nsh_app_id(runner: Option<&EngineRunner>) -> Option<String> {
    let info = if runtime_entered() && runner.is_none_or(EngineRunner::is_engine_thread) {
        nsh_core::element::app_info()
    } else if let Some(runner) = runner {
        runner
            .run(|| async { nsh_core::element::app_info() })
            .await
            .ok()
            .flatten()
    } else {
        None
    };
    info.and_then(|info| info.id)
        .filter(|id| !id.trim().is_empty())
}

pub(crate) fn unix_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
        .unwrap_or(0)
}

pub(crate) fn map_engine_error(error: EngineError) -> StorageError {
    StorageError::Backend(error.to_string())
}
