//! Tinto's SQLite-backed standard and encrypted key-value storage services (`storage_sqlite`
//! feature).
//!
//! - [`SQLiteKeyValueStore`] implements [`tinto_app::services::storage::KeyValueStore`]:
//!   - **Native (Windows, macOS, Linux, iOS, Android):** WAL-mode SQLite via `tinto_sqlite_engine`
//!     with coalescable writes and `WITHOUT ROWID` primary key `(bucket, key)`.
//!   - **Web (`wasm32`):** IndexedDB object store `kv_entries` with composite key `[bucket, key]`.
//! - [`SQLiteSecureKeyValueStore`] implements [`tinto_app::services::storage::SecureKeyValueStore`]:
//!   - **Native:** App-level AES-256-GCM + HKDF-SHA256 + HMAC-SHA256 envelope encrypting both keys
//!     and values with `bucket || 0x00 || key` AAD and `PRAGMA secure_delete = ON`, backed by the
//!     native OS keystore (failing closed when unavailable) or a caller passphrase /
//!     [`KeyProvider`].
//!   - **Web (`wasm32`):** Fails closed with `StorageError::WebOptInRequired` by default unless a
//!     passphrase / [`KeyProvider`] or explicit `web_best_effort(true)` (non-extractable WebCrypto
//!     AES-256-GCM `CryptoKey` in IndexedDB) is configured.
//!
//! - Rust: `TintoAppBuilder::new().add_sqlite_key_value_storage(|options| { ... })` and
//!   `.add_sqlite_secure_key_value_storage(|options| { ... })` ([`StorageSQLiteAppBuilderExt`]).
//! - TS: `new TintoAppBuilder().addSQLiteKeyValueStorage(options => { ... })` and
//!   `.addSQLiteSecureKeyValueStorage(options => { ... })`, with the shared [`KeyValueStore`] and
//!   [`SecureKeyValueStore`] contract classes.
//! - The app's set: [`register`].

#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

mod builder;
mod crypto;
#[cfg(not(target_arch = "wasm32"))]
mod keystore;
#[cfg(not(target_arch = "wasm32"))]
mod native_kv;
#[cfg(not(target_arch = "wasm32"))]
mod native_secure_kv;
mod options;
mod options_ts;
#[cfg(target_arch = "wasm32")]
mod web_kv;
#[cfg(target_arch = "wasm32")]
mod web_secure_kv;

use nsh_core::element::Registry;

pub use builder::{SQLiteStorageBuilder, StorageSQLiteAppBuilderExt};
#[cfg(not(target_arch = "wasm32"))]
pub use native_kv::SQLiteKeyValueStore;
#[cfg(not(target_arch = "wasm32"))]
pub use native_secure_kv::SQLiteSecureKeyValueStore;
pub use options::{
    DEFAULT_KEYSTORE_ACCOUNT_NAME, DEFAULT_KEYSTORE_SERVICE_NAME, DEFAULT_KV_DB_NAME,
    DEFAULT_KV_FILE_NAME, DEFAULT_PBKDF2_ITERATIONS, DEFAULT_SECURE_KV_DB_NAME,
    DEFAULT_SECURE_KV_FILE_NAME, KeyProvider, SQLiteKeyValueOptions, SQLiteSecureKeyValueOptions,
    StaticKeyProvider,
};
pub use options_ts::{
    SQLiteKeyValueOptions as TsSQLiteKeyValueOptions,
    SQLiteSecureKeyValueOptions as TsSQLiteSecureKeyValueOptions,
};
pub use tinto_app_nsh::services::storage_ts::{
    KeyValueStore, KeyValueStoreContract, STORAGE_CAPABILITIES, STORAGE_SECURITY_LEVEL,
    SecureKeyValueStore, SecureKeyValueStoreContract,
};
#[cfg(not(target_arch = "wasm32"))]
pub use tinto_sqlite_engine::{CheckpointMode, CheckpointResult};
#[cfg(target_arch = "wasm32")]
pub use web_kv::SQLiteKeyValueStore;
#[cfg(target_arch = "wasm32")]
pub use web_secure_kv::SQLiteSecureKeyValueStore;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native_kv::SQLiteKeyValueStartup;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native_secure_kv::SQLiteSecureKeyValueStartup;
#[cfg(target_arch = "wasm32")]
pub(crate) use web_kv::SQLiteKeyValueStartup;
#[cfg(target_arch = "wasm32")]
pub(crate) use web_secure_kv::SQLiteSecureKeyValueStartup;

/// Adds `tinto_services_storage_sqlite`'s TS side to an app's set: the shared `KeyValueStore` /
/// `SecureKeyValueStore` contract classes (registered idempotently so enabling both `storage` and
/// `storage_sqlite` never conflicts), the option builder classes (`SQLiteKeyValueOptions`,
/// `SQLiteSecureKeyValueOptions`), and `builder.addSQLiteKeyValueStorage(...)` /
/// `builder.addSQLiteSecureKeyValueStorage(...)`.
pub fn register(registry: &mut Registry) {
    tinto_app_nsh::services::storage_ts::register_storage_contracts(registry);
    registry
        .class::<TsSQLiteKeyValueOptions>()
        .class::<TsSQLiteSecureKeyValueOptions>()
        .class_extension::<SQLiteStorageBuilder>();
}
