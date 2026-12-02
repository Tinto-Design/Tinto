//! TypeScript contract classes (`SQLiteStorage` and `SQLiteDatabase`) and clean JS primitive ↔
//! `SqlValue` conversions.

use std::collections::BTreeMap;
use std::sync::Arc;

use nsh_core::element::{JsHost, JsIn, JsKind, JsOwned, JsValue, PropError, TsAlias, TsTypes};
use nsh_core::prelude::*;
use tinto_app::services::sqlite::{
    SQLiteStorage as SQLiteStorageTrait, SqlError, SqlExecResult, SqlMigration, SqlRow,
    SqlStatement, SqlValue,
};
use tinto_app_nsh::ts::ServiceClass;

use crate::options::DEFAULT_DATABASE_NAME;

tinto_app_nsh::contract_nsh!(tinto_app::services::sqlite::SQLiteStorage as SQLiteStorageContract);

/// A typed SQL parameter or column value, in TS (contract wire representation).
pub const SQL_VALUE: TsAlias = TsAlias {
    name: "SqlValue",
    ts: "{ type: \"null\" } | { type: \"integer\"; value: number } | { type: \"real\"; value: number } | { type: \"text\"; value: string } | { type: \"blob\"; value: number[] }",
    doc: "Typed SQL parameter or column value matching Rust's `SqlValue`.",
};

/// Ergonomic JS SQL parameter accepted by `SQLiteStorage` and `SQLiteDatabase` methods.
pub const SQL_PARAM: TsAlias = TsAlias {
    name: "SqlParam",
    ts: "null | undefined | boolean | number | string | Uint8Array | SqlValue",
    doc: "SQL parameter value accepted from TS: a JS primitive (`null`, `boolean`, `number`, `string`, `Uint8Array`) or an explicit tagged `SqlValue`.",
};

/// A query result row with column names mapped to JS primitives (`null | number | string | Uint8Array`).
pub const SQL_ROW: TsAlias = TsAlias {
    name: "SqlRow",
    ts: "Record<string, null | number | string | Uint8Array>",
    doc: "Query result row mapping column names to JS values (`null`, `number`, `string`, or `Uint8Array`).",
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

/// A parameterized SQL statement in a batch (contract wire representation), in TS.
pub const SQL_STATEMENT: TsAlias = TsAlias {
    name: "SqlStatement",
    ts: "{ sql: string; params: SqlValue[] }",
    doc: "Parameterized SQL statement inside a batch matching Rust's `SqlStatement`.",
};

/// A parameterized SQL statement accepted by `executeBatch` / `transaction`, in TS.
pub const SQL_BATCH_STATEMENT: TsAlias = TsAlias {
    name: "SqlBatchStatement",
    ts: "{ sql: string; params?: SqlParam[] }",
    doc: "Parameterized SQL statement accepted by `executeBatch` and `transaction` (`params` defaults to `[]`).",
};

/// Web (`wasm32`) persistent VFS backend selection, in TS.
pub const WEB_VFS_MODE: TsAlias = TsAlias {
    name: "WebVfsMode",
    ts: "\"relaxedIdb\" | \"opfsSahPool\"",
    doc: "Persistent SQLite VFS used on Web (`wasm32`): `\"relaxedIdb\"` (IndexedDB, main-thread safe) or `\"opfsSahPool\"` (OPFS, Dedicated Worker only).",
};

/// Maximum exact integer representable in JS IEEE-754 `number` (`2^53 - 1`).
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// JS value adapter converting between JS primitives (`null | boolean | number | string |
/// Uint8Array`) or tagged `SqlValue` objects and Rust's [`SqlValue`].
#[derive(Clone, Debug)]
pub struct JsSqlValue(pub SqlValue);

impl JsValue for JsSqlValue {
    fn ts_type(_types: &mut TsTypes) -> String {
        "SqlParam".into()
    }

    fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
        if value.is_nullish() {
            return Ok(Self(SqlValue::Null));
        }
        if let Some(flag) = value.as_bool() {
            return Ok(Self(SqlValue::Integer(if flag { 1 } else { 0 })));
        }
        if let Some(num) = value.as_number() {
            if num.is_finite()
                && num.fract() == 0.0
                && (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&num)
            {
                return Ok(Self(SqlValue::Integer(num as i64)));
            }
            return Ok(Self(SqlValue::Real(num)));
        }
        if let Some(text) = value.as_string() {
            return Ok(Self(SqlValue::Text(text)));
        }
        if let Some(bytes) = value.as_bytes() {
            return Ok(Self(SqlValue::Blob(bytes)));
        }
        if value.kind() == JsKind::Object {
            let tag = value.field("type")?.get().as_string();
            if let Some(tag) = tag {
                return parse_tagged_sql_value(&tag, value).map(Self);
            }
        }
        Err(value.expected(
            "a SQL parameter (null, boolean, number, string, Uint8Array, or tagged SqlValue)",
        ))
    }

    fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
        match &self.0 {
            SqlValue::Null => Ok(JsOwned::new(host, host.null())),
            SqlValue::Integer(i) => (*i as f64).to_js(host),
            SqlValue::Real(r) => r.to_js(host),
            SqlValue::Text(s) => s.to_js(host),
            SqlValue::Blob(b) => Ok(JsOwned::new(host, host.new_bytes(b)?)),
        }
    }
}

fn parse_tagged_sql_value(tag: &str, obj: JsIn<'_>) -> Result<SqlValue, PropError> {
    match tag {
        "null" => Ok(SqlValue::Null),
        "integer" => {
            let val = obj.field("value")?;
            let num = val
                .get()
                .as_number()
                .ok_or_else(|| val.get().expected("an integer number for SqlValue.value"))?;
            Ok(SqlValue::Integer(num as i64))
        }
        "real" => {
            let val = obj.field("value")?;
            let num = val
                .get()
                .as_number()
                .ok_or_else(|| val.get().expected("a number for SqlValue.value"))?;
            Ok(SqlValue::Real(num))
        }
        "text" => {
            let val = obj.field("value")?;
            let text = val
                .get()
                .as_string()
                .ok_or_else(|| val.get().expected("a string for SqlValue.value"))?;
            Ok(SqlValue::Text(text))
        }
        "blob" => {
            let val = obj.field("value")?;
            let inner = val.get();
            if let Some(bytes) = inner.as_bytes() {
                return Ok(SqlValue::Blob(bytes));
            }
            if let Some(len) = inner.array_len()? {
                let mut bytes = Vec::with_capacity(len);
                for idx in 0..len {
                    let elem = inner.index(idx)?;
                    let byte = elem
                        .get()
                        .as_number()
                        .ok_or_else(|| elem.get().expected("a byte (0..=255)"))?;
                    if !(0.0..=255.0).contains(&byte) || byte.fract() != 0.0 {
                        return Err(elem.get().expected("a byte (0..=255)"));
                    }
                    bytes.push(byte as u8);
                }
                return Ok(SqlValue::Blob(bytes));
            }
            Err(inner.expected("a Uint8Array or number[] for SqlValue blob"))
        }
        other => Err(PropError(format!("unknown SqlValue type {other:?}"))),
    }
}

/// JS row adapter mapping [`SqlRow`] into a plain JS object whose values are JS primitives
/// (`null | number | string | Uint8Array`).
#[derive(Clone, Debug)]
pub struct JsSqlRow(pub SqlRow);

impl JsValue for JsSqlRow {
    fn ts_type(_types: &mut TsTypes) -> String {
        "SqlRow".into()
    }

    fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
        if value.kind() != JsKind::Object {
            return Err(value.expected("a SqlRow object"));
        }
        let mut row = SqlRow::new();
        for key in value.keys()? {
            let field = value.field(&key)?;
            let parsed = JsSqlValue::from_js(field.get())?;
            row.insert(key, parsed.0);
        }
        Ok(Self(row))
    }

    fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
        let obj = JsOwned::new(host, host.new_object()?);
        for (col, val) in &self.0 {
            let js_val = JsSqlValue(val.clone()).to_js(host)?;
            host.set_field(obj.get().raw(), col, js_val.into_raw())?;
        }
        Ok(obj)
    }
}

/// JS adapter for [`SqlExecResult`].
#[derive(Clone, Debug)]
pub struct JsSqlExecResult(pub SqlExecResult);

impl JsValue for JsSqlExecResult {
    fn ts_type(_types: &mut TsTypes) -> String {
        "SqlExecResult".into()
    }

    fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
        if value.kind() != JsKind::Object {
            return Err(value.expected("a SqlExecResult object"));
        }
        let rows_affected = value
            .field("rowsAffected")?
            .get()
            .as_number()
            .ok_or_else(|| value.expected("rowsAffected number"))?
            as u64;
        let last_insert_row_id = value
            .field("lastInsertRowId")?
            .get()
            .as_number()
            .ok_or_else(|| value.expected("lastInsertRowId number"))?
            as i64;
        Ok(Self(SqlExecResult {
            rows_affected,
            last_insert_row_id,
        }))
    }

    fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
        let obj = JsOwned::new(host, host.new_object()?);
        let rows = (self.0.rows_affected as f64).to_js(host)?;
        let last_id = (self.0.last_insert_row_id as f64).to_js(host)?;
        host.set_field(obj.get().raw(), "rowsAffected", rows.into_raw())?;
        host.set_field(obj.get().raw(), "lastInsertRowId", last_id.into_raw())?;
        Ok(obj)
    }
}

/// JS adapter for [`SqlMigration`].
#[derive(Clone, Debug)]
pub struct JsSqlMigration(pub SqlMigration);

impl JsValue for JsSqlMigration {
    fn ts_type(_types: &mut TsTypes) -> String {
        "SqlMigration".into()
    }

    fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
        if value.kind() != JsKind::Object {
            return Err(value.expected("a SqlMigration object"));
        }
        let version_field = value.field("version")?;
        let version_num = version_field
            .get()
            .as_number()
            .ok_or_else(|| version_field.get().expected("a positive integer version"))?;
        if !version_num.is_finite()
            || version_num.fract() != 0.0
            || version_num < 0.0
            || version_num > f64::from(u32::MAX)
        {
            return Err(version_field
                .get()
                .expected("an unsigned 32-bit integer version"));
        }
        let name_field = value.field("name")?;
        let name = name_field
            .get()
            .as_string()
            .ok_or_else(|| name_field.get().expected("a migration name string"))?;
        let sql_field = value.field("sql")?;
        let sql = sql_field
            .get()
            .as_string()
            .ok_or_else(|| sql_field.get().expected("a migration SQL string"))?;
        Ok(Self(SqlMigration {
            version: version_num as u32,
            name,
            sql,
        }))
    }

    fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
        let obj = JsOwned::new(host, host.new_object()?);
        let ver = f64::from(self.0.version).to_js(host)?;
        let name = self.0.name.to_js(host)?;
        let sql = self.0.sql.to_js(host)?;
        host.set_field(obj.get().raw(), "version", ver.into_raw())?;
        host.set_field(obj.get().raw(), "name", name.into_raw())?;
        host.set_field(obj.get().raw(), "sql", sql.into_raw())?;
        Ok(obj)
    }
}

/// JS adapter for a batch statement `{ sql: string; params?: SqlParam[] }`.
#[derive(Clone, Debug)]
pub struct JsSqlStatement(pub SqlStatement);

impl JsValue for JsSqlStatement {
    fn ts_type(_types: &mut TsTypes) -> String {
        "SqlBatchStatement".into()
    }

    fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
        if value.kind() != JsKind::Object {
            return Err(value.expected("a SqlBatchStatement object"));
        }
        let sql_field = value.field("sql")?;
        let sql = sql_field
            .get()
            .as_string()
            .ok_or_else(|| sql_field.get().expected("a SQL string"))?;
        let params_field = value.field("params")?;
        let params_in = params_field.get();
        let params = if params_in.is_nullish() {
            Vec::new()
        } else if let Some(len) = params_in.array_len()? {
            let mut list = Vec::with_capacity(len);
            for idx in 0..len {
                let item = params_in.index(idx)?;
                list.push(JsSqlValue::from_js(item.get())?.0);
            }
            list
        } else {
            return Err(params_in.expected("an array of SQL parameters"));
        };
        Ok(Self(SqlStatement { sql, params }))
    }

    fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
        let obj = JsOwned::new(host, host.new_object()?);
        let sql = self.0.sql.to_js(host)?;
        let mut items = Vec::with_capacity(self.0.params.len());
        for param in &self.0.params {
            items.push(JsSqlValue(param.clone()).to_js(host)?.into_raw());
        }
        let params = host.new_array(items)?;
        host.set_field(obj.get().raw(), "sql", sql.into_raw())?;
        host.set_field(obj.get().raw(), "params", params)?;
        Ok(obj)
    }
}

fn unwrap_params(params: Option<Vec<JsSqlValue>>) -> Vec<SqlValue> {
    params
        .unwrap_or_default()
        .into_iter()
        .map(|val| val.0)
        .collect()
}

fn unwrap_statements(statements: Vec<JsSqlStatement>) -> Vec<SqlStatement> {
    statements.into_iter().map(|stmt| stmt.0).collect()
}

fn unwrap_migrations(migrations: Option<Vec<JsSqlMigration>>) -> Vec<SqlMigration> {
    migrations
        .unwrap_or_default()
        .into_iter()
        .map(|m| m.0)
        .collect()
}

/// Scoped relational SQLite handle bound to a specific named database (`sqlite.database(name)`).
#[class]
pub struct SQLiteDatabase {
    service: Arc<dyn SQLiteStorageTrait>,
    name: String,
}

impl SQLiteDatabase {
    pub(crate) fn new(service: Arc<dyn SQLiteStorageTrait>, name: String) -> Self {
        Self { service, name }
    }
}

fn db_handle(this: &Instance<SQLiteDatabase>) -> (Arc<dyn SQLiteStorageTrait>, String) {
    this.with(|this| (Arc::clone(&this.service), this.name.clone()))
}

#[class]
impl SQLiteDatabase {
    /// The database name this handle targets.
    #[getter]
    pub fn name(&self) -> String {
        self.name.clone()
    }

    /// Executes a parameterized SQL statement against this database.
    pub async fn execute(
        this: Instance<Self>,
        sql: String,
        params: Option<Vec<JsSqlValue>>,
    ) -> Result<JsSqlExecResult, String> {
        let (service, db) = db_handle(&this);
        service
            .execute(db, sql, unwrap_params(params))
            .await
            .map(JsSqlExecResult)
            .map_err(|err| err.to_string())
    }

    /// Runs a parameterized SQL query against this database, returning all rows.
    pub async fn query(
        this: Instance<Self>,
        sql: String,
        params: Option<Vec<JsSqlValue>>,
    ) -> Result<Vec<JsSqlRow>, String> {
        let (service, db) = db_handle(&this);
        service
            .query(db, sql, unwrap_params(params))
            .await
            .map(|rows| rows.into_iter().map(JsSqlRow).collect())
            .map_err(|err| err.to_string())
    }

    /// Runs a parameterized SQL query against this database, returning the first row or `null`.
    pub async fn query_one(
        this: Instance<Self>,
        sql: String,
        params: Option<Vec<JsSqlValue>>,
    ) -> Result<Option<JsSqlRow>, String> {
        let (service, db) = db_handle(&this);
        service
            .query_one(db, sql, unwrap_params(params))
            .await
            .map(|row| row.map(JsSqlRow))
            .map_err(|err| err.to_string())
    }

    /// Executes `statements` atomically inside a single transaction on this database.
    pub async fn execute_batch(
        this: Instance<Self>,
        statements: Vec<JsSqlStatement>,
    ) -> Result<Vec<JsSqlExecResult>, String> {
        let (service, db) = db_handle(&this);
        service
            .execute_batch(db, unwrap_statements(statements))
            .await
            .map(|results| results.into_iter().map(JsSqlExecResult).collect())
            .map_err(|err| err.to_string())
    }

    /// Alias for `executeBatch`: runs `statements` atomically in a single transaction.
    pub async fn transaction(
        this: Instance<Self>,
        statements: Vec<JsSqlStatement>,
    ) -> Result<Vec<JsSqlExecResult>, String> {
        Self::execute_batch(this, statements).await
    }

    /// Runs a WAL checkpoint on this database.
    pub async fn checkpoint(this: Instance<Self>) -> Result<(), String> {
        let (service, db) = db_handle(&this);
        service.checkpoint(db).await.map_err(|err| err.to_string())
    }

    /// Reclaims unused space in this database via `VACUUM`.
    pub async fn vacuum(this: Instance<Self>) -> Result<(), String> {
        let (service, db) = db_handle(&this);
        service.vacuum(db).await.map_err(|err| err.to_string())
    }

    /// Drains pending operations and closes this database.
    pub async fn close(this: Instance<Self>) -> Result<(), String> {
        let (service, db) = db_handle(&this);
        service.close(db).await.map_err(|err| err.to_string())
    }
}

/// The app's relational SQLite storage service, for TSX:
/// `services.getRequiredService(SQLiteStorage)`.
///
/// Provides ergonomic shortcuts targeting the default database (`execute`, `query`, `queryOne`,
/// `executeBatch`, `transaction`, `checkpoint`, `vacuum`, `close`) as well as multi-database
/// management via `open(name, migrations?)` and `database(name)`.
#[class]
pub struct SQLiteStorage {
    service: Arc<dyn SQLiteStorageTrait>,
}

impl ServiceClass for SQLiteStorage {
    type Service = dyn SQLiteStorageTrait;

    fn wrap(service: Arc<dyn SQLiteStorageTrait>) -> Self {
        Self { service }
    }
}

fn storage_service(this: &Instance<SQLiteStorage>) -> Arc<dyn SQLiteStorageTrait> {
    this.with(|this| Arc::clone(&this.service))
}

#[class]
impl SQLiteStorage {
    /// The contract this class is the token of (TS types only: `null` at run time).
    #[getter]
    #[ts("(): SQLiteStorageContract | null")]
    pub fn contract(&self) -> Option<bool> {
        None
    }

    /// Opens (or ensures open) the named database and applies any pending versioned `migrations`.
    pub async fn open(
        this: Instance<Self>,
        name: String,
        migrations: Option<Vec<JsSqlMigration>>,
    ) -> Result<(), String> {
        storage_service(&this)
            .open(name, unwrap_migrations(migrations))
            .await
            .map_err(|err| err.to_string())
    }

    /// Returns a scoped [`SQLiteDatabase`] handle targeting the named database `name`.
    pub fn database(&self, name: String) -> Instance<SQLiteDatabase> {
        Instance::new(SQLiteDatabase::new(Arc::clone(&self.service), name))
    }

    /// Executes a parameterized SQL statement against the default database.
    pub async fn execute(
        this: Instance<Self>,
        sql: String,
        params: Option<Vec<JsSqlValue>>,
    ) -> Result<JsSqlExecResult, String> {
        storage_service(&this)
            .execute(DEFAULT_DATABASE_NAME.to_owned(), sql, unwrap_params(params))
            .await
            .map(JsSqlExecResult)
            .map_err(|err| err.to_string())
    }

    /// Runs a parameterized SQL query against the default database, returning all rows.
    pub async fn query(
        this: Instance<Self>,
        sql: String,
        params: Option<Vec<JsSqlValue>>,
    ) -> Result<Vec<JsSqlRow>, String> {
        storage_service(&this)
            .query(DEFAULT_DATABASE_NAME.to_owned(), sql, unwrap_params(params))
            .await
            .map(|rows| rows.into_iter().map(JsSqlRow).collect())
            .map_err(|err| err.to_string())
    }

    /// Runs a parameterized SQL query against the default database, returning the first row or
    /// `null`.
    pub async fn query_one(
        this: Instance<Self>,
        sql: String,
        params: Option<Vec<JsSqlValue>>,
    ) -> Result<Option<JsSqlRow>, String> {
        storage_service(&this)
            .query_one(DEFAULT_DATABASE_NAME.to_owned(), sql, unwrap_params(params))
            .await
            .map(|row| row.map(JsSqlRow))
            .map_err(|err| err.to_string())
    }

    /// Executes `statements` atomically inside a single transaction on the default database.
    pub async fn execute_batch(
        this: Instance<Self>,
        statements: Vec<JsSqlStatement>,
    ) -> Result<Vec<JsSqlExecResult>, String> {
        storage_service(&this)
            .execute_batch(
                DEFAULT_DATABASE_NAME.to_owned(),
                unwrap_statements(statements),
            )
            .await
            .map(|results| results.into_iter().map(JsSqlExecResult).collect())
            .map_err(|err| err.to_string())
    }

    /// Alias for `executeBatch`: runs `statements` atomically in a single transaction on the
    /// default database.
    pub async fn transaction(
        this: Instance<Self>,
        statements: Vec<JsSqlStatement>,
    ) -> Result<Vec<JsSqlExecResult>, String> {
        Self::execute_batch(this, statements).await
    }

    /// Runs a WAL checkpoint on the default database.
    pub async fn checkpoint(this: Instance<Self>) -> Result<(), String> {
        storage_service(&this)
            .checkpoint(DEFAULT_DATABASE_NAME.to_owned())
            .await
            .map_err(|err| err.to_string())
    }

    /// Reclaims unused space in the default database via `VACUUM`.
    pub async fn vacuum(this: Instance<Self>) -> Result<(), String> {
        storage_service(&this)
            .vacuum(DEFAULT_DATABASE_NAME.to_owned())
            .await
            .map_err(|err| err.to_string())
    }

    /// Drains pending operations and closes the default database.
    pub async fn close(this: Instance<Self>) -> Result<(), String> {
        storage_service(&this)
            .close(DEFAULT_DATABASE_NAME.to_owned())
            .await
            .map_err(|err| err.to_string())
    }
}
