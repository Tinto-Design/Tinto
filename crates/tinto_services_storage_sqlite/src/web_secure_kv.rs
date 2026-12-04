//! Web (`cfg(target_arch = "wasm32")`) encrypted [`SecureKeyValueStore`].
//!
//! Security model:
//! - **Fail-closed by default:** returns [`StorageError::WebOptInRequired`] unless either a
//!   passphrase / custom [`crate::KeyProvider`] is configured OR `web_best_effort(true)`
//!   (`webBestEffort(true)` in TS) is explicitly enabled.
//! - **Passphrase / `KeyProvider` mode:** uses the pure-Rust AES-256-GCM + HKDF-SHA256 +
//!   HMAC-SHA256 envelope from [`crate::crypto`] backed by IndexedDB (`secure_kv_meta`,
//!   `secure_kv_entries`), reporting `security_level: Passphrase` (or the provider's level).
//! - **`web_best_effort(true)` mode:** generates non-extractable WebCrypto `AES-256-GCM` and
//!   `HMAC-SHA256` [`CryptoKey`] handles stored in IndexedDB (`secure_kv_keys`), encrypts both
//!   keys and values with `SubtleCrypto` using the same versioned envelope (`0x01 || nonce || ct`)
//!   and AAD binding, and reports `security_level: WebBestEffort`, `hardware_backed: false`.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use futures::FutureExt as _;
use futures::future::{BoxFuture, LocalBoxFuture};
use js_sys::{Array, ArrayBuffer, Object, Reflect, Uint8Array};
use tinto_app::di::{
    AsyncInitializable, StartupInitializable, StartupInitializationContext,
    StartupInitializationResult, StartupInitializationState, StartupServiceType,
};
use tinto_app::services::storage::{
    Result, SecureKeyValueStore, StorageCapabilities, StorageError,
};
use tinto_app_nsh::EngineRunner;
use tinto_sqlite_engine::validate_database_name;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AesGcmParams, AesKeyGenParams, CryptoKey, IdbCursorWithValue, IdbDatabase, IdbTransactionMode,
    SubtleCrypto,
};

use crate::crypto::{
    ENVELOPE_VERSION_V1, KEY_CHECK_AAD, KEY_CHECK_PLAINTEXT, KeyMaterial, MIN_ENVELOPE_LEN,
    NONCE_LEN, SALT_LEN, constant_time_eq, derive_master_key_from_passphrase, fill_random, key_aad,
    value_aad, zeroize_bytes,
};
use crate::options::SQLiteSecureKeyValueOptions;
use crate::web_kv::{
    await_idb_request, bucket_key_range, composite_key, js_err, open_idb, spawn_web,
};

const SECURE_DB_VERSION: u32 = 1;
const STORE_ENTRIES: &str = "secure_kv_entries";
const STORE_META: &str = "secure_kv_meta";
const STORE_KEYS: &str = "secure_kv_keys";

const META_KDF_SALT: &str = "kdf_salt";
const META_KDF_ITERATIONS: &str = "kdf_iterations";
const META_KEY_CHECK: &str = "key_check";
const WEBCRYPTO_AES_KEY_ID: &str = "master-aes-gcm";
const WEBCRYPTO_HMAC_KEY_ID: &str = "master-hmac";

type MemoryBuckets = HashMap<String, BTreeMap<String, Vec<u8>>>;

/// Encrypted [`SecureKeyValueStore`] on Web (`wasm32`) targets.
///
/// Fails closed with [`StorageError::WebOptInRequired`] unless a passphrase, custom
/// [`crate::KeyProvider`], or explicit `web_best_effort(true)` opt-in is configured.
pub struct SQLiteSecureKeyValueStore {
    options: SQLiteSecureKeyValueOptions,
    capabilities: StorageCapabilities,
    memory: Option<Arc<Mutex<MemoryBuckets>>>,
}

impl SQLiteSecureKeyValueStore {
    pub(crate) fn new(options: SQLiteSecureKeyValueOptions, _runner: Option<EngineRunner>) -> Self {
        let capabilities = options.capabilities();
        let memory = options
            .in_memory
            .then(|| Arc::new(Mutex::new(HashMap::new())));
        Self {
            options,
            capabilities,
            memory,
        }
    }

    /// Opens and validates a standalone Web [`SQLiteSecureKeyValueStore`] immediately.
    pub async fn open(options: SQLiteSecureKeyValueOptions) -> Result<Self> {
        let store = Self::new(options, None);
        store.ensure_open().await?;
        Ok(store)
    }

    fn require_web_policy(&self) -> Result<()> {
        if self.options.key_provider.is_some()
            || self.options.passphrase.is_some()
            || self.options.web_best_effort
        {
            return Ok(());
        }
        Err(StorageError::WebOptInRequired(
            "SQLiteSecureKeyValueStore on Web fails closed by default: configure a passphrase / \
             KeyProvider or explicitly opt into web_best_effort(true) (TS: webBestEffort(true)) \
             after reviewing the Web security warnings"
                .into(),
        ))
    }

    fn validated_db_name(&self) -> Result<String> {
        validate_database_name(self.options.resolved_db_name())
            .map_err(|error| StorageError::Backend(format!("invalid IndexedDB name: {error}")))
    }

    pub(crate) async fn ensure_open(&self) -> Result<()> {
        self.require_web_policy()?;
        if self.memory.is_some() {
            return Ok(());
        }
        let db_name = self.validated_db_name()?;
        let options = self.options.clone();
        spawn_web(async move {
            let db = open_secure_idb(&db_name).await?;
            let _ = unlock_web_backend(&db, &options).await?;
            Ok(())
        })
        .await
    }
}

impl SecureKeyValueStore for SQLiteSecureKeyValueStore {
    fn capabilities(&self) -> StorageCapabilities {
        self.capabilities
    }

    fn get(&self, bucket: String, key: String) -> BoxFuture<'_, Result<Option<Vec<u8>>>> {
        if let Err(error) = self.require_web_policy() {
            return futures::future::ready(Err(error)).boxed();
        }
        if let Some(memory) = &self.memory {
            let memory = Arc::clone(memory);
            return async move {
                let guard = memory.lock().map_err(|_| StorageError::Poisoned)?;
                Ok(guard
                    .get(&bucket)
                    .and_then(|entries| entries.get(&key))
                    .cloned())
            }
            .boxed();
        }

        let db_name = match self.validated_db_name() {
            Ok(name) => name,
            Err(error) => return futures::future::ready(Err(error)).boxed(),
        };
        let options = self.options.clone();

        spawn_web(async move {
            let db = open_secure_idb(&db_name).await?;
            let backend = unlock_web_backend(&db, &options).await?;
            let bh = backend.bucket_hash_hex(&bucket).await?;
            let kh = backend.key_hash_hex(&bucket, &key).await?;

            let tx = db
                .transaction_with_str_and_mode(STORE_ENTRIES, IdbTransactionMode::Readonly)
                .map_err(js_err)?;
            let store = tx.object_store(STORE_ENTRIES).map_err(js_err)?;
            let record =
                await_idb_request(&store.get(&composite_key(&bh, &kh)).map_err(js_err)?).await?;
            if record.is_undefined() || record.is_null() {
                return Ok(None);
            }
            let value_ct = read_u8_field(&record, "value_ct")?;
            let plaintext = backend.decrypt_value(&bucket, &key, &value_ct).await?;
            Ok(Some(plaintext))
        })
    }

    fn set(&self, bucket: String, key: String, value: Vec<u8>) -> BoxFuture<'_, Result<()>> {
        if let Err(error) = self.require_web_policy() {
            return futures::future::ready(Err(error)).boxed();
        }
        if let Some(memory) = &self.memory {
            let memory = Arc::clone(memory);
            return async move {
                let mut guard = memory.lock().map_err(|_| StorageError::Poisoned)?;
                guard.entry(bucket).or_default().insert(key, value);
                Ok(())
            }
            .boxed();
        }

        let db_name = match self.validated_db_name() {
            Ok(name) => name,
            Err(error) => return futures::future::ready(Err(error)).boxed(),
        };
        let options = self.options.clone();

        spawn_web(async move {
            let db = open_secure_idb(&db_name).await?;
            let backend = unlock_web_backend(&db, &options).await?;
            let bh = backend.bucket_hash_hex(&bucket).await?;
            let kh = backend.key_hash_hex(&bucket, &key).await?;
            let key_ct = backend.encrypt_key(&bucket, &key).await?;
            let value_ct = backend.encrypt_value(&bucket, &key, &value).await?;

            let record = Object::new();
            Reflect::set(
                &record,
                &JsValue::from_str("key_ct"),
                Uint8Array::from(key_ct.as_slice()).as_ref(),
            )
            .map_err(js_err)?;
            Reflect::set(
                &record,
                &JsValue::from_str("value_ct"),
                Uint8Array::from(value_ct.as_slice()).as_ref(),
            )
            .map_err(js_err)?;
            Reflect::set(
                &record,
                &JsValue::from_str("updated_at"),
                &JsValue::from_f64(js_sys::Date::now()),
            )
            .map_err(js_err)?;

            let tx = db
                .transaction_with_str_and_mode(STORE_ENTRIES, IdbTransactionMode::Readwrite)
                .map_err(js_err)?;
            let store = tx.object_store(STORE_ENTRIES).map_err(js_err)?;
            let req = store
                .put_with_key(record.as_ref(), &composite_key(&bh, &kh))
                .map_err(js_err)?;
            let _ = await_idb_request(&req).await?;
            Ok(())
        })
    }

    fn remove(&self, bucket: String, key: String) -> BoxFuture<'_, Result<bool>> {
        if let Err(error) = self.require_web_policy() {
            return futures::future::ready(Err(error)).boxed();
        }
        if let Some(memory) = &self.memory {
            let memory = Arc::clone(memory);
            return async move {
                let mut guard = memory.lock().map_err(|_| StorageError::Poisoned)?;
                Ok(guard
                    .get_mut(&bucket)
                    .is_some_and(|entries| entries.remove(&key).is_some()))
            }
            .boxed();
        }

        let db_name = match self.validated_db_name() {
            Ok(name) => name,
            Err(error) => return futures::future::ready(Err(error)).boxed(),
        };
        let options = self.options.clone();

        spawn_web(async move {
            let db = open_secure_idb(&db_name).await?;
            let backend = unlock_web_backend(&db, &options).await?;
            let bh = backend.bucket_hash_hex(&bucket).await?;
            let kh = backend.key_hash_hex(&bucket, &key).await?;

            let tx = db
                .transaction_with_str_and_mode(STORE_ENTRIES, IdbTransactionMode::Readwrite)
                .map_err(js_err)?;
            let store = tx.object_store(STORE_ENTRIES).map_err(js_err)?;
            let composite = composite_key(&bh, &kh);
            let existing = await_idb_request(&store.get(&composite).map_err(js_err)?).await?;
            let existed = !existing.is_undefined() && !existing.is_null();
            if existed {
                let _ = await_idb_request(&store.delete(&composite).map_err(js_err)?).await?;
            }
            Ok(existed)
        })
    }

    fn keys(&self, bucket: String) -> BoxFuture<'_, Result<Vec<String>>> {
        if let Err(error) = self.require_web_policy() {
            return futures::future::ready(Err(error)).boxed();
        }
        if let Some(memory) = &self.memory {
            let memory = Arc::clone(memory);
            return async move {
                let guard = memory.lock().map_err(|_| StorageError::Poisoned)?;
                Ok(guard
                    .get(&bucket)
                    .map(|entries| entries.keys().cloned().collect())
                    .unwrap_or_default())
            }
            .boxed();
        }

        let db_name = match self.validated_db_name() {
            Ok(name) => name,
            Err(error) => return futures::future::ready(Err(error)).boxed(),
        };
        let options = self.options.clone();

        spawn_web(async move {
            let db = open_secure_idb(&db_name).await?;
            let backend = unlock_web_backend(&db, &options).await?;
            let bh = backend.bucket_hash_hex(&bucket).await?;

            let tx = db
                .transaction_with_str_and_mode(STORE_ENTRIES, IdbTransactionMode::Readonly)
                .map_err(js_err)?;
            let store = tx.object_store(STORE_ENTRIES).map_err(js_err)?;
            let range = bucket_key_range(&bh)?;
            let req = store
                .open_cursor_with_range(range.as_ref())
                .map_err(js_err)?;

            let mut encrypted_keys = Vec::new();
            loop {
                let cursor_val = await_idb_request(&req).await?;
                if cursor_val.is_null() || cursor_val.is_undefined() {
                    break;
                }
                let cursor = cursor_val
                    .dyn_into::<IdbCursorWithValue>()
                    .map_err(|_| StorageError::Backend("IndexedDB cursor type mismatch".into()))?;
                let key_pair = Array::from(&cursor.key().map_err(js_err)?);
                let stored_kh = key_pair.get(1).as_string().ok_or_else(|| {
                    StorageError::DecryptionFailed("missing key_hash in IndexedDB record".into())
                })?;
                let record = cursor.value().map_err(js_err)?;
                let key_ct = read_u8_field(&record, "key_ct")?;
                encrypted_keys.push((stored_kh, key_ct));
                cursor.continue_().map_err(js_err)?;
            }

            let mut keys = Vec::with_capacity(encrypted_keys.len());
            for (stored_kh, key_ct) in encrypted_keys {
                let decrypted = backend.decrypt_key(&bucket, &stored_kh, &key_ct).await?;
                keys.push(decrypted);
            }
            keys.sort();
            Ok(keys)
        })
    }

    fn clear(&self, bucket: String) -> BoxFuture<'_, Result<()>> {
        if let Err(error) = self.require_web_policy() {
            return futures::future::ready(Err(error)).boxed();
        }
        if let Some(memory) = &self.memory {
            let memory = Arc::clone(memory);
            return async move {
                let mut guard = memory.lock().map_err(|_| StorageError::Poisoned)?;
                guard.remove(&bucket);
                Ok(())
            }
            .boxed();
        }

        let db_name = match self.validated_db_name() {
            Ok(name) => name,
            Err(error) => return futures::future::ready(Err(error)).boxed(),
        };
        let options = self.options.clone();

        spawn_web(async move {
            let db = open_secure_idb(&db_name).await?;
            let backend = unlock_web_backend(&db, &options).await?;
            let bh = backend.bucket_hash_hex(&bucket).await?;

            let tx = db
                .transaction_with_str_and_mode(STORE_ENTRIES, IdbTransactionMode::Readwrite)
                .map_err(js_err)?;
            let store = tx.object_store(STORE_ENTRIES).map_err(js_err)?;
            let range = bucket_key_range(&bh)?;
            let _ = await_idb_request(&store.delete(range.as_ref()).map_err(js_err)?).await?;
            Ok(())
        })
    }
}

/// Startup initializer for Web [`SQLiteSecureKeyValueStore`], keyed by `dyn SecureKeyValueStore`.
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

enum WebCryptoBackend {
    Rust(KeyMaterial),
    Subtle {
        subtle: SubtleCrypto,
        aes_key: CryptoKey,
        hmac_key: CryptoKey,
    },
}

impl WebCryptoBackend {
    async fn bucket_hash_hex(&self, bucket: &str) -> Result<String> {
        match self {
            Self::Rust(keys) => Ok(bytes_to_hex(&keys.bucket_hash(bucket)?)),
            Self::Subtle {
                subtle, hmac_key, ..
            } => {
                let digest = subtle_hmac(subtle, hmac_key, bucket.as_bytes()).await?;
                Ok(bytes_to_hex(&digest))
            }
        }
    }

    async fn key_hash_hex(&self, bucket: &str, key: &str) -> Result<String> {
        match self {
            Self::Rust(keys) => Ok(bytes_to_hex(&keys.key_hash(bucket, key)?)),
            Self::Subtle {
                subtle, hmac_key, ..
            } => {
                let input = value_aad(bucket, key);
                let digest = subtle_hmac(subtle, hmac_key, &input).await?;
                Ok(bytes_to_hex(&digest))
            }
        }
    }

    async fn encrypt_key(&self, bucket: &str, key: &str) -> Result<Vec<u8>> {
        match self {
            Self::Rust(keys) => keys.encrypt_key(bucket, key),
            Self::Subtle {
                subtle, aes_key, ..
            } => subtle_encrypt(subtle, aes_key, key.as_bytes(), &key_aad(bucket)).await,
        }
    }

    async fn decrypt_key(
        &self,
        bucket: &str,
        expected_key_hash_hex: &str,
        key_ct: &[u8],
    ) -> Result<String> {
        match self {
            Self::Rust(keys) => {
                let expected = hex_to_bytes(expected_key_hash_hex)?;
                keys.decrypt_key(bucket, &expected, key_ct)
            }
            Self::Subtle {
                subtle, aes_key, ..
            } => {
                let bytes = subtle_decrypt(subtle, aes_key, key_ct, &key_aad(bucket)).await?;
                let key = String::from_utf8(bytes).map_err(|_| {
                    StorageError::DecryptionFailed("decrypted key is not valid UTF-8".into())
                })?;
                let computed = self.key_hash_hex(bucket, &key).await?;
                if !constant_time_eq(computed.as_bytes(), expected_key_hash_hex.as_bytes()) {
                    return Err(StorageError::DecryptionFailed(
                        "decrypted key does not match stored key_hash".into(),
                    ));
                }
                Ok(key)
            }
        }
    }

    async fn encrypt_value(&self, bucket: &str, key: &str, value: &[u8]) -> Result<Vec<u8>> {
        match self {
            Self::Rust(keys) => keys.encrypt_value(bucket, key, value),
            Self::Subtle {
                subtle, aes_key, ..
            } => subtle_encrypt(subtle, aes_key, value, &value_aad(bucket, key)).await,
        }
    }

    async fn decrypt_value(&self, bucket: &str, key: &str, value_ct: &[u8]) -> Result<Vec<u8>> {
        match self {
            Self::Rust(keys) => keys.decrypt_value(bucket, key, value_ct),
            Self::Subtle {
                subtle, aes_key, ..
            } => subtle_decrypt(subtle, aes_key, value_ct, &value_aad(bucket, key)).await,
        }
    }

    async fn verify_or_create_sentinel(&self, db: &IdbDatabase) -> Result<()> {
        if let Some(existing) = read_meta(db, META_KEY_CHECK).await? {
            let plaintext = match self {
                Self::Rust(keys) => {
                    keys.verify_key_check(&existing)?;
                    return Ok(());
                }
                Self::Subtle {
                    subtle, aes_key, ..
                } => subtle_decrypt(subtle, aes_key, &existing, KEY_CHECK_AAD).await?,
            };
            if !constant_time_eq(&plaintext, KEY_CHECK_PLAINTEXT) {
                return Err(StorageError::DecryptionFailed(
                    "stored WebCrypto key does not match existing secure database".into(),
                ));
            }
            return Ok(());
        }

        let sentinel = match self {
            Self::Rust(keys) => keys.create_key_check()?,
            Self::Subtle {
                subtle, aes_key, ..
            } => subtle_encrypt(subtle, aes_key, KEY_CHECK_PLAINTEXT, KEY_CHECK_AAD).await?,
        };
        write_meta(db, META_KEY_CHECK, &sentinel).await
    }
}

async fn open_secure_idb(db_name: &str) -> Result<IdbDatabase> {
    open_idb(
        db_name,
        SECURE_DB_VERSION,
        &[STORE_ENTRIES, STORE_META, STORE_KEYS],
    )
    .await
}

async fn unlock_web_backend(
    db: &IdbDatabase,
    options: &SQLiteSecureKeyValueOptions,
) -> Result<WebCryptoBackend> {
    let backend = if let Some(provider) = &options.key_provider {
        let mut master = provider.load_or_create_key()?;
        let keys = KeyMaterial::from_master_key(&master);
        zeroize_bytes(&mut master);
        WebCryptoBackend::Rust(keys?)
    } else if let Some(passphrase) = &options.passphrase {
        let (salt, iterations) = load_or_create_web_kdf(db, options.pbkdf2_iterations).await?;
        let mut master = derive_master_key_from_passphrase(passphrase, &salt, iterations);
        let keys = KeyMaterial::from_master_key(&master);
        zeroize_bytes(&mut master);
        WebCryptoBackend::Rust(keys?)
    } else if options.web_best_effort {
        let subtle = subtle_crypto()?;
        let aes_key = load_or_create_webcrypto_aes_key(db, &subtle).await?;
        let hmac_key = load_or_create_webcrypto_hmac_key(db, &subtle).await?;
        WebCryptoBackend::Subtle {
            subtle,
            aes_key,
            hmac_key,
        }
    } else {
        return Err(StorageError::WebOptInRequired(
            "SQLiteSecureKeyValueStore on Web requires a passphrase, KeyProvider, or explicit \
             web_best_effort(true) opt-in"
                .into(),
        ));
    };

    backend.verify_or_create_sentinel(db).await?;
    Ok(backend)
}

async fn load_or_create_web_kdf(
    db: &IdbDatabase,
    default_iterations: u32,
) -> Result<(Vec<u8>, u32)> {
    let salt = match read_meta(db, META_KDF_SALT).await? {
        Some(existing) => existing,
        None => {
            let mut fresh = [0u8; SALT_LEN];
            fill_random(&mut fresh)?;
            write_meta(db, META_KDF_SALT, &fresh).await?;
            fresh.to_vec()
        }
    };
    let iters_bytes = match read_meta(db, META_KDF_ITERATIONS).await? {
        Some(existing) => existing,
        None => {
            let bytes = default_iterations.max(1).to_be_bytes().to_vec();
            write_meta(db, META_KDF_ITERATIONS, &bytes).await?;
            bytes
        }
    };
    let arr: [u8; 4] = iters_bytes.try_into().map_err(|_| {
        StorageError::DecryptionFailed("stored PBKDF2 iteration count is corrupted".into())
    })?;
    let iterations = u32::from_be_bytes(arr);
    if iterations == 0 {
        return Err(StorageError::DecryptionFailed(
            "stored PBKDF2 iteration count is zero".into(),
        ));
    }
    Ok((salt, iterations))
}

async fn read_meta(db: &IdbDatabase, name: &str) -> Result<Option<Vec<u8>>> {
    let tx = db
        .transaction_with_str_and_mode(STORE_META, IdbTransactionMode::Readonly)
        .map_err(js_err)?;
    let store = tx.object_store(STORE_META).map_err(js_err)?;
    let val = await_idb_request(&store.get(&JsValue::from_str(name)).map_err(js_err)?).await?;
    if val.is_undefined() || val.is_null() {
        return Ok(None);
    }
    let arr = val.dyn_into::<Uint8Array>().map_err(|_| {
        StorageError::Backend("IndexedDB metadata value is not a Uint8Array".into())
    })?;
    Ok(Some(arr.to_vec()))
}

async fn write_meta(db: &IdbDatabase, name: &str, bytes: &[u8]) -> Result<()> {
    let tx = db
        .transaction_with_str_and_mode(STORE_META, IdbTransactionMode::Readwrite)
        .map_err(js_err)?;
    let store = tx.object_store(STORE_META).map_err(js_err)?;
    let arr = Uint8Array::from(bytes);
    let req = store
        .put_with_key(arr.as_ref(), &JsValue::from_str(name))
        .map_err(js_err)?;
    let _ = await_idb_request(&req).await?;
    Ok(())
}

fn subtle_crypto() -> Result<SubtleCrypto> {
    let window = web_sys::window().ok_or_else(|| {
        StorageError::Backend("browser Window is unavailable for WebCrypto".into())
    })?;
    let crypto = window.crypto().map_err(js_err)?;
    Ok(crypto.subtle())
}

async fn load_or_create_webcrypto_aes_key(
    db: &IdbDatabase,
    subtle: &SubtleCrypto,
) -> Result<CryptoKey> {
    if let Some(existing) = read_crypto_key(db, WEBCRYPTO_AES_KEY_ID).await? {
        return Ok(existing);
    }
    let params = AesKeyGenParams::new("AES-GCM", 256);
    let usages = Array::of2(&JsValue::from_str("encrypt"), &JsValue::from_str("decrypt"));
    let promise = subtle
        .generate_key_with_object(params.as_ref(), false, usages.as_ref())
        .map_err(js_err)?;
    let key_val = JsFuture::from(promise).await.map_err(js_err)?;
    let key = key_val
        .dyn_into::<CryptoKey>()
        .map_err(|_| StorageError::Backend("WebCrypto did not return a CryptoKey".into()))?;
    write_crypto_key(db, WEBCRYPTO_AES_KEY_ID, &key).await?;
    Ok(key)
}

async fn load_or_create_webcrypto_hmac_key(
    db: &IdbDatabase,
    subtle: &SubtleCrypto,
) -> Result<CryptoKey> {
    if let Some(existing) = read_crypto_key(db, WEBCRYPTO_HMAC_KEY_ID).await? {
        return Ok(existing);
    }
    let params = Object::new();
    Reflect::set(
        &params,
        &JsValue::from_str("name"),
        &JsValue::from_str("HMAC"),
    )
    .map_err(js_err)?;
    Reflect::set(
        &params,
        &JsValue::from_str("hash"),
        &JsValue::from_str("SHA-256"),
    )
    .map_err(js_err)?;
    Reflect::set(
        &params,
        &JsValue::from_str("length"),
        &JsValue::from_f64(256.0),
    )
    .map_err(js_err)?;
    let usages = Array::of1(&JsValue::from_str("sign"));
    let promise = subtle
        .generate_key_with_object(&params, false, usages.as_ref())
        .map_err(js_err)?;
    let key_val = JsFuture::from(promise).await.map_err(js_err)?;
    let key = key_val
        .dyn_into::<CryptoKey>()
        .map_err(|_| StorageError::Backend("WebCrypto did not return an HMAC CryptoKey".into()))?;
    write_crypto_key(db, WEBCRYPTO_HMAC_KEY_ID, &key).await?;
    Ok(key)
}

async fn read_crypto_key(db: &IdbDatabase, id: &str) -> Result<Option<CryptoKey>> {
    let tx = db
        .transaction_with_str_and_mode(STORE_KEYS, IdbTransactionMode::Readonly)
        .map_err(js_err)?;
    let store = tx.object_store(STORE_KEYS).map_err(js_err)?;
    let val = await_idb_request(&store.get(&JsValue::from_str(id)).map_err(js_err)?).await?;
    if val.is_undefined() || val.is_null() {
        return Ok(None);
    }
    let key = val
        .dyn_into::<CryptoKey>()
        .map_err(|_| StorageError::Backend("stored WebCrypto key has unexpected type".into()))?;
    Ok(Some(key))
}

async fn write_crypto_key(db: &IdbDatabase, id: &str, key: &CryptoKey) -> Result<()> {
    let tx = db
        .transaction_with_str_and_mode(STORE_KEYS, IdbTransactionMode::Readwrite)
        .map_err(js_err)?;
    let store = tx.object_store(STORE_KEYS).map_err(js_err)?;
    let req = store
        .put_with_key(key.as_ref(), &JsValue::from_str(id))
        .map_err(js_err)?;
    let _ = await_idb_request(&req).await?;
    Ok(())
}

async fn subtle_hmac(subtle: &SubtleCrypto, key: &CryptoKey, data: &[u8]) -> Result<Vec<u8>> {
    let promise = subtle
        .sign_with_str_and_u8_array("HMAC", key, data)
        .map_err(js_err)?;
    let result = JsFuture::from(promise).await.map_err(js_err)?;
    let buffer = result.dyn_into::<ArrayBuffer>().map_err(|_| {
        StorageError::Backend("WebCrypto HMAC did not return an ArrayBuffer".into())
    })?;
    Ok(Uint8Array::new(&buffer).to_vec())
}

async fn subtle_encrypt(
    subtle: &SubtleCrypto,
    key: &CryptoKey,
    plaintext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>> {
    let mut nonce = [0u8; NONCE_LEN];
    fill_random(&mut nonce)?;
    let iv = Uint8Array::from(&nonce[..]);
    let params = AesGcmParams::new("AES-GCM", iv.as_ref());
    let aad_arr = Uint8Array::from(aad);
    params.set_additional_data(aad_arr.as_ref());

    let promise = subtle
        .encrypt_with_object_and_u8_array(params.as_ref(), key, plaintext)
        .map_err(js_err)?;
    let result = JsFuture::from(promise).await.map_err(js_err)?;
    let buffer = result.dyn_into::<ArrayBuffer>().map_err(|_| {
        StorageError::Backend("WebCrypto encrypt did not return an ArrayBuffer".into())
    })?;
    let ct = Uint8Array::new(&buffer).to_vec();

    let mut envelope = Vec::with_capacity(1 + NONCE_LEN + ct.len());
    envelope.push(ENVELOPE_VERSION_V1);
    envelope.extend_from_slice(&nonce);
    envelope.extend_from_slice(&ct);
    Ok(envelope)
}

async fn subtle_decrypt(
    subtle: &SubtleCrypto,
    key: &CryptoKey,
    envelope: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>> {
    if envelope.len() < MIN_ENVELOPE_LEN {
        return Err(StorageError::DecryptionFailed(
            "stored ciphertext is truncated".into(),
        ));
    }
    if envelope[0] != ENVELOPE_VERSION_V1 {
        return Err(StorageError::DecryptionFailed(format!(
            "unsupported envelope version 0x{:02x}",
            envelope[0]
        )));
    }
    let iv = Uint8Array::from(&envelope[1..1 + NONCE_LEN]);
    let params = AesGcmParams::new("AES-GCM", iv.as_ref());
    let aad_arr = Uint8Array::from(aad);
    params.set_additional_data(aad_arr.as_ref());

    let ct = &envelope[1 + NONCE_LEN..];
    let promise = subtle
        .decrypt_with_object_and_u8_array(params.as_ref(), key, ct)
        .map_err(|_| StorageError::DecryptionFailed("WebCrypto decrypt failed".into()))?;
    let result = JsFuture::from(promise)
        .await
        .map_err(|_| StorageError::DecryptionFailed("WebCrypto authentication failed".into()))?;
    let buffer = result.dyn_into::<ArrayBuffer>().map_err(|_| {
        StorageError::DecryptionFailed("WebCrypto decrypt did not return an ArrayBuffer".into())
    })?;
    Ok(Uint8Array::new(&buffer).to_vec())
}

fn read_u8_field(record: &JsValue, field: &str) -> Result<Vec<u8>> {
    let val = Reflect::get(record, &JsValue::from_str(field)).map_err(js_err)?;
    let arr = val.dyn_into::<Uint8Array>().map_err(|_| {
        StorageError::DecryptionFailed(format!("IndexedDB field '{field}' is not a Uint8Array"))
    })?;
    Ok(arr.to_vec())
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

fn hex_to_bytes(hex: &str) -> Result<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return Err(StorageError::DecryptionFailed(
            "stored hex key_hash has odd length".into(),
        ));
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    for chunk in hex.as_bytes().as_chunks::<2>().0 {
        let hi = hex_nibble(chunk[0])?;
        let lo = hex_nibble(chunk[1])?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

fn hex_nibble(ch: u8) -> Result<u8> {
    match ch {
        b'0'..=b'9' => Ok(ch - b'0'),
        b'a'..=b'f' => Ok(ch - b'a' + 10),
        b'A'..=b'F' => Ok(ch - b'A' + 10),
        _ => Err(StorageError::DecryptionFailed(
            "stored hex key_hash contains invalid hex digit".into(),
        )),
    }
}
