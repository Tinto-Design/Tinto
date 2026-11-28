//! RayX's SQLite-backed standard and encrypted key-value storage services (`storage_sqlite`
//! feature).
//!
//! Wave 0 compiling stub: Wave 1 (`sqlite-kv`) replaces the placeholder builder implementations
//! with the full `SQLiteKeyValueStore` (native `rayx_sqlite_engine`, Web IndexedDB) and
//! `SQLiteSecureKeyValueStore` (native AEAD + OS keystore / passphrase, Web fail-closed +
//! optional `webBestEffort` WebCrypto).

#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

use nsh_core::element::Registry;
use nsh_core::prelude::*;
use rayx_app::AppBuilder;
use rayx_app_nsh::ts::RayXAppBuilder;

pub use rayx_app_nsh::services::storage_ts::{
    KeyValueStore, KeyValueStoreContract, STORAGE_CAPABILITIES, STORAGE_SECURITY_LEVEL,
    SecureKeyValueStore, SecureKeyValueStoreContract,
};

/// Options for configuring [`StorageSQLiteAppBuilderExt::add_sqlite_key_value_storage`].
#[derive(Clone, Debug, Default)]
pub struct SQLiteKeyValueOptions {
    /// Optional explicit database file path (native targets).
    pub path: Option<String>,
    /// Database name when resolved inside the app's data directory.
    pub database_name: Option<String>,
}

/// Options for configuring [`StorageSQLiteAppBuilderExt::add_sqlite_secure_key_value_storage`].
#[derive(Clone, Debug, Default)]
pub struct SQLiteSecureKeyValueOptions {
    /// Optional explicit database file path (native targets).
    pub path: Option<String>,
    /// Database name when resolved inside the app's data directory.
    pub database_name: Option<String>,
    /// Optional explicit best-effort WebCrypto opt-in on `wasm32`.
    pub web_best_effort: bool,
}

/// Registers RayX's SQLite-backed standard and encrypted key-value stores on an app builder.
pub trait StorageSQLiteAppBuilderExt: AppBuilder {
    /// Registers a SQLite-backed `dyn KeyValueStore`, replacing any previously registered store.
    fn add_sqlite_key_value_storage(
        self,
        configure: impl Fn(&mut SQLiteKeyValueOptions) + Send + Sync + 'static,
    ) -> Self {
        let mut options = SQLiteKeyValueOptions::default();
        configure(&mut options);
        self
    }

    /// Registers an encrypted SQLite-backed `dyn SecureKeyValueStore`, replacing any previously
    /// registered secure store.
    fn add_sqlite_secure_key_value_storage(
        self,
        configure: impl Fn(&mut SQLiteSecureKeyValueOptions) + Send + Sync + 'static,
    ) -> Self {
        let mut options = SQLiteSecureKeyValueOptions::default();
        configure(&mut options);
        self
    }
}

impl<T> StorageSQLiteAppBuilderExt for T where T: AppBuilder {}

/// The methods `rayx_services_storage_sqlite` adds to TS's `RayXAppBuilder`.
pub struct SQLiteStorageBuilder;

#[class_extension(RayXAppBuilder)]
impl SQLiteStorageBuilder {
    /// Registers a SQLite-backed persistent key-value store as the app's `KeyValueStore`,
    /// replacing any other.
    #[allow(non_snake_case)]
    pub fn addSQLiteKeyValueStorage(
        this: Instance<RayXAppBuilder>,
    ) -> Result<Instance<RayXAppBuilder>, String> {
        RayXAppBuilder::extend_with(this, |builder| builder.add_sqlite_key_value_storage(|_| {}))
    }

    /// Registers an encrypted SQLite-backed secure key-value store as the app's
    /// `SecureKeyValueStore`, replacing any other.
    #[allow(non_snake_case)]
    pub fn addSQLiteSecureKeyValueStorage(
        this: Instance<RayXAppBuilder>,
    ) -> Result<Instance<RayXAppBuilder>, String> {
        RayXAppBuilder::extend_with(this, |builder| {
            builder.add_sqlite_secure_key_value_storage(|_| {})
        })
    }
}

/// Adds `rayx_services_storage_sqlite`'s TS side to an app's set: the shared `KeyValueStore` /
/// `SecureKeyValueStore` contract classes and `builder.addSQLiteKeyValueStorage()` /
/// `builder.addSQLiteSecureKeyValueStorage()`.
pub fn register(registry: &mut Registry) {
    rayx_app_nsh::services::storage_ts::register_storage_contracts(registry);
    registry.class_extension::<SQLiteStorageBuilder>();
}
