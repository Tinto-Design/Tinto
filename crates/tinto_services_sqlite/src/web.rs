//! Web (`wasm32`) relational SQLite storage backend backed by `sqlite-wasm-rs` +
//! `sqlite-wasm-vfs`.
//!
//! # Browser Persistence Semantics
//!
//! - **In-memory mode** (`add_in_memory_sqlite_storage` / `addInMemorySQLiteStorage`): opens real
//!   SQLite `:memory:` connections using `sqlite-wasm-rs`'s built-in `MemoryVFS`. Zero browser
//!   storage is touched.
//! - **Persistent mode — `WebVfsMode::RelaxedIdb`** *(default)*: installs `sqlite-wasm-vfs`'s
//!   `relaxed-idb` IndexedDB VFS. Works directly on the browser main thread without `COOP`/`COEP`
//!   cross-origin isolation headers. Database pages are preloaded into memory on open and flushed
//!   asynchronously to IndexedDB on commit (relaxed durability). Do not open the same database
//!   from multiple tabs simultaneously without coordinating through a SharedWorker.
//! - **Persistent mode — `WebVfsMode::OpfsSahPool`**: installs `sqlite-wasm-vfs`'s `opfs-sahpool`
//!   VFS using OPFS `FileSystemSyncAccessHandle`. Provides full synchronous durability without
//!   `COOP`/`COEP` headers, but only runs inside a Dedicated Worker.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use futures::FutureExt as _;
use futures::future::{BoxFuture, LocalBoxFuture};
use sqlite_wasm_rs::WasmOsCallback;
use sqlite_wasm_vfs::relaxed_idb::{RelaxedIdbCfgBuilder, install as install_relaxed_idb_vfs};
use sqlite_wasm_vfs::sahpool::{OpfsSAHPoolCfgBuilder, install as install_opfs_sahpool_vfs};
use tinto_app::di::{
    AsyncInitializable, StartupInitializable, StartupInitializationContext,
    StartupInitializationResult, StartupInitializationState, StartupServiceType,
};
use tinto_app::services::sqlite::{
    Result as SqlResult, SQLiteStorage, SqlError, SqlExecResult, SqlMigration, SqlRow,
    SqlStatement, SqlValue,
};
use tinto_sqlite_engine::validate_database_name;

use crate::migrations::validate_migrations;
use crate::options::{DEFAULT_DATABASE_NAME, SQLiteStorageOptions, WebVfsMode};

/// Minimal, audited C-API wrapper over `sqlite-wasm-rs`.
///
/// `sqlite-wasm-rs` exposes raw `libsqlite3` `extern "C"` bindings without a safe Rust wrapper;
/// every `unsafe` call in this crate is isolated to this module and paired with RAII guards
/// (`WebConnection` / `WebStatement`) and explicit `// SAFETY:` invariants.
#[allow(unsafe_code)]
mod ffi {
    use std::collections::BTreeMap;
    use std::ffi::{CStr, CString, c_char, c_int, c_void};
    use std::ptr;

    use sqlite_wasm_rs as raw;
    use tinto_app::services::sqlite::{
        Result as SqlResult, SqlError, SqlExecResult, SqlRow, SqlValue,
    };

    /// Owned SQLite database connection on `wasm32`.
    pub(super) struct WebConnection {
        db: *mut raw::sqlite3,
    }

    // SAFETY: On `wasm32-unknown-unknown` (single-threaded Wasm), `WebConnection` is only ever
    // accessed on the single Wasm thread and is additionally synchronized behind a `Mutex`.
    unsafe impl Send for WebConnection {}

    impl Drop for WebConnection {
        fn drop(&mut self) {
            if !self.db.is_null() {
                // SAFETY: `self.db` is a valid non-null handle returned by `sqlite3_open_v2` and
                // has not been closed yet; `sqlite3_close` releases it after all statements have
                // been finalized by `WebStatement::drop`.
                unsafe {
                    raw::sqlite3_close(self.db);
                }
                self.db = ptr::null_mut();
            }
        }
    }

    struct WebStatement {
        stmt: *mut raw::sqlite3_stmt,
    }

    impl Drop for WebStatement {
        fn drop(&mut self) {
            if !self.stmt.is_null() {
                // SAFETY: `self.stmt` was initialized by `sqlite3_prepare_v2` and is finalized
                // exactly once here.
                unsafe {
                    raw::sqlite3_finalize(self.stmt);
                }
                self.stmt = ptr::null_mut();
            }
        }
    }

    impl WebConnection {
        pub(super) fn open(
            filename: &str,
            flags: c_int,
            vfs_name: Option<&str>,
        ) -> SqlResult<Self> {
            let c_name = CString::new(filename)
                .map_err(|_| SqlError::InvalidName("database name contains NUL byte".into()))?;
            let c_vfs = match vfs_name {
                Some(vfs) => Some(
                    CString::new(vfs)
                        .map_err(|_| SqlError::Backend("VFS name contains NUL byte".into()))?,
                ),
                None => None,
            };
            let vfs_ptr = c_vfs.as_ref().map_or(ptr::null(), |s| s.as_ptr());
            let mut db: *mut raw::sqlite3 = ptr::null_mut();

            // SAFETY: `c_name` and optional `c_vfs` are valid NUL-terminated C strings for the
            // duration of the call; `db` is a valid stack out-pointer.
            let rc = unsafe { raw::sqlite3_open_v2(c_name.as_ptr(), &mut db, flags, vfs_ptr) };
            if rc != raw::SQLITE_OK {
                let message = if !db.is_null() {
                    let msg = errmsg(db);
                    // SAFETY: `sqlite3_open_v2` may allocate a handle even on error; close it.
                    unsafe {
                        raw::sqlite3_close(db);
                    }
                    msg
                } else {
                    format!("sqlite3_open_v2 failed with code {rc}")
                };
                return Err(SqlError::Backend(message));
            }
            if db.is_null() {
                return Err(SqlError::Backend(
                    "sqlite3_open_v2 returned null handle".into(),
                ));
            }

            let conn = Self { db };
            // SAFETY: `conn.db` is a valid open connection.
            unsafe {
                raw::sqlite3_busy_timeout(conn.db, 5_000);
            }
            conn.exec_batch_sql("PRAGMA foreign_keys = ON;")?;
            Ok(conn)
        }

        pub(super) fn exec_batch_sql(&self, sql: &str) -> SqlResult<()> {
            let c_sql = CString::new(sql)
                .map_err(|_| SqlError::Query("SQL statement contains NUL byte".into()))?;
            let mut err_ptr: *mut c_char = ptr::null_mut();
            // SAFETY: `self.db` is valid, `c_sql` is NUL-terminated, callback is None, and
            // `err_ptr` receives an optional SQLite-allocated error string freed via `sqlite3_free`.
            let rc = unsafe {
                raw::sqlite3_exec(self.db, c_sql.as_ptr(), None, ptr::null_mut(), &mut err_ptr)
            };
            if rc != raw::SQLITE_OK {
                let msg = if !err_ptr.is_null() {
                    // SAFETY: SQLite allocated a NUL-terminated error message at `err_ptr`.
                    let s = unsafe { CStr::from_ptr(err_ptr) }
                        .to_string_lossy()
                        .into_owned();
                    // SAFETY: `err_ptr` was allocated by SQLite's allocator.
                    unsafe {
                        raw::sqlite3_free(err_ptr.cast::<c_void>());
                    }
                    s
                } else {
                    errmsg(self.db)
                };
                return Err(SqlError::Query(msg));
            }
            Ok(())
        }

        pub(super) fn execute(&self, sql: &str, params: &[SqlValue]) -> SqlResult<SqlExecResult> {
            let stmt = self.prepare(sql)?;
            self.bind_params(&stmt, params)?;
            // SAFETY: `stmt.stmt` is prepared and valid.
            let rc = unsafe { raw::sqlite3_step(stmt.stmt) };
            match rc {
                raw::SQLITE_DONE | raw::SQLITE_ROW => {
                    // SAFETY: `self.db` is valid and the statement just completed.
                    let changes = unsafe { raw::sqlite3_changes64(self.db) };
                    let last_id = unsafe { raw::sqlite3_last_insert_rowid(self.db) };
                    Ok(SqlExecResult {
                        rows_affected: u64::try_from(changes).unwrap_or(0),
                        last_insert_row_id: last_id,
                    })
                }
                _ => Err(SqlError::Query(errmsg(self.db))),
            }
        }

        pub(super) fn query(
            &self,
            sql: &str,
            params: &[SqlValue],
            limit: Option<usize>,
        ) -> SqlResult<Vec<SqlRow>> {
            let stmt = self.prepare(sql)?;
            self.bind_params(&stmt, params)?;

            // SAFETY: `stmt.stmt` is prepared and valid.
            let col_count = unsafe { raw::sqlite3_column_count(stmt.stmt) };
            let mut col_names = Vec::with_capacity(usize::try_from(col_count).unwrap_or(0));
            for col in 0..col_count {
                // SAFETY: `col` is within `0..col_count` for `stmt.stmt`.
                let ptr = unsafe { raw::sqlite3_column_name(stmt.stmt, col) };
                let name = if ptr.is_null() {
                    format!("col_{col}")
                } else {
                    // SAFETY: `sqlite3_column_name` returns a valid NUL-terminated UTF-8 string
                    // owned by the statement.
                    unsafe { CStr::from_ptr(ptr) }
                        .to_string_lossy()
                        .into_owned()
                };
                col_names.push(name);
            }

            let mut out = Vec::new();
            loop {
                // SAFETY: `stmt.stmt` is prepared and valid.
                let rc = unsafe { raw::sqlite3_step(stmt.stmt) };
                match rc {
                    raw::SQLITE_ROW => {
                        let mut row = BTreeMap::new();
                        for (idx, col_name) in col_names.iter().enumerate() {
                            let col = c_int::try_from(idx).unwrap_or(0);
                            let val = read_column(stmt.stmt, col);
                            row.insert(col_name.clone(), val);
                        }
                        out.push(row);
                        if let Some(max) = limit
                            && out.len() >= max
                        {
                            break;
                        }
                    }
                    raw::SQLITE_DONE => break,
                    _ => return Err(SqlError::Query(errmsg(self.db))),
                }
            }
            Ok(out)
        }

        pub(super) fn user_version(&self) -> SqlResult<u32> {
            let rows = self.query("PRAGMA user_version;", &[], Some(1))?;
            let version = rows
                .first()
                .and_then(|row| row.values().next())
                .and_then(|val| match val {
                    SqlValue::Integer(n) => u32::try_from(*n).ok(),
                    _ => None,
                })
                .unwrap_or(0);
            Ok(version)
        }

        pub(super) fn close(mut self) -> SqlResult<()> {
            if self.db.is_null() {
                return Ok(());
            }
            // SAFETY: `self.db` is valid and closed once here before clearing the pointer.
            let rc = unsafe { raw::sqlite3_close(self.db) };
            self.db = ptr::null_mut();
            if rc != raw::SQLITE_OK {
                return Err(SqlError::Backend(format!(
                    "sqlite3_close failed with code {rc}"
                )));
            }
            Ok(())
        }

        fn prepare(&self, sql: &str) -> SqlResult<WebStatement> {
            let len = c_int::try_from(sql.len())
                .map_err(|_| SqlError::Query("SQL statement exceeds maximum length".into()))?;
            let mut stmt: *mut raw::sqlite3_stmt = ptr::null_mut();
            // SAFETY: `self.db` is valid, `sql.as_ptr()` is valid for `len` bytes, and `stmt` is a
            // valid out-pointer.
            let rc = unsafe {
                raw::sqlite3_prepare_v2(
                    self.db,
                    sql.as_ptr().cast::<c_char>(),
                    len,
                    &mut stmt,
                    ptr::null_mut(),
                )
            };
            if rc != raw::SQLITE_OK {
                return Err(SqlError::Query(errmsg(self.db)));
            }
            if stmt.is_null() {
                return Err(SqlError::Query("SQL statement is empty".into()));
            }
            Ok(WebStatement { stmt })
        }

        fn bind_params(&self, stmt: &WebStatement, params: &[SqlValue]) -> SqlResult<()> {
            for (idx, param) in params.iter().enumerate() {
                let pos = c_int::try_from(idx + 1)
                    .map_err(|_| SqlError::Query("too many SQL bind parameters".into()))?;
                // SAFETY: `stmt.stmt` is valid; `SQLITE_TRANSIENT()` tells SQLite to copy any text
                // or blob bytes immediately so Rust slices do not need to outlive the bind call.
                let rc = unsafe {
                    match param {
                        SqlValue::Null => raw::sqlite3_bind_null(stmt.stmt, pos),
                        SqlValue::Integer(i) => raw::sqlite3_bind_int64(stmt.stmt, pos, *i),
                        SqlValue::Real(f) => raw::sqlite3_bind_double(stmt.stmt, pos, *f),
                        SqlValue::Text(s) => {
                            let len = c_int::try_from(s.len()).map_err(|_| {
                                SqlError::Query("text parameter exceeds maximum length".into())
                            })?;
                            raw::sqlite3_bind_text(
                                stmt.stmt,
                                pos,
                                s.as_ptr().cast::<c_char>(),
                                len,
                                raw::SQLITE_TRANSIENT(),
                            )
                        }
                        SqlValue::Blob(b) => {
                            let len = c_int::try_from(b.len()).map_err(|_| {
                                SqlError::Query("blob parameter exceeds maximum length".into())
                            })?;
                            let ptr = if b.is_empty() {
                                ptr::NonNull::<u8>::dangling().as_ptr().cast::<c_void>()
                            } else {
                                b.as_ptr().cast::<c_void>()
                            };
                            raw::sqlite3_bind_blob(
                                stmt.stmt,
                                pos,
                                ptr,
                                len,
                                raw::SQLITE_TRANSIENT(),
                            )
                        }
                    }
                };
                if rc != raw::SQLITE_OK {
                    return Err(SqlError::Query(errmsg(self.db)));
                }
            }
            Ok(())
        }
    }

    fn read_column(stmt: *mut raw::sqlite3_stmt, col: c_int) -> SqlValue {
        // SAFETY: `stmt` is at a valid `SQLITE_ROW` step and `col` is in bounds.
        let kind = unsafe { raw::sqlite3_column_type(stmt, col) };
        match kind {
            raw::SQLITE_NULL => SqlValue::Null,
            raw::SQLITE_INTEGER => {
                // SAFETY: `col` holds an integer value.
                SqlValue::Integer(unsafe { raw::sqlite3_column_int64(stmt, col) })
            }
            raw::SQLITE_FLOAT => {
                // SAFETY: `col` holds a floating-point value.
                SqlValue::Real(unsafe { raw::sqlite3_column_double(stmt, col) })
            }
            raw::SQLITE_TEXT => {
                // SAFETY: `col` holds UTF-8 text; `sqlite3_column_bytes` gives its byte length.
                let ptr = unsafe { raw::sqlite3_column_text(stmt, col) };
                let len = unsafe { raw::sqlite3_column_bytes(stmt, col) };
                if ptr.is_null() || len <= 0 {
                    SqlValue::Text(String::new())
                } else {
                    let bytes =
                        // SAFETY: `ptr` points to `len` valid bytes owned by `stmt` until next step.
                        unsafe { std::slice::from_raw_parts(ptr, usize::try_from(len).unwrap_or(0)) };
                    SqlValue::Text(String::from_utf8_lossy(bytes).into_owned())
                }
            }
            raw::SQLITE_BLOB => {
                // SAFETY: `col` holds a blob; `sqlite3_column_bytes` gives its byte length.
                let ptr = unsafe { raw::sqlite3_column_blob(stmt, col) };
                let len = unsafe { raw::sqlite3_column_bytes(stmt, col) };
                if ptr.is_null() || len <= 0 {
                    SqlValue::Blob(Vec::new())
                } else {
                    let bytes =
                        // SAFETY: `ptr` points to `len` valid bytes owned by `stmt` until next step.
                        unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), usize::try_from(len).unwrap_or(0)) };
                    SqlValue::Blob(bytes.to_vec())
                }
            }
            _ => SqlValue::Null,
        }
    }

    fn errmsg(db: *mut raw::sqlite3) -> String {
        if db.is_null() {
            return "SQLite error (null connection)".into();
        }
        // SAFETY: `db` is a valid sqlite3 connection handle; `sqlite3_errmsg` returns a valid
        // NUL-terminated UTF-8 message string.
        let ptr = unsafe { raw::sqlite3_errmsg(db) };
        if ptr.is_null() {
            "SQLite error".into()
        } else {
            // SAFETY: `ptr` is non-null and NUL-terminated.
            unsafe { CStr::from_ptr(ptr) }
                .to_string_lossy()
                .into_owned()
        }
    }
}

use ffi::WebConnection;

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Web (`wasm32`) multi-database relational [`SQLiteStorage`] backed by `sqlite-wasm-rs` and
/// `sqlite-wasm-vfs`.
pub struct WebSQLiteStorage {
    options: SQLiteStorageOptions,
    in_memory: bool,
    databases: Mutex<HashMap<String, WebConnection>>,
}

impl WebSQLiteStorage {
    /// Creates a new Web relational SQLite storage service.
    pub fn new(options: SQLiteStorageOptions, in_memory: bool) -> Self {
        Self {
            options,
            in_memory,
            databases: Mutex::new(HashMap::new()),
        }
    }

    /// Returns the configured default database name.
    pub fn default_database_name(&self) -> &str {
        self.options.resolved_default_name()
    }

    /// Installs the configured persistent Web VFS (idempotent across calls) and returns its
    /// registered SQLite VFS name (`None` for `:memory:` mode).
    ///
    /// `sqlite-wasm-vfs` futures capture `!Send` browser handles (`JsFuture`, `Rc`, `RefCell`), so
    /// we drive installation via `wasm_bindgen_futures::spawn_local` and await a `Send` oneshot
    /// channel to satisfy `SQLiteStorage`'s `BoxFuture` (`Send`) contract.
    async fn ensure_vfs_installed(&self) -> SqlResult<Option<String>> {
        if self.in_memory {
            return Ok(None);
        }
        let mode = self.options.web_vfs;
        let custom_name = self.options.web_vfs_name.clone();
        let (tx, rx) = futures::channel::oneshot::channel();
        wasm_bindgen_futures::spawn_local(async move {
            let outcome = install_web_vfs(mode, custom_name).await;
            let _ = tx.send(outcome);
        });
        rx.await
            .map_err(|_| SqlError::Backend("Web SQLite VFS initialization task cancelled".into()))?
    }

    fn with_conn<R>(
        &self,
        db: &str,
        work: impl FnOnce(&WebConnection) -> SqlResult<R>,
    ) -> SqlResult<R> {
        let dbs = lock(&self.databases);
        if let Some(conn) = dbs.get(db) {
            return work(conn);
        }
        let configured_default = self.options.resolved_default_name();
        if db == DEFAULT_DATABASE_NAME
            && configured_default != DEFAULT_DATABASE_NAME
            && let Some(conn) = dbs.get(configured_default)
        {
            return work(conn);
        }
        Err(SqlError::NotOpen(db.to_owned()))
    }

    /// Opens the configured default database and applies startup migrations.
    pub(crate) async fn initialize_default(&self) -> SqlResult<()> {
        self.options.validate()?;
        let name = self.options.resolved_default_name().to_owned();
        let migrations = self.options.migrations.clone();
        self.open(name, migrations).await
    }
}

impl SQLiteStorage for WebSQLiteStorage {
    fn open(&self, name: String, migrations: Vec<SqlMigration>) -> BoxFuture<'_, SqlResult<()>> {
        async move {
            let valid = validate_database_name(&name)
                .map_err(|err| SqlError::InvalidName(err.to_string()))?;
            validate_migrations(&migrations)?;

            // Check if already open; if so, apply any pending migrations in-place.
            {
                let dbs = lock(&self.databases);
                if let Some(conn) = dbs.get(&valid) {
                    return run_migrations_tx(conn, &migrations);
                }
            }

            let vfs_name = self.ensure_vfs_installed().await?;
            let (filename, flags) = if self.in_memory {
                (
                    ":memory:".to_owned(),
                    sqlite_wasm_rs::SQLITE_OPEN_READWRITE
                        | sqlite_wasm_rs::SQLITE_OPEN_CREATE
                        | sqlite_wasm_rs::SQLITE_OPEN_MEMORY,
                )
            } else {
                let file = if valid.ends_with(".sqlite") || valid.ends_with(".db") {
                    valid.clone()
                } else {
                    format!("{valid}.sqlite")
                };
                (
                    file,
                    sqlite_wasm_rs::SQLITE_OPEN_READWRITE | sqlite_wasm_rs::SQLITE_OPEN_CREATE,
                )
            };

            let conn = WebConnection::open(&filename, flags, vfs_name.as_deref())?;
            if let Err(err) = run_migrations_tx(&conn, &migrations) {
                let _ = conn.close();
                return Err(err);
            }

            lock(&self.databases).insert(valid, conn);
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
        let result = self.with_conn(&db, |conn| conn.execute(&sql, &params));
        futures::future::ready(result).boxed()
    }

    fn query(
        &self,
        db: String,
        sql: String,
        params: Vec<SqlValue>,
    ) -> BoxFuture<'_, SqlResult<Vec<SqlRow>>> {
        let result = self.with_conn(&db, |conn| conn.query(&sql, &params, None));
        futures::future::ready(result).boxed()
    }

    fn query_one(
        &self,
        db: String,
        sql: String,
        params: Vec<SqlValue>,
    ) -> BoxFuture<'_, SqlResult<Option<SqlRow>>> {
        let result = self.with_conn(&db, |conn| {
            let mut rows = conn.query(&sql, &params, Some(1))?;
            Ok(rows.pop())
        });
        futures::future::ready(result).boxed()
    }

    fn execute_batch(
        &self,
        db: String,
        statements: Vec<SqlStatement>,
    ) -> BoxFuture<'_, SqlResult<Vec<SqlExecResult>>> {
        let result = if statements.is_empty() {
            self.with_conn(&db, |_| Ok(Vec::new()))
        } else {
            self.with_conn(&db, |conn| run_batch_tx(conn, &statements))
        };
        futures::future::ready(result).boxed()
    }

    fn checkpoint(&self, db: String) -> BoxFuture<'_, SqlResult<()>> {
        let result = self.with_conn(&db, |conn| {
            conn.exec_batch_sql("PRAGMA wal_checkpoint(TRUNCATE);")
        });
        futures::future::ready(result).boxed()
    }

    fn vacuum(&self, db: String) -> BoxFuture<'_, SqlResult<()>> {
        let result = self.with_conn(&db, |conn| conn.exec_batch_sql("VACUUM;"));
        futures::future::ready(result).boxed()
    }

    fn close(&self, db: String) -> BoxFuture<'_, SqlResult<()>> {
        let removed = {
            let mut dbs = lock(&self.databases);
            if let Some(conn) = dbs.remove(&db) {
                Ok(conn)
            } else {
                let configured_default = self.options.resolved_default_name();
                if db == DEFAULT_DATABASE_NAME
                    && configured_default != DEFAULT_DATABASE_NAME
                    && let Some(conn) = dbs.remove(configured_default)
                {
                    Ok(conn)
                } else {
                    Err(SqlError::NotOpen(db))
                }
            }
        };
        let result = removed.and_then(WebConnection::close);
        futures::future::ready(result).boxed()
    }
}

/// Startup service that installs the Web VFS, opens the default database, and applies startup
/// migrations when the app starts.
pub(crate) struct SQLiteStartup {
    storage: Arc<WebSQLiteStorage>,
    initialization: StartupInitializationState,
}

impl SQLiteStartup {
    pub(crate) fn new(storage: Arc<WebSQLiteStorage>) -> Self {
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

async fn install_web_vfs(
    mode: WebVfsMode,
    custom_name: Option<String>,
) -> SqlResult<Option<String>> {
    match mode {
        WebVfsMode::RelaxedIdb => {
            let vfs_name = custom_name.unwrap_or_else(|| "relaxed-idb".to_owned());
            let cfg = RelaxedIdbCfgBuilder::new().vfs_name(&vfs_name).build();
            install_relaxed_idb_vfs::<WasmOsCallback>(&cfg, false)
                .await
                .map_err(|err| {
                    SqlError::Backend(format!(
                        "failed to install Web relaxed-idb SQLite VFS '{vfs_name}': {err}"
                    ))
                })?;
            Ok(Some(vfs_name))
        }
        WebVfsMode::OpfsSahPool => {
            let vfs_name = custom_name.unwrap_or_else(|| "opfs-sahpool".to_owned());
            let dir = format!(".{vfs_name}");
            let cfg = OpfsSAHPoolCfgBuilder::new()
                .vfs_name(&vfs_name)
                .directory(&dir)
                .build();
            install_opfs_sahpool_vfs::<WasmOsCallback>(&cfg, false)
                .await
                .map_err(|err| {
                    SqlError::Backend(format!(
                        "failed to install Web opfs-sahpool SQLite VFS '{vfs_name}' \
                         (requires a Dedicated Worker): {err}"
                    ))
                })?;
            Ok(Some(vfs_name))
        }
    }
}

fn run_migrations_tx(conn: &WebConnection, migrations: &[SqlMigration]) -> SqlResult<()> {
    if migrations.is_empty() {
        return Ok(());
    }
    conn.exec_batch_sql("BEGIN IMMEDIATE;")
        .map_err(|err| SqlError::Transaction(format!("failed to begin migration tx: {err}")))?;

    let outcome = (|| -> SqlResult<()> {
        let current_version = conn.user_version()?;
        for migration in migrations {
            if migration.version <= current_version {
                continue;
            }
            conn.exec_batch_sql(&migration.sql)
                .map_err(|err| SqlError::MigrationFailed {
                    version: migration.version,
                    name: migration.name.clone(),
                    message: err.to_string(),
                })?;
            conn.exec_batch_sql(&format!("PRAGMA user_version = {};", migration.version))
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
            if let Err(err) = conn.exec_batch_sql("COMMIT;") {
                let _ = conn.exec_batch_sql("ROLLBACK;");
                return Err(SqlError::Transaction(format!(
                    "failed to commit migrations: {err}"
                )));
            }
            Ok(())
        }
        Err(err) => {
            let _ = conn.exec_batch_sql("ROLLBACK;");
            Err(err)
        }
    }
}

fn run_batch_tx(
    conn: &WebConnection,
    statements: &[SqlStatement],
) -> SqlResult<Vec<SqlExecResult>> {
    conn.exec_batch_sql("BEGIN IMMEDIATE;")
        .map_err(|err| SqlError::Transaction(format!("failed to begin batch tx: {err}")))?;

    let mut results = Vec::with_capacity(statements.len());
    for statement in statements {
        match conn.execute(&statement.sql, &statement.params) {
            Ok(res) => results.push(res),
            Err(err) => {
                let _ = conn.exec_batch_sql("ROLLBACK;");
                return Err(err);
            }
        }
    }

    if let Err(err) = conn.exec_batch_sql("COMMIT;") {
        let _ = conn.exec_batch_sql("ROLLBACK;");
        return Err(SqlError::Transaction(format!(
            "failed to commit batch tx: {err}"
        )));
    }

    Ok(results)
}
