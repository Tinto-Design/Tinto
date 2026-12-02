//! `add_default_key_value_store`, `add_in_memory_key_value_store`, and
//! `add_in_memory_secure_key_value_store`: in Rust ([`StorageAppBuilderExt`]) and in TS
//! ([`StorageBuilder`], a class extension of the host's `TintoAppBuilder`).

use std::sync::Arc;

use nsh_core::prelude::*;
use tinto_app::AppBuilder;
use tinto_app::di::{StartupInitializationFailure, StartupService, StartupServiceType};
use tinto_app::services::storage::{KeyValueStore, SecureKeyValueStore};
use tinto_app_nsh::EngineRunner;
use tinto_app_nsh::ts::TintoAppBuilder;

use crate::memory::{InMemoryKeyValueStore, InMemorySecureKeyValueStore};
use crate::nsh_store::{DefaultKeyValueStore, StorageStartup};

/// Registers Tinto's default (NSH-backed) and in-memory key-value stores on an app builder.
pub trait StorageAppBuilderExt: AppBuilder {
    /// Registers Tinto's default store on NSH's storage as the app's `dyn KeyValueStore`,
    /// replacing any other: a startup service that has NSH load what the device's storage holds
    /// on the engine thread when the app starts; then it reads and writes NSH's storage from any
    /// thread (on the engine thread, through the surface's engine runner elsewhere). Its values
    /// persist. NSH shares one storage's entries between every surface (window, engine) given the
    /// same backend, so their stores read each other's writes.
    fn add_default_key_value_store(mut self) -> Self {
        let services = self.services_mut();
        services.replace_service_factory_as::<DefaultKeyValueStore>(|services| {
            Arc::new(DefaultKeyValueStore::new(
                services
                    .service::<EngineRunner>()
                    .map(|runner| (*runner).clone()),
            ))
        });
        // Replaced before the startup service is added: replacing `dyn KeyValueStore` drops the
        // startup services keyed by it.
        services.replace_service_factory_as::<dyn KeyValueStore>(|services| {
            services
                .required_service::<DefaultKeyValueStore>()
                .unwrap_or_else(|error| panic!("Tinto's key-value store is registered: {error}"))
        });
        services.replace_service_factory_as::<StorageStartup>(|services| {
            Arc::new(StorageStartup::new(
                services
                    .required_service::<DefaultKeyValueStore>()
                    .unwrap_or_else(|error| {
                        panic!("Tinto's key-value store is registered: {error}")
                    }),
            ))
        });
        services.add_startup_resolved_async(
            StartupServiceType::of::<dyn KeyValueStore>(),
            |context| {
                let startup = context.services().required_service::<StorageStartup>();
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

    /// Registers an [`InMemoryKeyValueStore`] as the app's `dyn KeyValueStore`, replacing any
    /// other: values kept for the app's life.
    fn add_in_memory_key_value_store(mut self) -> Self {
        self.services_mut()
            .replace_service_factory_as::<dyn KeyValueStore>(|_| {
                Arc::new(InMemoryKeyValueStore::new())
            });
        self
    }

    /// Registers an [`InMemorySecureKeyValueStore`] as the app's `dyn SecureKeyValueStore`,
    /// replacing any other: values kept in memory for the app's life (for tests and previews).
    fn add_in_memory_secure_key_value_store(mut self) -> Self {
        self.services_mut()
            .replace_service_factory_as::<dyn SecureKeyValueStore>(|_| {
                Arc::new(InMemorySecureKeyValueStore::new())
            });
        self
    }
}

impl<T> StorageAppBuilderExt for T where T: AppBuilder {}

/// The methods `tinto_services_storage` adds to TS's `TintoAppBuilder`.
pub struct StorageBuilder;

#[class_extension(TintoAppBuilder)]
impl StorageBuilder {
    /// Registers the app's default key-value store (on NSH, NSH's persistent storage), replacing
    /// any other.
    pub fn add_default_key_value_store(
        this: Instance<TintoAppBuilder>,
    ) -> Result<Instance<TintoAppBuilder>, String> {
        TintoAppBuilder::extend_with(this, StorageAppBuilderExt::add_default_key_value_store)
    }

    /// Registers a key-value store kept in memory for the app's life as the app's key-value
    /// store, replacing any other: nothing persists.
    pub fn add_in_memory_key_value_store(
        this: Instance<TintoAppBuilder>,
    ) -> Result<Instance<TintoAppBuilder>, String> {
        TintoAppBuilder::extend_with(this, StorageAppBuilderExt::add_in_memory_key_value_store)
    }

    /// Registers a secure key-value store kept in memory for the app's life as the app's
    /// `SecureKeyValueStore`, replacing any other: nothing persists and values are not encrypted
    /// (intended for tests and previews).
    pub fn add_in_memory_secure_key_value_store(
        this: Instance<TintoAppBuilder>,
    ) -> Result<Instance<TintoAppBuilder>, String> {
        TintoAppBuilder::extend_with(
            this,
            StorageAppBuilderExt::add_in_memory_secure_key_value_store,
        )
    }
}
