//! `add_sqlite_key_value_storage` and `add_sqlite_secure_key_value_storage`: in Rust
//! ([`StorageSQLiteAppBuilderExt`]) and in TS ([`SQLiteStorageBuilder`], a class extension of the
//! host's `TintoAppBuilder`).

use std::sync::Arc;

use nsh_core::prelude::*;
use tinto_app::AppBuilder;
use tinto_app::di::{StartupInitializationFailure, StartupService, StartupServiceType};
use tinto_app::services::storage::{KeyValueStore, SecureKeyValueStore};
use tinto_app_nsh::EngineRunner;
use tinto_app_nsh::ts::{TintoAppBuilder, record};

use crate::options::{SQLiteKeyValueOptions, SQLiteSecureKeyValueOptions};
use crate::options_ts::{
    SQLiteKeyValueOptions as TsSQLiteKeyValueOptions,
    SQLiteSecureKeyValueOptions as TsSQLiteSecureKeyValueOptions,
};
use crate::{
    SQLiteKeyValueStartup, SQLiteKeyValueStore, SQLiteSecureKeyValueStartup,
    SQLiteSecureKeyValueStore,
};

/// Registers Tinto's SQLite-backed standard and encrypted key-value stores on an app builder.
pub trait StorageSQLiteAppBuilderExt: AppBuilder {
    /// Registers a SQLite-backed `dyn KeyValueStore` (WAL SQLite on native targets, IndexedDB on
    /// Web), replacing any previously registered store, together with a startup initializer keyed
    /// by `dyn KeyValueStore` so downstream services (`InputMapService`, `HistoryService`, etc.)
    /// initialize after the database is open.
    fn add_sqlite_key_value_storage(
        mut self,
        configure: impl Fn(&mut SQLiteKeyValueOptions) + Send + Sync + 'static,
    ) -> Self {
        let mut options = SQLiteKeyValueOptions::default();
        configure(&mut options);

        let services = self.services_mut();
        services.replace_service_factory_as::<SQLiteKeyValueStore>(move |services| {
            Arc::new(SQLiteKeyValueStore::new(
                options.clone(),
                services
                    .service::<EngineRunner>()
                    .map(|runner| (*runner).clone()),
            ))
        });
        // Replaced before adding startup service: replacing `dyn KeyValueStore` drops any startup
        // services keyed by it.
        services.replace_service_factory_as::<dyn KeyValueStore>(|services| {
            services
                .required_service::<SQLiteKeyValueStore>()
                .unwrap_or_else(|error| {
                    panic!("Tinto's SQLite key-value store is registered: {error}")
                })
        });
        services.replace_service_factory_as::<SQLiteKeyValueStartup>(|services| {
            Arc::new(SQLiteKeyValueStartup::new(
                services
                    .required_service::<SQLiteKeyValueStore>()
                    .unwrap_or_else(|error| {
                        panic!("Tinto's SQLite key-value store is registered: {error}")
                    }),
            ))
        });
        services.add_startup_resolved_async(
            StartupServiceType::of::<dyn KeyValueStore>(),
            |context| {
                let startup = context
                    .services()
                    .required_service::<SQLiteKeyValueStartup>();
                Box::pin(async move {
                    let startup = startup.map_err(|error| StartupInitializationFailure {
                        service: StartupServiceType::of::<dyn KeyValueStore>(),
                        message: error.to_string(),
                        timed_out: false,
                    })?;
                    Ok(startup as StartupService)
                })
            },
        );
        self
    }

    /// Registers an encrypted SQLite-backed `dyn SecureKeyValueStore`, replacing any previously
    /// registered secure store, together with a startup initializer keyed by
    /// `dyn SecureKeyValueStore`.
    ///
    /// - **Native targets:** AES-256-GCM + HKDF-SHA256 + HMAC-SHA256 over WAL SQLite with
    ///   `PRAGMA secure_delete = ON`, encrypting both keys and values. Uses the native OS keystore
    ///   by default (failing closed with `KeystoreUnavailable` if unreachable), or a caller
    ///   passphrase / custom [`crate::KeyProvider`].
    /// - **Web (`wasm32`):** Fails closed with `WebOptInRequired` by default unless a passphrase /
    ///   [`crate::KeyProvider`] or explicit `web_best_effort(true)` is configured.
    ///
    /// # Security Warning (Web)
    ///
    /// Enabling `options.web_best_effort(true)` on Web stores a non-extractable WebCrypto
    /// `AES-256-GCM` `CryptoKey` in IndexedDB and reports `StorageSecurityLevel::WebBestEffort`.
    /// It protects against casual storage inspection and raw key export only: it is **NOT
    /// XSS-proof** and **NOT protected against local browser-profile disk access** without OS
    /// full-disk encryption. Suitable for short-lived, revocable auth tokens — **NOT** for
    /// high-value permanent secrets.
    fn add_sqlite_secure_key_value_storage(
        mut self,
        configure: impl Fn(&mut SQLiteSecureKeyValueOptions) + Send + Sync + 'static,
    ) -> Self {
        let mut options = SQLiteSecureKeyValueOptions::default();
        configure(&mut options);

        let services = self.services_mut();
        services.replace_service_factory_as::<SQLiteSecureKeyValueStore>(move |services| {
            Arc::new(SQLiteSecureKeyValueStore::new(
                options.clone(),
                services
                    .service::<EngineRunner>()
                    .map(|runner| (*runner).clone()),
            ))
        });
        // Replaced before adding startup service: replacing `dyn SecureKeyValueStore` drops any
        // startup services keyed by it.
        services.replace_service_factory_as::<dyn SecureKeyValueStore>(|services| {
            services
                .required_service::<SQLiteSecureKeyValueStore>()
                .unwrap_or_else(|error| {
                    panic!("Tinto's SQLite secure key-value store is registered: {error}")
                })
        });
        services.replace_service_factory_as::<SQLiteSecureKeyValueStartup>(|services| {
            Arc::new(SQLiteSecureKeyValueStartup::new(
                services
                    .required_service::<SQLiteSecureKeyValueStore>()
                    .unwrap_or_else(|error| {
                        panic!("Tinto's SQLite secure key-value store is registered: {error}")
                    }),
            ))
        });
        services.add_startup_resolved_async(
            StartupServiceType::of::<dyn SecureKeyValueStore>(),
            |context| {
                let startup = context
                    .services()
                    .required_service::<SQLiteSecureKeyValueStartup>();
                Box::pin(async move {
                    let startup = startup.map_err(|error| StartupInitializationFailure {
                        service: StartupServiceType::of::<dyn SecureKeyValueStore>(),
                        message: error.to_string(),
                        timed_out: false,
                    })?;
                    Ok(startup as StartupService)
                })
            },
        );
        self
    }
}

impl<T> StorageSQLiteAppBuilderExt for T where T: AppBuilder {}

/// The methods `tinto_services_storage_sqlite` adds to TS's `TintoAppBuilder`.
pub struct SQLiteStorageBuilder;

#[class_extension(TintoAppBuilder)]
impl SQLiteStorageBuilder {
    /// Registers a SQLite-backed persistent key-value store (WAL SQLite on native, IndexedDB on
    /// Web) as the app's `KeyValueStore`, replacing any other. Pass an optional `configure`
    /// callback to set `path`, `fileName`, `dbName`, or `inMemory`.
    #[allow(non_snake_case)]
    pub fn addSQLiteKeyValueStorage(
        this: Instance<TintoAppBuilder>,
        #[args(options)] configure: Option<Callback<Instance<TsSQLiteKeyValueOptions>>>,
    ) -> Result<Instance<TintoAppBuilder>, String> {
        let steps = record(
            TsSQLiteKeyValueOptions::new(),
            configure,
            TsSQLiteKeyValueOptions::take,
        )?;
        TintoAppBuilder::extend_with(this, move |builder| {
            builder.add_sqlite_key_value_storage(move |options| {
                for step in &steps {
                    step.apply(options);
                }
            })
        })
    }

    /// Registers an encrypted SQLite-backed secure key-value store as the app's
    /// `SecureKeyValueStore`, replacing any other. Pass an optional `configure` callback to set
    /// `path`, `fileName`, `dbName`, `serviceName`, `accountName`, `passphrase`, `webBestEffort`,
    /// `pbkdf2Iterations`, or `inMemory`.
    ///
    /// **Security Warning (Web):** On Web (`wasm32`), this store **fails closed by default**
    /// unless you configure `options.passphrase(...)` or explicitly opt into
    /// `options.webBestEffort(true)`. `webBestEffort(true)` encrypts IndexedDB entries using a
    /// non-extractable WebCrypto AES-256-GCM `CryptoKey` stored in IndexedDB and reports
    /// `securityLevel: "webBestEffort"`. It protects against casual storage inspection and raw
    /// key export only: it is **NOT XSS-proof** and **NOT protected against local browser-profile
    /// disk access** without OS full-disk encryption. Suitable for short-lived, revocable auth
    /// tokens — **NOT** for high-value permanent secrets.
    #[allow(non_snake_case)]
    pub fn addSQLiteSecureKeyValueStorage(
        this: Instance<TintoAppBuilder>,
        #[args(options)] configure: Option<Callback<Instance<TsSQLiteSecureKeyValueOptions>>>,
    ) -> Result<Instance<TintoAppBuilder>, String> {
        let steps = record(
            TsSQLiteSecureKeyValueOptions::new(),
            configure,
            TsSQLiteSecureKeyValueOptions::take,
        )?;
        TintoAppBuilder::extend_with(this, move |builder| {
            builder.add_sqlite_secure_key_value_storage(move |options| {
                for step in &steps {
                    step.apply(options);
                }
            })
        })
    }
}
