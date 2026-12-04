//! Native (`cfg(not(target_arch = "wasm32"))`) encrypted SQLite-backed [`SecureKeyValueStore`].
//!
//! Encrypts both keys (`key_ct`) and values (`value_ct`) with AES-256-GCM + AAD (`bucket || 0x00 ||
//! key` for values, `"key\0" || bucket` for keys), indexes rows with deterministic HMAC-SHA256
//! digests (`bucket_hash`, `key_hash`), enables `PRAGMA secure_delete = ON`, and verifies a stored
//! `key_check` sentinel on open so wrong keys or passphrases fail closed immediately.

use std::sync::{Arc, Mutex};

use futures::FutureExt as _;
use futures::future::{BoxFuture, LocalBoxFuture};
use tinto_app::di::{
    AsyncInitializable, StartupInitializable, StartupInitializationContext,
    StartupInitializationResult, StartupInitializationState, StartupServiceType,
};
use tinto_app::services::storage::{
    Result, SecureKeyValueStore, StorageCapabilities, StorageError,
};
use tinto_app_nsh::EngineRunner;
use tinto_sqlite_engine::rusqlite::{OptionalExtension as _, params};
use tinto_sqlite_engine::{CheckpointMode, CheckpointResult, SqliteEngine, SqliteEngineConfig};

use crate::crypto::{
    KeyMaterial, MASTER_KEY_LEN, SALT_LEN, derive_master_key_from_passphrase, fill_random,
    zeroize_bytes,
};
use crate::keystore::load_or_create_os_master_key;
use crate::native_kv::{map_engine_error, resolve_db_path, resolve_nsh_app_id, unix_millis};
use crate::options::{
    DEFAULT_KEYSTORE_ACCOUNT_NAME, DEFAULT_KEYSTORE_SERVICE_NAME, SQLiteSecureKeyValueOptions,
};

const CREATE_SECURE_TABLES_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS secure_kv_meta (
    name  TEXT PRIMARY KEY,
    value BLOB NOT NULL
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS secure_kv_entries (
    bucket_hash BLOB NOT NULL,
    key_hash    BLOB NOT NULL,
    key_ct      BLOB NOT NULL,
    value_ct    BLOB NOT NULL,
    updated_at  INTEGER NOT NULL,
    PRIMARY KEY (bucket_hash, key_hash)
) WITHOUT ROWID;
"#;

const META_KDF_SALT: &str = "kdf_salt";
const META_KDF_ITERATIONS: &str = "kdf_iterations";
const META_KEY_CHECK: &str = "key_check";

struct OpenSecureState {
    engine: SqliteEngine,
    keys: KeyMaterial,
}

/// Encrypted SQLite-backed [`SecureKeyValueStore`] on native targets (Windows, macOS, Linux, iOS,
/// Android).
///
/// Uses app-level AES-256-GCM + HKDF-SHA256 + HMAC-SHA256 over [`SqliteEngine`] with
/// `PRAGMA secure_delete = ON` and OS keystore (or passphrase / custom [`crate::KeyProvider`])
/// key management.
pub struct SQLiteSecureKeyValueStore {
    options: SQLiteSecureKeyValueOptions,
    capabilities: StorageCapabilities,
    runner: Option<EngineRunner>,
    state: Arc<Mutex<Option<Arc<OpenSecureState>>>>,
}

impl SQLiteSecureKeyValueStore {
    /// Creates a secure store configured by `options`.
    pub(crate) fn new(options: SQLiteSecureKeyValueOptions, runner: Option<EngineRunner>) -> Self {
        let capabilities = options.capabilities();
        Self {
            options,
            capabilities,
            runner,
            state: Arc::new(Mutex::new(None)),
        }
    }

    /// Opens and unlocks a standalone [`SQLiteSecureKeyValueStore`] immediately with `options`.
    pub async fn open(options: SQLiteSecureKeyValueOptions) -> Result<Self> {
        let store = Self::new(options, None);
        store.ensure_open().await?;
        Ok(store)
    }

    /// Runs `PRAGMA wal_checkpoint(mode)` against the underlying secure SQLite database.
    pub async fn checkpoint(&self, mode: CheckpointMode) -> Result<CheckpointResult> {
        let state = self.ensure_open().await?;
        state
            .engine
            .checkpoint(mode)
            .await
            .map_err(map_engine_error)
    }

    /// Runs `VACUUM` against the underlying secure SQLite database.
    pub async fn vacuum(&self) -> Result<()> {
        let state = self.ensure_open().await?;
        state.engine.vacuum().await.map_err(map_engine_error)
    }

    /// Drains pending operations and closes the underlying SQLite worker thread.
    pub async fn shutdown(&self) -> Result<()> {
        let state = {
            let mut guard = self.state.lock().map_err(|_| StorageError::Poisoned)?;
            guard.take()
        };
        if let Some(state) = state {
            state.engine.shutdown().await.map_err(map_engine_error)?;
        }
        Ok(())
    }

    async fn ensure_open(&self) -> Result<Arc<OpenSecureState>> {
        {
            let guard = self.state.lock().map_err(|_| StorageError::Poisoned)?;
            if let Some(state) = guard.as_ref() {
                return Ok(Arc::clone(state));
            }
        }

        let config = self.build_engine_config().await?;
        let engine = SqliteEngine::open(config).map_err(map_engine_error)?;
        if let Err(error) = engine
            .execute_exclusive(|conn| {
                conn.execute_batch(CREATE_SECURE_TABLES_SQL)?;
                Ok(())
            })
            .await
            .map_err(map_engine_error)
        {
            let _ = engine.shutdown().await;
            return Err(error);
        }

        let keys = match self.unlock_key_material(&engine).await {
            Ok(keys) => keys,
            Err(error) => {
                let _ = engine.shutdown().await;
                return Err(error);
            }
        };

        if let Err(error) = verify_or_store_key_check(&engine, &keys).await {
            let _ = engine.shutdown().await;
            return Err(error);
        }

        let opened = Arc::new(OpenSecureState { engine, keys });
        let existing = {
            let mut guard = self.state.lock().map_err(|_| StorageError::Poisoned)?;
            if let Some(current) = guard.as_ref() {
                Some(Arc::clone(current))
            } else {
                *guard = Some(Arc::clone(&opened));
                None
            }
        };

        if let Some(current) = existing {
            let _ = opened.engine.shutdown().await;
            Ok(current)
        } else {
            Ok(opened)
        }
    }

    async fn build_engine_config(&self) -> Result<SqliteEngineConfig> {
        if self.options.in_memory {
            return Ok(SqliteEngineConfig::in_memory()
                .with_thread_name("tinto-sqlite-secure-kv-mem")
                .with_secure_delete(true));
        }
        let path = resolve_db_path(
            self.options.path.as_ref(),
            self.options.resolved_file_name(),
            self.runner.as_ref(),
        )
        .await?;
        Ok(SqliteEngineConfig::file(path)
            .with_thread_name("tinto-sqlite-secure-kv")
            .with_secure_delete(true))
    }

    async fn unlock_key_material(&self, engine: &SqliteEngine) -> Result<KeyMaterial> {
        let mut master_key: [u8; MASTER_KEY_LEN] =
            if let Some(provider) = &self.options.key_provider {
                provider.load_or_create_key()?
            } else if let Some(passphrase) = &self.options.passphrase {
                let (salt, iterations) =
                    load_or_create_kdf_params(engine, self.options.pbkdf2_iterations).await?;
                derive_master_key_from_passphrase(passphrase, &salt, iterations)
            } else {
                let service_name = match &self.options.service_name {
                    Some(name) if !name.trim().is_empty() => name.clone(),
                    _ => match resolve_nsh_app_id(self.runner.as_ref()).await {
                        Some(app_id) => format!("{app_id}.secure-storage"),
                        None => DEFAULT_KEYSTORE_SERVICE_NAME.to_owned(),
                    },
                };
                let account_name = self
                    .options
                    .account_name
                    .as_deref()
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or(DEFAULT_KEYSTORE_ACCOUNT_NAME)
                    .to_owned();
                load_or_create_os_master_key(&service_name, &account_name)?
            };

        let result = KeyMaterial::from_master_key(&master_key);
        zeroize_bytes(&mut master_key);
        result
    }
}

async fn load_or_create_kdf_params(
    engine: &SqliteEngine,
    default_iterations: u32,
) -> Result<(Vec<u8>, u32)> {
    let mut fresh_salt = [0u8; SALT_LEN];
    fill_random(&mut fresh_salt)?;
    let default_iters_bytes = default_iterations.max(1).to_be_bytes().to_vec();

    let (salt, iters_bytes) = engine
        .execute_exclusive(move |conn| {
            conn.execute(
                "INSERT OR IGNORE INTO secure_kv_meta (name, value) VALUES (?1, ?2)",
                params![META_KDF_SALT, &fresh_salt[..]],
            )?;
            conn.execute(
                "INSERT OR IGNORE INTO secure_kv_meta (name, value) VALUES (?1, ?2)",
                params![META_KDF_ITERATIONS, &default_iters_bytes[..]],
            )?;
            let salt: Vec<u8> = conn.query_row(
                "SELECT value FROM secure_kv_meta WHERE name = ?1",
                params![META_KDF_SALT],
                |row| row.get(0),
            )?;
            let iters: Vec<u8> = conn.query_row(
                "SELECT value FROM secure_kv_meta WHERE name = ?1",
                params![META_KDF_ITERATIONS],
                |row| row.get(0),
            )?;
            Ok((salt, iters))
        })
        .await
        .map_err(map_engine_error)?;

    if salt.len() < 16 {
        return Err(StorageError::DecryptionFailed(
            "stored PBKDF2 salt is corrupted".into(),
        ));
    }
    let iter_array: [u8; 4] = iters_bytes.try_into().map_err(|_| {
        StorageError::DecryptionFailed("stored PBKDF2 iteration count is corrupted".into())
    })?;
    let iterations = u32::from_be_bytes(iter_array);
    if iterations == 0 {
        return Err(StorageError::DecryptionFailed(
            "stored PBKDF2 iteration count is zero".into(),
        ));
    }
    Ok((salt, iterations))
}

async fn verify_or_store_key_check(engine: &SqliteEngine, keys: &KeyMaterial) -> Result<()> {
    let existing: Option<Vec<u8>> = engine
        .read(|conn| {
            let value = conn
                .query_row(
                    "SELECT value FROM secure_kv_meta WHERE name = ?1",
                    params![META_KEY_CHECK],
                    |row| row.get::<_, Vec<u8>>(0),
                )
                .optional()?;
            Ok(value)
        })
        .await
        .map_err(map_engine_error)?;

    if let Some(sentinel) = existing {
        return keys.verify_key_check(&sentinel);
    }

    let sentinel = keys.create_key_check()?;
    let stored: Vec<u8> = engine
        .execute_exclusive(move |conn| {
            conn.execute(
                "INSERT OR IGNORE INTO secure_kv_meta (name, value) VALUES (?1, ?2)",
                params![META_KEY_CHECK, &sentinel[..]],
            )?;
            let value: Vec<u8> = conn.query_row(
                "SELECT value FROM secure_kv_meta WHERE name = ?1",
                params![META_KEY_CHECK],
                |row| row.get(0),
            )?;
            Ok(value)
        })
        .await
        .map_err(map_engine_error)?;

    keys.verify_key_check(&stored)
}

impl SecureKeyValueStore for SQLiteSecureKeyValueStore {
    fn capabilities(&self) -> StorageCapabilities {
        self.capabilities
    }

    fn get(&self, bucket: String, key: String) -> BoxFuture<'_, Result<Option<Vec<u8>>>> {
        async move {
            let state = self.ensure_open().await?;
            let bucket_hash = state.keys.bucket_hash(&bucket)?.to_vec();
            let key_hash = state.keys.key_hash(&bucket, &key)?.to_vec();

            let value_ct: Option<Vec<u8>> = state
                .engine
                .read(move |conn| {
                    let mut stmt = conn.prepare_cached(
                        "SELECT value_ct FROM secure_kv_entries \
                         WHERE bucket_hash = ?1 AND key_hash = ?2",
                    )?;
                    let value = stmt
                        .query_row(params![bucket_hash, key_hash], |row| {
                            row.get::<_, Vec<u8>>(0)
                        })
                        .optional()?;
                    Ok(value)
                })
                .await
                .map_err(map_engine_error)?;

            value_ct
                .map(|ct| state.keys.decrypt_value(&bucket, &key, &ct))
                .transpose()
        }
        .boxed()
    }

    fn set(&self, bucket: String, key: String, value: Vec<u8>) -> BoxFuture<'_, Result<()>> {
        async move {
            let state = self.ensure_open().await?;
            let bucket_hash = state.keys.bucket_hash(&bucket)?.to_vec();
            let key_hash = state.keys.key_hash(&bucket, &key)?.to_vec();
            let key_ct = state.keys.encrypt_key(&bucket, &key)?;
            let value_ct = state.keys.encrypt_value(&bucket, &key, &value)?;
            let now = unix_millis();

            state
                .engine
                .write(move |conn| {
                    let mut stmt = conn.prepare_cached(
                        "INSERT INTO secure_kv_entries \
                             (bucket_hash, key_hash, key_ct, value_ct, updated_at) \
                         VALUES (?1, ?2, ?3, ?4, ?5) \
                         ON CONFLICT(bucket_hash, key_hash) DO UPDATE SET \
                             key_ct = excluded.key_ct, \
                             value_ct = excluded.value_ct, \
                             updated_at = excluded.updated_at",
                    )?;
                    stmt.execute(params![bucket_hash, key_hash, key_ct, value_ct, now])?;
                    Ok(())
                })
                .await
                .map_err(map_engine_error)
        }
        .boxed()
    }

    fn remove(&self, bucket: String, key: String) -> BoxFuture<'_, Result<bool>> {
        async move {
            let state = self.ensure_open().await?;
            let bucket_hash = state.keys.bucket_hash(&bucket)?.to_vec();
            let key_hash = state.keys.key_hash(&bucket, &key)?.to_vec();

            state
                .engine
                .write(move |conn| {
                    let mut stmt = conn.prepare_cached(
                        "DELETE FROM secure_kv_entries WHERE bucket_hash = ?1 AND key_hash = ?2",
                    )?;
                    let affected = stmt.execute(params![bucket_hash, key_hash])?;
                    Ok(affected > 0)
                })
                .await
                .map_err(map_engine_error)
        }
        .boxed()
    }

    fn keys(&self, bucket: String) -> BoxFuture<'_, Result<Vec<String>>> {
        async move {
            let state = self.ensure_open().await?;
            let bucket_hash = state.keys.bucket_hash(&bucket)?.to_vec();

            let rows: Vec<(Vec<u8>, Vec<u8>)> = state
                .engine
                .read(move |conn| {
                    let mut stmt = conn.prepare_cached(
                        "SELECT key_hash, key_ct FROM secure_kv_entries WHERE bucket_hash = ?1",
                    )?;
                    let mut cursor = stmt.query(params![bucket_hash])?;
                    let mut out = Vec::new();
                    while let Some(row) = cursor.next()? {
                        out.push((row.get::<_, Vec<u8>>(0)?, row.get::<_, Vec<u8>>(1)?));
                    }
                    Ok(out)
                })
                .await
                .map_err(map_engine_error)?;

            let mut keys = Vec::with_capacity(rows.len());
            for (key_hash, key_ct) in rows {
                let decrypted = state.keys.decrypt_key(&bucket, &key_hash, &key_ct)?;
                keys.push(decrypted);
            }
            keys.sort();
            Ok(keys)
        }
        .boxed()
    }

    fn clear(&self, bucket: String) -> BoxFuture<'_, Result<()>> {
        async move {
            let state = self.ensure_open().await?;
            let bucket_hash = state.keys.bucket_hash(&bucket)?.to_vec();

            state
                .engine
                .write(move |conn| {
                    let mut stmt = conn
                        .prepare_cached("DELETE FROM secure_kv_entries WHERE bucket_hash = ?1")?;
                    stmt.execute(params![bucket_hash])?;
                    Ok(())
                })
                .await
                .map_err(map_engine_error)
        }
        .boxed()
    }
}

/// Startup initializer for [`SQLiteSecureKeyValueStore`], keyed by `dyn SecureKeyValueStore`.
pub(crate) struct SQLiteSecureKeyValueStartup {
    store: Arc<SQLiteSecureKeyValueStore>,
    initialization: StartupInitializationState,
}

impl SQLiteSecureKeyValueStartup {
    pub(crate) fn new(store: Arc<SQLiteSecureKeyValueStore>) -> Self {
        Self {
            store,
            initialization: StartupInitializationState::default(),
        }
    }
}

impl AsyncInitializable for SQLiteSecureKeyValueStartup {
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

impl StartupInitializable for SQLiteSecureKeyValueStartup {
    fn startup_service_type(&self) -> Option<StartupServiceType> {
        Some(StartupServiceType::of::<dyn SecureKeyValueStore>())
    }
}
