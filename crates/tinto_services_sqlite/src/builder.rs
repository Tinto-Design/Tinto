//! `add_sqlite_storage` and `add_in_memory_sqlite_storage`: in Rust ([`SQLiteAppBuilderExt`]) and
//! in TS ([`SQLiteBuilder`], a class extension of the host's `TintoAppBuilder`).

use std::sync::Arc;

use nsh_core::prelude::*;
use tinto_app::AppBuilder;
use tinto_app::di::{StartupInitializationFailure, StartupService, StartupServiceType};
use tinto_app::services::sqlite::SQLiteStorage as SQLiteStorageTrait;
#[cfg(not(target_arch = "wasm32"))]
use tinto_app_nsh::EngineRunner;
use tinto_app_nsh::ts::{TintoAppBuilder, record};

#[cfg(not(target_arch = "wasm32"))]
use crate::native::{NativeSQLiteStorage as BackendStorage, SQLiteStartup};
use crate::options::SQLiteStorageOptions;
use crate::options_ts::SQLiteOptions as TsSQLiteOptions;
#[cfg(target_arch = "wasm32")]
use crate::web::{SQLiteStartup, WebSQLiteStorage as BackendStorage};

/// Registers Tinto's relational SQLite storage service on an app builder.
pub trait SQLiteAppBuilderExt: AppBuilder {
    /// Registers a persistent relational `dyn SQLiteStorage`, replacing any previously registered
    /// implementation.
    ///
    /// On native targets, opens a WAL-mode SQLite database per named DB on a dedicated worker
    /// thread (`tinto_sqlite_engine`). On Web (`wasm32`), opens `sqlite-wasm-rs` backed by
    /// `sqlite-wasm-vfs` (`relaxed-idb` IndexedDB VFS by default, or `opfs-sahpool` in a Dedicated
    /// Worker). The default database is opened and migrated during startup.
    fn add_sqlite_storage(
        self,
        configure: impl Fn(&mut SQLiteStorageOptions) + Send + Sync + 'static,
    ) -> Self {
        register_storage(self, configure, false)
    }

    /// Registers an in-memory relational `dyn SQLiteStorage` backed by real SQLite `:memory:`
    /// databases, replacing any previously registered implementation.
    ///
    /// Ideal for unit tests, headless TSX tests, and component previews: provides full relational
    /// SQLite semantics with zero disk or browser-storage artifacts.
    fn add_in_memory_sqlite_storage(
        self,
        configure: impl Fn(&mut SQLiteStorageOptions) + Send + Sync + 'static,
    ) -> Self {
        register_storage(self, configure, true)
    }
}

impl<T> SQLiteAppBuilderExt for T where T: AppBuilder {}

fn register_storage<B: AppBuilder>(
    mut builder: B,
    configure: impl Fn(&mut SQLiteStorageOptions) + Send + Sync + 'static,
    in_memory: bool,
) -> B {
    let mut options = SQLiteStorageOptions::default();
    configure(&mut options);

    let services = builder.services_mut();
    let storage_options = options;
    services.replace_service_factory_as::<BackendStorage>(move |_services| {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let runner = _services
                .service::<EngineRunner>()
                .map(|runner| (*runner).clone());
            Arc::new(BackendStorage::new(
                storage_options.clone(),
                in_memory,
                runner,
            ))
        }
        #[cfg(target_arch = "wasm32")]
        {
            Arc::new(BackendStorage::new(storage_options.clone(), in_memory))
        }
    });

    // Replace `dyn SQLiteStorage` before registering startup so any prior startup service keyed by
    // `dyn SQLiteStorage` is dropped first.
    services.replace_service_factory_as::<dyn SQLiteStorageTrait>(|services| {
        services
            .required_service::<BackendStorage>()
            .unwrap_or_else(|error| panic!("Tinto's SQLite storage service is registered: {error}"))
    });

    services.replace_service_factory_as::<SQLiteStartup>(|services| {
        Arc::new(SQLiteStartup::new(
            services
                .required_service::<BackendStorage>()
                .unwrap_or_else(|error| {
                    panic!("Tinto's SQLite storage service is registered: {error}")
                }),
        ))
    });

    services.add_startup_resolved_async(
        StartupServiceType::of::<dyn SQLiteStorageTrait>(),
        |context| {
            let startup = context.services().required_service::<SQLiteStartup>();
            Box::pin(async move {
                let startup = startup.map_err(|error| StartupInitializationFailure {
                    service: StartupServiceType::of::<dyn SQLiteStorageTrait>(),
                    message: error.to_string(),
                    timed_out: false,
                })?;
                Ok(startup as StartupService)
            })
        },
    );

    builder
}

/// The methods `tinto_services_sqlite` adds to TS's `TintoAppBuilder`.
pub struct SQLiteBuilder;

#[class_extension(TintoAppBuilder)]
impl SQLiteBuilder {
    /// Registers a persistent relational SQLite storage service as the app's `SQLiteStorage`,
    /// replacing any other; `configure` optionally sets the database name, path, migrations, or
    /// Web VFS mode (`options => { options.migration(1, "init", "..."); }`).
    #[allow(non_snake_case)]
    pub fn addSQLiteStorage(
        this: Instance<TintoAppBuilder>,
        #[args(options)] configure: Option<Callback<Instance<TsSQLiteOptions>>>,
    ) -> Result<Instance<TintoAppBuilder>, String> {
        let steps = record(TsSQLiteOptions::new(), configure, TsSQLiteOptions::take)?;
        TintoAppBuilder::extend_with(this, move |builder| {
            builder.add_sqlite_storage(move |options| {
                for step in &steps {
                    step.apply(options);
                }
            })
        })
    }

    /// Registers an in-memory relational SQLite storage service (`:memory:`) as the app's
    /// `SQLiteStorage`, replacing any other; `configure` optionally sets the default database name
    /// and startup migrations.
    #[allow(non_snake_case)]
    pub fn addInMemorySQLiteStorage(
        this: Instance<TintoAppBuilder>,
        #[args(options)] configure: Option<Callback<Instance<TsSQLiteOptions>>>,
    ) -> Result<Instance<TintoAppBuilder>, String> {
        let steps = record(TsSQLiteOptions::new(), configure, TsSQLiteOptions::take)?;
        TintoAppBuilder::extend_with(this, move |builder| {
            builder.add_in_memory_sqlite_storage(move |options| {
                for step in &steps {
                    step.apply(options);
                }
            })
        })
    }
}
