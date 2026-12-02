//! Tinto's logging service (`logging` feature): implementations of
//! [`tinto_app::services::logging::LoggingService`].
//!
//! - [`FileLoggingService`] (native targets): non-blocking, thread-safe, size-rotating UTF-8 text
//!   logger with ISO-8601 UTC millisecond timestamps, defaulting to `<data_dir>/logs/app.log`.
//! - [`InMemoryLoggingService`] (all targets including `wasm32`): bounded ring-buffer logger for
//!   tests, previews, and browser targets.
//! - Rust: `TintoAppBuilder::new().add_file_logging(|options| { ... })` and
//!   `.add_in_memory_logging(|options| { ... })` ([`LoggingAppBuilderExt`]).
//! - TS: `new TintoAppBuilder().addFileLogging(options => { ... })` and
//!   `.addInMemoryLogging(options => { ... })`, with the [`LoggingService`] class and
//!   `LoggingServiceContract` interface.
//! - The app's set: [`register`].

#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

mod builder;
#[cfg(not(target_arch = "wasm32"))]
mod file_logger;
mod in_memory;
mod options;
mod options_ts;
mod ts;

use nsh_core::element::Registry;
use tinto_app_nsh::ts::ContractRegistryExt as _;

pub use builder::{LoggingAppBuilderExt, LoggingBuilder};
#[cfg(not(target_arch = "wasm32"))]
pub use file_logger::FileLoggingService;
pub use in_memory::InMemoryLoggingService;
pub use options::{
    DEFAULT_FILE_NAME, DEFAULT_MAX_ENTRIES, DEFAULT_MAX_FILE_BYTES, DEFAULT_MAX_ROTATED_FILES,
    FileLoggingOptions, InMemoryLoggingOptions, MIN_MAX_FILE_BYTES,
};
pub use options_ts::{
    FileLoggingOptions as TsFileLoggingOptions, InMemoryLoggingOptions as TsInMemoryLoggingOptions,
};
pub use ts::{LOG_LEVEL, LOGGING_STATE, LoggingService, LoggingServiceContract};

/// Adds `tinto_services_logging`'s TS side to an app's set: the `LogLevel` and `LoggingState`
/// aliases, the [`LoggingService`] class and `LoggingServiceContract`, the chainable options
/// classes (`FileLoggingOptions`, `InMemoryLoggingOptions`), and `builder.addFileLogging(...)` /
/// `builder.addInMemoryLogging(...)`.
pub fn register(registry: &mut Registry) {
    registry
        .ts_alias(LOG_LEVEL)
        .ts_alias(LOGGING_STATE)
        .class::<TsFileLoggingOptions>()
        .class::<TsInMemoryLoggingOptions>()
        .contract_class::<LoggingServiceContract, LoggingService>()
        .class_extension::<LoggingBuilder>();
}
