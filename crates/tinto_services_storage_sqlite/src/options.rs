//! Configuration options and key-provider contracts for [`crate::SQLiteKeyValueStore`] and
//! [`crate::SQLiteSecureKeyValueStore`].

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use tinto_app::services::storage::{Result, StorageCapabilities, StorageSecurityLevel};

/// Default SQLite filename used by [`crate::SQLiteKeyValueStore`] inside NSH's app data
/// directory when no explicit `path` is configured.
pub const DEFAULT_KV_FILE_NAME: &str = "kv.sqlite";

/// Default SQLite filename used by [`crate::SQLiteSecureKeyValueStore`] inside NSH's app data
/// directory when no explicit `path` is configured.
pub const DEFAULT_SECURE_KV_FILE_NAME: &str = "secure-kv.sqlite";

/// Default IndexedDB database name used by [`crate::SQLiteKeyValueStore`] on Web (`wasm32`).
pub const DEFAULT_KV_DB_NAME: &str = "tinto-kv";

/// Default IndexedDB database name used by [`crate::SQLiteSecureKeyValueStore`] on Web (`wasm32`).
pub const DEFAULT_SECURE_KV_DB_NAME: &str = "tinto-secure-kv";

/// Default OS keystore service name when none is configured and no NSH app id is available.
pub const DEFAULT_KEYSTORE_SERVICE_NAME: &str = "tinto.secure-storage";

/// Default OS keystore account/entry name when none is configured.
pub const DEFAULT_KEYSTORE_ACCOUNT_NAME: &str = "master-key";

/// Default PBKDF2-HMAC-SHA256 iteration count used when deriving a master key from a passphrase.
pub const DEFAULT_PBKDF2_ITERATIONS: u32 = 100_000;

/// Provides or persists a 256-bit master key for [`crate::SQLiteSecureKeyValueStore`].
///
/// Implement this trait to integrate a custom key management service (KMS), hardware security
/// module, mobile platform keystore wrapper, or deterministic test key source.
pub trait KeyProvider: Send + Sync + 'static {
    /// Returns the 256-bit master key, generating and persisting one if it does not yet exist.
    fn load_or_create_key(&self) -> Result<[u8; 32]>;

    /// The cryptographic protection tier reported by [`StorageCapabilities::security_level`].
    fn security_level(&self) -> StorageSecurityLevel {
        StorageSecurityLevel::Passphrase
    }

    /// Whether key storage is backed by platform security hardware.
    fn hardware_backed(&self) -> bool {
        false
    }
}

/// A [`KeyProvider`] backed by a caller-supplied 256-bit key in memory (useful for custom KMS
/// bridges or tests).
#[derive(Clone)]
pub struct StaticKeyProvider {
    key: [u8; 32],
    security_level: StorageSecurityLevel,
    hardware_backed: bool,
}

impl StaticKeyProvider {
    /// Creates a provider returning `key` with [`StorageSecurityLevel::Passphrase`] and
    /// `hardware_backed = false`.
    pub fn new(key: [u8; 32]) -> Self {
        Self {
            key,
            security_level: StorageSecurityLevel::Passphrase,
            hardware_backed: false,
        }
    }

    /// Overrides the reported [`StorageSecurityLevel`].
    pub fn with_security_level(mut self, level: StorageSecurityLevel) -> Self {
        self.security_level = level;
        self
    }

    /// Overrides the reported `hardware_backed` flag.
    pub fn with_hardware_backed(mut self, hardware_backed: bool) -> Self {
        self.hardware_backed = hardware_backed;
        self
    }
}

impl fmt::Debug for StaticKeyProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StaticKeyProvider")
            .field("key", &"<redacted>")
            .field("security_level", &self.security_level)
            .field("hardware_backed", &self.hardware_backed)
            .finish()
    }
}

impl Drop for StaticKeyProvider {
    fn drop(&mut self) {
        self.key.fill(0);
        std::hint::black_box(&mut self.key);
    }
}

impl KeyProvider for StaticKeyProvider {
    fn load_or_create_key(&self) -> Result<[u8; 32]> {
        Ok(self.key)
    }

    fn security_level(&self) -> StorageSecurityLevel {
        self.security_level
    }

    fn hardware_backed(&self) -> bool {
        self.hardware_backed
    }
}

/// Options for configuring [`crate::StorageSQLiteAppBuilderExt::add_sqlite_key_value_storage`].
#[derive(Clone, Debug, Default)]
pub struct SQLiteKeyValueOptions {
    /// Optional explicit SQLite database file path on native targets.
    ///
    /// When omitted, the database is placed in NSH's app data directory (`data_dir()`) under
    /// [`file_name`](Self::file_name) (default [`DEFAULT_KV_FILE_NAME`]).
    pub path: Option<PathBuf>,
    /// Database filename used inside NSH's app data directory when [`path`](Self::path) is not
    /// set (defaults to `"kv.sqlite"`, validated via `tinto_sqlite_engine::validate_database_name`).
    pub file_name: Option<String>,
    /// IndexedDB database name used on Web (`wasm32`) targets (defaults to `"tinto-kv"`).
    pub db_name: Option<String>,
    /// When `true`, uses an ephemeral in-memory database (non-persistent; useful for tests).
    pub in_memory: bool,
}

impl SQLiteKeyValueOptions {
    /// Sets an explicit SQLite file path on native targets.
    pub fn path(&mut self, path: impl Into<PathBuf>) -> &mut Self {
        self.path = Some(path.into());
        self
    }

    /// Sets the database filename inside NSH's app data directory (default `"kv.sqlite"`).
    pub fn file_name(&mut self, name: impl Into<String>) -> &mut Self {
        self.file_name = Some(name.into());
        self
    }

    /// Sets the IndexedDB database name on Web (`wasm32`) targets (default `"tinto-kv"`).
    pub fn db_name(&mut self, name: impl Into<String>) -> &mut Self {
        self.db_name = Some(name.into());
        self
    }

    /// Uses an ephemeral in-memory database instead of a persistent file or IndexedDB store.
    pub fn in_memory(&mut self, enabled: bool) -> &mut Self {
        self.in_memory = enabled;
        self
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn resolved_file_name(&self) -> &str {
        self.file_name.as_deref().unwrap_or(DEFAULT_KV_FILE_NAME)
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn resolved_db_name(&self) -> &str {
        self.db_name.as_deref().unwrap_or(DEFAULT_KV_DB_NAME)
    }
}

/// Options for configuring [`crate::StorageSQLiteAppBuilderExt::add_sqlite_secure_key_value_storage`].
///
/// # Security Warning (Web)
///
/// On Web (`wasm32`), browsers provide no OS keychain/keystore daemon. By default,
/// [`crate::SQLiteSecureKeyValueStore`] **fails closed** with
/// [`tinto_app::services::storage::StorageError::WebOptInRequired`] unless you either:
///
/// 1. Provide a caller/user-supplied [`passphrase`](Self::passphrase) or custom
///    [`key_provider`](Self::key_provider) (so key material is never stored locally), **or**
/// 2. Explicitly opt into [`web_best_effort`](Self::web_best_effort)`(true)`, which encrypts
///    IndexedDB entries with a non-extractable WebCrypto `AES-256-GCM` `CryptoKey` stored in
///    IndexedDB and reports [`StorageSecurityLevel::WebBestEffort`].
///
/// **Important:** `web_best_effort(true)` protects against casual storage inspection and raw key
/// export only. It is **NOT XSS-proof** (any script running in the same origin can invoke the
/// stored `CryptoKey` handle) and **NOT protected against local browser-profile disk access**
/// without OS full-disk encryption. It is suitable for short-lived, revocable auth tokens, and
/// **NOT** for high-value permanent secrets.
#[derive(Clone)]
pub struct SQLiteSecureKeyValueOptions {
    /// Optional explicit SQLite database file path on native targets.
    ///
    /// When omitted, the database is placed in NSH's app data directory (`data_dir()`) under
    /// [`file_name`](Self::file_name) (default [`DEFAULT_SECURE_KV_FILE_NAME`]).
    pub path: Option<PathBuf>,
    /// Database filename used inside NSH's app data directory when [`path`](Self::path) is not
    /// set (defaults to `"secure-kv.sqlite"`, validated via
    /// `tinto_sqlite_engine::validate_database_name`).
    pub file_name: Option<String>,
    /// IndexedDB database name used on Web (`wasm32`) targets (defaults to `"tinto-secure-kv"`).
    pub db_name: Option<String>,
    /// OS keystore service name on native targets (defaults to `<app_id>.secure-storage` when
    /// available, else `"tinto.secure-storage"`).
    pub service_name: Option<String>,
    /// OS keystore account/entry name on native targets (defaults to `"master-key"`).
    pub account_name: Option<String>,
    /// Optional passphrase from which the 256-bit master key is derived using PBKDF2-HMAC-SHA256
    /// with a random salt persisted in the database metadata table.
    pub passphrase: Option<String>,
    /// Optional custom [`KeyProvider`] overriding both OS keystore and passphrase derivation.
    pub key_provider: Option<Arc<dyn KeyProvider>>,
    /// Explicit opt-in for browser best-effort encryption on Web (`wasm32`).
    ///
    /// # Security Warning (Web)
    ///
    /// Enabling `web_best_effort` stores a non-extractable WebCrypto `AES-256-GCM` `CryptoKey`
    /// in IndexedDB. This protects against casual inspection and raw key export only: it is
    /// **NOT XSS-proof** and **NOT protected against offline local browser-profile disk access**
    /// without OS full-disk encryption. Use only for short-lived/revocable tokens, never for
    /// high-value permanent secrets.
    pub web_best_effort: bool,
    /// PBKDF2-HMAC-SHA256 iteration count used when creating a new passphrase-derived database
    /// (defaults to [`DEFAULT_PBKDF2_ITERATIONS`]).
    pub pbkdf2_iterations: u32,
    /// When `true`, uses an ephemeral in-memory database (non-persistent; useful for tests).
    pub in_memory: bool,
}

impl Default for SQLiteSecureKeyValueOptions {
    fn default() -> Self {
        Self {
            path: None,
            file_name: None,
            db_name: None,
            service_name: None,
            account_name: None,
            passphrase: None,
            key_provider: None,
            web_best_effort: false,
            pbkdf2_iterations: DEFAULT_PBKDF2_ITERATIONS,
            in_memory: false,
        }
    }
}

impl fmt::Debug for SQLiteSecureKeyValueOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SQLiteSecureKeyValueOptions")
            .field("path", &self.path)
            .field("file_name", &self.file_name)
            .field("db_name", &self.db_name)
            .field("service_name", &self.service_name)
            .field("account_name", &self.account_name)
            .field(
                "passphrase",
                &self.passphrase.as_ref().map(|_| "<redacted>"),
            )
            .field(
                "key_provider",
                &self.key_provider.as_ref().map(|_| "<KeyProvider>"),
            )
            .field("web_best_effort", &self.web_best_effort)
            .field("pbkdf2_iterations", &self.pbkdf2_iterations)
            .field("in_memory", &self.in_memory)
            .finish()
    }
}

impl SQLiteSecureKeyValueOptions {
    /// Sets an explicit SQLite file path on native targets.
    pub fn path(&mut self, path: impl Into<PathBuf>) -> &mut Self {
        self.path = Some(path.into());
        self
    }

    /// Sets the database filename inside NSH's app data directory (default `"secure-kv.sqlite"`).
    pub fn file_name(&mut self, name: impl Into<String>) -> &mut Self {
        self.file_name = Some(name.into());
        self
    }

    /// Sets the IndexedDB database name on Web (`wasm32`) targets (default `"tinto-secure-kv"`).
    pub fn db_name(&mut self, name: impl Into<String>) -> &mut Self {
        self.db_name = Some(name.into());
        self
    }

    /// Sets the OS keystore service name on native targets.
    pub fn service_name(&mut self, name: impl Into<String>) -> &mut Self {
        self.service_name = Some(name.into());
        self
    }

    /// Sets the OS keystore account/entry name on native targets (default `"master-key"`).
    pub fn account_name(&mut self, name: impl Into<String>) -> &mut Self {
        self.account_name = Some(name.into());
        self
    }

    /// Derives the 256-bit master key from `passphrase` via PBKDF2-HMAC-SHA256 instead of using
    /// the OS keystore (works on native and Web).
    pub fn passphrase(&mut self, passphrase: impl Into<String>) -> &mut Self {
        self.passphrase = Some(passphrase.into());
        self
    }

    /// Uses a custom [`KeyProvider`] for the 256-bit master key, overriding OS keystore and
    /// passphrase derivation.
    pub fn key_provider(&mut self, provider: Arc<dyn KeyProvider>) -> &mut Self {
        self.key_provider = Some(provider);
        self
    }

    /// Opts into browser best-effort encryption on Web (`wasm32`) when neither a passphrase nor a
    /// custom [`KeyProvider`] is configured.
    ///
    /// # Security Warning (Web)
    ///
    /// `web_best_effort(true)` encrypts IndexedDB entries using a non-extractable WebCrypto
    /// `AES-256-GCM` `CryptoKey` stored in IndexedDB and reports
    /// [`StorageSecurityLevel::WebBestEffort`]. It protects against casual storage inspection and
    /// raw key export only: it is **NOT XSS-proof** and **NOT protected against local
    /// browser-profile disk access** without OS full-disk encryption. Suitable for short-lived,
    /// revocable auth tokens — **NOT** for high-value permanent secrets.
    pub fn web_best_effort(&mut self, enabled: bool) -> &mut Self {
        self.web_best_effort = enabled;
        self
    }

    /// Sets the PBKDF2-HMAC-SHA256 iteration count used when initializing a new
    /// passphrase-derived database (minimum 1; defaults to [`DEFAULT_PBKDF2_ITERATIONS`]).
    pub fn pbkdf2_iterations(&mut self, iterations: u32) -> &mut Self {
        self.pbkdf2_iterations = iterations.max(1);
        self
    }

    /// Uses an ephemeral in-memory database instead of a persistent file or IndexedDB store.
    pub fn in_memory(&mut self, enabled: bool) -> &mut Self {
        self.in_memory = enabled;
        self
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn resolved_file_name(&self) -> &str {
        self.file_name
            .as_deref()
            .unwrap_or(DEFAULT_SECURE_KV_FILE_NAME)
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn resolved_db_name(&self) -> &str {
        self.db_name.as_deref().unwrap_or(DEFAULT_SECURE_KV_DB_NAME)
    }

    pub(crate) fn capabilities(&self) -> StorageCapabilities {
        if let Some(provider) = &self.key_provider {
            return StorageCapabilities {
                persistent: !self.in_memory,
                secure: true,
                security_level: provider.security_level(),
                hardware_backed: provider.hardware_backed(),
            };
        }
        if self.passphrase.is_some() {
            return StorageCapabilities {
                persistent: !self.in_memory,
                secure: true,
                security_level: StorageSecurityLevel::Passphrase,
                hardware_backed: false,
            };
        }
        #[cfg(target_arch = "wasm32")]
        {
            StorageCapabilities {
                persistent: !self.in_memory,
                secure: true,
                security_level: if self.web_best_effort {
                    StorageSecurityLevel::WebBestEffort
                } else {
                    StorageSecurityLevel::None
                },
                hardware_backed: false,
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            StorageCapabilities {
                persistent: !self.in_memory,
                secure: true,
                security_level: StorageSecurityLevel::OsKeystore,
                hardware_backed: cfg!(any(target_os = "ios", target_os = "android")),
            }
        }
    }
}
