//! Native relational SQLite storage backend backed by [`tinto_sqlite_engine::SqliteEngine`].
//!
//! Each opened database owns one dedicated SQLite worker thread with WAL mode, `busy_timeout`,
//! `foreign_keys = ON`, and `prepare_cached` statements.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use futures::FutureExt as _;
use futures::future::{BoxFuture, LocalBoxFuture};
use nsh_core::prelude::runtime_entered;
use tinto_app::di::{
    AsyncInitializable, StartupInitializable, StartupInitializationContext,
    StartupInitializationResult, StartupInitializationState, StartupServiceType,
};
use tinto_app::services::sqlite::{
    Result as SqlResult, SQLiteStorage, SqlError, SqlExecResult, SqlMigration, SqlRow,
    SqlStatement, SqlValue,
};
use tinto_app_nsh::EngineRunner;
use tinto_sqlite_engine::rusqlite::{
    self, Connection,
    types::{ToSqlOutput, ValueRef},
};
use tinto_sqlite_engine::{
    CheckpointMode, EngineError, SqliteEngine, SqliteEngineConfig, safe_path_combine,
    validate_database_name,
};

use crate::migrations::validate_migrations;
use crate::options::{DEFAULT_DATABASE_NAME, SQLiteStorageOptions};

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

struct OpenedDb {
    engine: SqliteEngine,
}

/// Native multi-database relational [`SQLiteStorage`] backed by [`SqliteEngine`].
pub struct NativeSQLiteStorage {
    options: SQLiteStorageOptions,
    in_memory: bool,
    runner: Option<EngineRunner>,
    resolved_data_dir: Mutex<Option<PathBuf>>,
    databases: Mutex<HashMap<String, OpenedDb>>,
}

impl NativeSQLiteStorage {
    /// Creates a new persistent or `:memory:` relational SQLite storage service.
    pub fn new(
        options: SQLiteStorageOptions,
        in_memory: bool,
        runner: Option<EngineRunner>,
    ) -> Self {
        Self {
            options,
            in_memory,
            runner,
            resolved_data_dir: Mutex::new(None),
            databases: Mutex::new(HashMap::new()),
        }
    }

    /// Returns the configured default database name.
    pub fn default_database_name(&self) -> &str {
        self.options.resolved_default_name()
    }

    /// Resolves NSH's `data_dir()` on the engine thread if needed and caches it.
    async fn ensure_data_dir(&self) {
        if self.in_memory || self.options.base_dir.is_some() || self.options.path.is_some() {
            return;
        }
        if lock(&self.resolved_data_dir).is_some() {
            return;
        }
        let dir = if runtime_entered() {
            nsh_core::element::data_dir()
        } else if let Some(runner) = &self.runner {
            runner
                .run(|| async { nsh_core::element::data_dir() })
                .await
                .ok()
                .flatten()
        } else {
            None
        };
        if let Some(dir) = dir {
            *lock(&self.resolved_data_dir) = Some(dir);
        }
    }

    /// Resolves the [`SqliteEngineConfig`] for opening database `name`.
    fn engine_config(&self, name: &str) -> SqlResult<SqliteEngineConfig> {
        let valid =
            validate_database_name(name).map_err(|err| SqlError::InvalidName(err.to_string()))?;
        if self.in_memory {
            return Ok(SqliteEngineConfig::in_memory()
                .with_thread_name(format!("tinto-sqlite-mem-{valid}")));
        }

        if valid == self.options.resolved_default_name()
            && let Some(explicit_path) = &self.options.path
        {
            if explicit_path.trim().is_empty() {
                return Err(SqlError::InvalidName(
                    "configured SQLite database path cannot be empty".into(),
                ));
            }
            return Ok(SqliteEngineConfig::file(PathBuf::from(explicit_path))
                .with_thread_name(format!("tinto-sqlite-{valid}")));
        }

        let base_dir = self.resolve_base_dir()?;
        let filename = database_filename(&valid);
        let db_path = safe_path_combine(&base_dir, &filename)
            .map_err(|err| SqlError::InvalidName(err.to_string()))?;
        Ok(SqliteEngineConfig::file(db_path).with_thread_name(format!("tinto-sqlite-{valid}")))
    }

    fn resolve_base_dir(&self) -> SqlResult<PathBuf> {
        if let Some(base) = &self.options.base_dir
            && !base.trim().is_empty()
        {
            return Ok(PathBuf::from(base));
        }
        if let Some(explicit) = &self.options.path
            && let Some(parent) = Path::new(explicit).parent()
            && !parent.as_os_str().is_empty()
        {
            return Ok(parent.to_path_buf());
        }
        if let Some(cached) = lock(&self.resolved_data_dir).clone() {
            return Ok(cached);
        }
        if runtime_entered()
            && let Some(dir) = nsh_core::element::data_dir()
        {
            *lock(&self.resolved_data_dir) = Some(dir.clone());
            return Ok(dir);
        }
        Err(SqlError::Backend(
            "no SQLite base directory available: set options.path(...) or options.base_dir(...), \
             or run inside an NSH host with a data directory"
                .into(),
        ))
    }

    /// Resolves an open [`SqliteEngine`] by database name, falling back to the configured default
    /// database name when the caller passes `"default"` and no database literally named
    /// `"default"` is open.
    fn get_engine(&self, db: &str) -> SqlResult<(String, SqliteEngine)> {
        let dbs = lock(&self.databases);
        if let Some(opened) = dbs.get(db) {
            if opened.engine.is_closed() {
                return Err(SqlError::Closed(db.to_owned()));
            }
            return Ok((db.to_owned(), opened.engine.clone()));
        }
        let configured_default = self.options.resolved_default_name();
        if db == DEFAULT_DATABASE_NAME
            && configured_default != DEFAULT_DATABASE_NAME
            && let Some(opened) = dbs.get(configured_default)
        {
            if opened.engine.is_closed() {
                return Err(SqlError::Closed(configured_default.to_owned()));
            }
            return Ok((configured_default.to_owned(), opened.engine.clone()));
        }
        Err(SqlError::NotOpen(db.to_owned()))
    }

    /// Opens the configured default database and applies startup migrations.
    pub(crate) async fn initialize_default(&self) -> SqlResult<()> {
        self.options.validate()?;
        self.ensure_data_dir().await;
        let name = self.options.resolved_default_name().to_owned();
        let migrations = self.options.migrations.clone();
        self.open(name, migrations).await
    }
}

impl Drop for NativeSQLiteStorage {
    fn drop(&mut self) {
        let engines: Vec<SqliteEngine> = lock(&self.databases)
            .drain()
            .map(|(_, db)| db.engine)
            .collect();
        for engine in engines {
            let _ = engine.shutdown_blocking();
        }
    }
}

impl SQLiteStorage for NativeSQLiteStorage {
    fn open(&self, name: String, migrations: Vec<SqlMigration>) -> BoxFuture<'_, SqlResult<()>> {
        async move {
            let valid = validate_database_name(&name)
                .map_err(|err| SqlError::InvalidName(err.to_string()))?;
            validate_migrations(&migrations)?;
            self.ensure_data_dir().await;

            let existing = {
                let dbs = lock(&self.databases);
                dbs.get(&valid)
                    .filter(|opened| !opened.engine.is_closed())
                    .map(|opened| opened.engine.clone())
            };

            let (engine, newly_opened) = match existing {
                Some(engine) => (engine, false),
                None => {
                    let config = self.engine_config(&valid)?;
                    let opened = SqliteEngine::open(config)
                        .map_err(|err| SqlError::Backend(err.to_string()))?;
                    (opened, true)
                }
            };

            if let Err(err) = apply_migrations(&engine, migrations, &valid).await {
                if newly_opened {
                    let _ = engine.shutdown().await;
                }
                return Err(err);
            }

            if newly_opened {
                let replaced = {
                    let mut dbs = lock(&self.databases);
                    if let Some(current) = dbs.get(&valid)
                        && !current.engine.is_closed()
                    {
                        Some(engine)
                    } else {
                        dbs.insert(valid, OpenedDb { engine });
                        None
                    }
                };
                if let Some(duplicate) = replaced {
                    let _ = duplicate.shutdown().await;
                }
            }

            Ok(())
        }
        .boxed()
    }

    fn execute(
        &self,
        db: String,
        sql: String,
        params: Vec<SqlValue>,
    ) -> BoxFuture<'_, SqlResult<SqlExecResult>> {
        let lookup = self.get_engine(&db);
        async move {
            let (resolved_name, engine) = lookup?;
            engine
                .write(move |conn| {
                    let mut stmt = conn.prepare_cached(&sql)?;
                    let rows_affected = stmt.execute(rusqlite::params_from_iter(
                        params.iter().map(to_rusqlite_value),
                    ))? as u64;
                    let last_insert_row_id = conn.last_insert_rowid();
                    Ok(SqlExecResult {
                        rows_affected,
                        last_insert_row_id,
                    })
                })
                .await
                .map_err(|err| map_engine_error(err, &resolved_name))
        }
        .boxed()
    }

    fn query(
        &self,
        db: String,
        sql: String,
        params: Vec<SqlValue>,
    ) -> BoxFuture<'_, SqlResult<Vec<SqlRow>>> {
        let lookup = self.get_engine(&db);
        async move {
            let (resolved_name, engine) = lookup?;
            engine
                .read(move |conn| query_rows(conn, &sql, &params, None))
                .await
                .map_err(|err| map_engine_error(err, &resolved_name))
        }
        .boxed()
    }

    fn query_one(
        &self,
        db: String,
        sql: String,
        params: Vec<SqlValue>,
    ) -> BoxFuture<'_, SqlResult<Option<SqlRow>>> {
        let lookup = self.get_engine(&db);
        async move {
            let (resolved_name, engine) = lookup?;
            let mut rows = engine
                .read(move |conn| query_rows(conn, &sql, &params, Some(1)))
                .await
                .map_err(|err| map_engine_error(err, &resolved_name))?;
            Ok(rows.pop())
        }
        .boxed()
    }

    fn execute_batch(
        &self,
        db: String,
        statements: Vec<SqlStatement>,
    ) -> BoxFuture<'_, SqlResult<Vec<SqlExecResult>>> {
        let lookup = self.get_engine(&db);
        async move {
            let (resolved_name, engine) = lookup?;
            if statements.is_empty() {
                return Ok(Vec::new());
            }
            engine
                .execute_exclusive(move |conn| Ok(run_batch_tx(conn, &statements)))
                .await
                .map_err(|err| map_engine_error(err, &resolved_name))?
        }
        .boxed()
    }

    fn checkpoint(&self, db: String) -> BoxFuture<'_, SqlResult<()>> {
        let lookup = self.get_engine(&db);
        async move {
            let (resolved_name, engine) = lookup?;
            engine
                .checkpoint(CheckpointMode::Truncate)
                .await
                .map_err(|err| map_engine_error(err, &resolved_name))?;
            Ok(())
        }
        .boxed()
    }

    fn vacuum(&self, db: String) -> BoxFuture<'_, SqlResult<()>> {
        let lookup = self.get_engine(&db);
        async move {
            let (resolved_name, engine) = lookup?;
            engine
                .vacuum()
                .await
                .map_err(|err| map_engine_error(err, &resolved_name))
        }
        .boxed()
    }

    fn close(&self, db: String) -> BoxFuture<'_, SqlResult<()>> {
        let removed = {
            let mut dbs = lock(&self.databases);
            if let Some(opened) = dbs.remove(&db) {
                Ok((db.clone(), opened))
            } else {
                let configured_default = self.options.resolved_default_name();
                if db == DEFAULT_DATABASE_NAME
                    && configured_default != DEFAULT_DATABASE_NAME
                    && let Some(opened) = dbs.remove(configured_default)
                {
                    Ok((configured_default.to_owned(), opened))
                } else {
                    Err(SqlError::NotOpen(db))
                }
            }
        };
        async move {
            let (resolved_name, opened) = removed?;
            opened
                .engine
                .shutdown()
                .await
                .map_err(|err| map_engine_error(err, &resolved_name))
        }
        .boxed()
    }
}

/// Startup service that opens the configured default SQLite database and applies its startup
/// migrations when the app starts.
pub(crate) struct SQLiteStartup {
    storage: Arc<NativeSQLiteStorage>,
    initialization: StartupInitializationState,
}

impl SQLiteStartup {
    pub(crate) fn new(storage: Arc<NativeSQLiteStorage>) -> Self {
        Self {
            storage,
            initialization: StartupInitializationState::default(),
        }
    }
}

impl AsyncInitializable for SQLiteStartup {
    fn is_initialized(&self) -> bool {
        self.initialization.is_initialized()
    }

    fn initialize(
        &self,
        _context: StartupInitializationContext,
    ) -> LocalBoxFuture<'static, StartupInitializationResult> {
        let storage = Arc::clone(&self.storage);
        let initialization = self.initialization.clone();
        async move {
            storage
                .initialize_default()
                .await
                .map_err(|err| err.to_string())?;
            initialization.mark_initialized();
            Ok(())
        }
        .boxed_local()
    }
}

impl StartupInitializable for SQLiteStartup {
    fn startup_service_type(&self) -> Option<StartupServiceType> {
        Some(StartupServiceType::of::<dyn SQLiteStorage>())
    }
}

fn database_filename(name: &str) -> String {
    if name.ends_with(".sqlite") || name.ends_with(".db") {
        name.to_owned()
    } else {
        format!("{name}.sqlite")
    }
}

async fn apply_migrations(
    engine: &SqliteEngine,
    migrations: Vec<SqlMigration>,
    db_name: &str,
) -> SqlResult<()> {
    if migrations.is_empty() {
        return Ok(());
    }
    engine
        .execute_exclusive(move |conn| Ok(run_migrations_tx(conn, &migrations)))
        .await
        .map_err(|err| map_engine_error(err, db_name))?
}

fn run_migrations_tx(conn: &Connection, migrations: &[SqlMigration]) -> SqlResult<()> {
    conn.execute_batch("BEGIN IMMEDIATE")
        .map_err(|err| SqlError::Transaction(format!("failed to begin migration tx: {err}")))?;

    let outcome = (|| -> SqlResult<()> {
        let raw_version: i64 = conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|err| {
                SqlError::Transaction(format!("failed to read PRAGMA user_version: {err}"))
            })?;
        let current_version = u32::try_from(raw_version).unwrap_or(0);

        for migration in migrations {
            if migration.version <= current_version {
                continue;
            }
            conn.execute_batch(&migration.sql)
                .map_err(|err| SqlError::MigrationFailed {
                    version: migration.version,
                    name: migration.name.clone(),
                    message: err.to_string(),
                })?;
            conn.execute_batch(&format!("PRAGMA user_version = {};", migration.version))
                .map_err(|err| SqlError::MigrationFailed {
                    version: migration.version,
                    name: migration.name.clone(),
                    message: format!("failed to update PRAGMA user_version: {err}"),
                })?;
        }
        Ok(())
    })();

    match outcome {
        Ok(()) => {
            if let Err(err) = conn.execute_batch("COMMIT") {
                let _ = conn.execute_batch("ROLLBACK");
                return Err(SqlError::Transaction(format!(
                    "failed to commit migrations: {err}"
                )));
            }
            Ok(())
        }
        Err(err) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(err)
        }
    }
}

fn run_batch_tx(conn: &Connection, statements: &[SqlStatement]) -> SqlResult<Vec<SqlExecResult>> {
    conn.execute_batch("BEGIN IMMEDIATE")
        .map_err(|err| SqlError::Transaction(format!("failed to begin batch tx: {err}")))?;

    let mut results = Vec::with_capacity(statements.len());
    for statement in statements {
        let exec_res = (|| -> std::result::Result<SqlExecResult, rusqlite::Error> {
            let mut stmt = conn.prepare_cached(&statement.sql)?;
            let rows_affected = stmt.execute(rusqlite::params_from_iter(
                statement.params.iter().map(to_rusqlite_value),
            ))? as u64;
            let last_insert_row_id = conn.last_insert_rowid();
            Ok(SqlExecResult {
                rows_affected,
                last_insert_row_id,
            })
        })();
        match exec_res {
            Ok(res) => results.push(res),
            Err(err) => {
                let _ = conn.execute_batch("ROLLBACK");
                return Err(SqlError::Query(err.to_string()));
            }
        }
    }

    if let Err(err) = conn.execute_batch("COMMIT") {
        let _ = conn.execute_batch("ROLLBACK");
        return Err(SqlError::Transaction(format!(
            "failed to commit batch tx: {err}"
        )));
    }

    Ok(results)
}

fn query_rows(
    conn: &Connection,
    sql: &str,
    params: &[SqlValue],
    limit: Option<usize>,
) -> tinto_sqlite_engine::Result<Vec<SqlRow>> {
    let mut stmt = conn.prepare_cached(sql)?;
    let col_names: Vec<String> = stmt.column_names().into_iter().map(str::to_owned).collect();
    let mut rows = stmt.query(rusqlite::params_from_iter(
        params.iter().map(to_rusqlite_value),
    ))?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let mut map = BTreeMap::new();
        for (idx, col) in col_names.iter().enumerate() {
            let value = from_rusqlite_value(row.get_ref(idx)?);
            map.insert(col.clone(), value);
        }
        out.push(map);
        if let Some(max) = limit
            && out.len() >= max
        {
            break;
        }
    }
    Ok(out)
}

fn to_rusqlite_value(value: &SqlValue) -> ToSqlOutput<'_> {
    match value {
        SqlValue::Null => ToSqlOutput::Borrowed(ValueRef::Null),
        SqlValue::Integer(i) => ToSqlOutput::Borrowed(ValueRef::Integer(*i)),
        SqlValue::Real(f) => ToSqlOutput::Borrowed(ValueRef::Real(*f)),
        SqlValue::Text(s) => ToSqlOutput::Borrowed(ValueRef::Text(s.as_bytes())),
        SqlValue::Blob(b) => ToSqlOutput::Borrowed(ValueRef::Blob(b.as_slice())),
    }
}

fn from_rusqlite_value(value: ValueRef<'_>) -> SqlValue {
    match value {
        ValueRef::Null => SqlValue::Null,
        ValueRef::Integer(i) => SqlValue::Integer(i),
        ValueRef::Real(f) => SqlValue::Real(f),
        ValueRef::Text(bytes) => SqlValue::Text(String::from_utf8_lossy(bytes).into_owned()),
        ValueRef::Blob(bytes) => SqlValue::Blob(bytes.to_vec()),
    }
}

fn map_engine_error(error: EngineError, db_name: &str) -> SqlError {
    match error {
        EngineError::Security(err) => SqlError::InvalidName(err.to_string()),
        EngineError::Sqlite(err) => SqlError::Query(err.to_string()),
        EngineError::Transaction(msg) => SqlError::Transaction(msg),
        EngineError::Closed => SqlError::Closed(db_name.to_owned()),
        EngineError::WorkerExited => SqlError::Closed(format!("{db_name}: SQLite worker exited")),
        EngineError::Io(err) => SqlError::Backend(err.to_string()),
        EngineError::Custom(msg) => SqlError::Backend(msg),
    }
}
