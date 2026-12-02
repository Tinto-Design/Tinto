//! `add_file_logging` and `add_in_memory_logging`: in Rust ([`LoggingAppBuilderExt`]) and in TS
//! ([`LoggingBuilder`], a class extension of the host's `TintoAppBuilder`).

use std::sync::Arc;

use nsh_core::prelude::*;
use tinto_app::AppBuilder;
#[cfg(not(target_arch = "wasm32"))]
use tinto_app::di::{StartupInitializationFailure, StartupService, StartupServiceType};
use tinto_app::services::logging::LoggingService;
#[cfg(not(target_arch = "wasm32"))]
use tinto_app_nsh::EngineRunner;
use tinto_app_nsh::ts::{TintoAppBuilder, record};

#[cfg(not(target_arch = "wasm32"))]
use crate::file_logger::{FileLoggingService, FileLoggingStartup};
use crate::in_memory::InMemoryLoggingService;
use crate::options::{FileLoggingOptions, InMemoryLoggingOptions};
use crate::options_ts::{
    FileLoggingOptions as TsFileLoggingOptions, InMemoryLoggingOptions as TsInMemoryLoggingOptions,
};

/// Registers Tinto's logging services on an app builder.
pub trait LoggingAppBuilderExt: AppBuilder {
    /// Registers a file-backed rotating [`LoggingService`] (replacing any previously registered
    /// logger).
    ///
    /// On native targets, writes UTF-8 text lines to `<directory>/<file_name>` (defaulting to
    /// `<data_dir>/logs/app.log` via NSH's `data_dir()`, falling back to `<temp_dir>/tinto-logs`).
    /// On `wasm32`, falls back gracefully to [`InMemoryLoggingService`] with the configured
    /// `min_level`.
    fn add_file_logging(
        mut self,
        configure: impl Fn(&mut FileLoggingOptions) + Send + Sync + 'static,
    ) -> Self {
        let mut options = FileLoggingOptions::default();
        configure(&mut options);

        #[cfg(not(target_arch = "wasm32"))]
        {
            let services = self.services_mut();
            services.replace_service_factory_as::<FileLoggingService>(move |services| {
                Arc::new(FileLoggingService::from_options(
                    options.clone(),
                    services
                        .service::<EngineRunner>()
                        .map(|runner| (*runner).clone()),
                ))
            });
            // Replace `dyn LoggingService` before registering the startup service so any prior
            // startup initializer keyed by `dyn LoggingService` is cleared cleanly.
            services.replace_service_factory_as::<dyn LoggingService>(|services| {
                services
                    .required_service::<FileLoggingService>()
                    .unwrap_or_else(|error| {
                        panic!("Tinto's file logging service is registered: {error}")
                    })
            });
            services.replace_service_factory_as::<FileLoggingStartup>(|services| {
                Arc::new(FileLoggingStartup::new(
                    services
                        .required_service::<FileLoggingService>()
                        .unwrap_or_else(|error| {
                            panic!("Tinto's file logging service is registered: {error}")
                        }),
                ))
            });
            services.add_startup_resolved_async(
                StartupServiceType::of::<dyn LoggingService>(),
                |context| {
                    let startup = context.services().required_service::<FileLoggingStartup>();
                    Box::pin(async move {
                        let startup = startup.map_err(|error| StartupInitializationFailure {
                            service: StartupServiceType::of::<dyn LoggingService>(),
                            message: error.to_string(),
                            timed_out: false,
                        })?;
                        Ok(startup as StartupService)
                    })
                },
            );
            self
        }

        #[cfg(target_arch = "wasm32")]
        {
            let min_level = options.min_level;
            self.add_in_memory_logging(move |mem| {
                mem.min_level(min_level);
            })
        }
    }

    /// Registers a bounded in-memory [`LoggingService`] (replacing any previously registered
    /// logger). Works on all targets including `wasm32`.
    fn add_in_memory_logging(
        mut self,
        configure: impl Fn(&mut InMemoryLoggingOptions) + Send + Sync + 'static,
    ) -> Self {
        let mut options = InMemoryLoggingOptions::default();
        configure(&mut options);

        let services = self.services_mut();
        services.replace_service_factory_as::<InMemoryLoggingService>(move |_| {
            Arc::new(InMemoryLoggingService::new(options.clone()))
        });
        services.replace_service_factory_as::<dyn LoggingService>(|services| {
            services
                .required_service::<InMemoryLoggingService>()
                .unwrap_or_else(|error| {
                    panic!("Tinto's in-memory logging service is registered: {error}")
                })
        });
        self
    }
}

impl<T> LoggingAppBuilderExt for T where T: AppBuilder {}

/// The methods `tinto_services_logging` adds to TS's `TintoAppBuilder`.
pub struct LoggingBuilder;

#[class_extension(TintoAppBuilder)]
impl LoggingBuilder {
    /// Registers a file-backed rotating `LoggingService` (falling back to in-memory on `wasm32`),
    /// replacing any previously registered logger. Pass an optional `configure` callback to set
    /// `directory`, `fileName`, `minLevel`, `maxFileBytes`, `maxRotatedFiles`, or `alsoStderr`.
    pub fn add_file_logging(
        this: Instance<TintoAppBuilder>,
        #[args(options)] configure: Option<Callback<Instance<TsFileLoggingOptions>>>,
    ) -> Result<Instance<TintoAppBuilder>, String> {
        let steps = record(
            TsFileLoggingOptions::new(),
            configure,
            TsFileLoggingOptions::take,
        )?;
        TintoAppBuilder::extend_with(this, move |builder| {
            builder.add_file_logging(move |options| {
                for step in &steps {
                    step.apply(options);
                }
            })
        })
    }

    /// Registers a bounded in-memory `LoggingService`, replacing any previously registered logger.
    /// Pass an optional `configure` callback to set `minLevel` or `maxEntries`.
    pub fn add_in_memory_logging(
        this: Instance<TintoAppBuilder>,
        #[args(options)] configure: Option<Callback<Instance<TsInMemoryLoggingOptions>>>,
    ) -> Result<Instance<TintoAppBuilder>, String> {
        let steps = record(
            TsInMemoryLoggingOptions::new(),
            configure,
            TsInMemoryLoggingOptions::take,
        )?;
        TintoAppBuilder::extend_with(this, move |builder| {
            builder.add_in_memory_logging(move |options| {
                for step in &steps {
                    step.apply(options);
                }
            })
        })
    }
}
