//! The logging service for TSX: contract adapter, TS type aliases, and the [`LoggingService`]
//! service class.

use std::sync::Arc;

use nsh_core::JsonValue;
use nsh_core::element::TsAlias;
use nsh_core::prelude::*;
use tinto_app::services::logging::{LoggingError, LoggingService as Logging, LoggingState};
use tinto_app::{ChangeSubscription, StateCell};
use tinto_app_nsh::ts::{Listeners, ServiceClass, json};

tinto_app_nsh::contract_nsh!(
    tinto_app::services::logging::LoggingService as LoggingServiceContract
);

/// Log severity threshold and entry level in TS.
pub const LOG_LEVEL: TsAlias = TsAlias {
    name: "LogLevel",
    ts: "\"trace\" | \"debug\" | \"info\" | \"warn\" | \"error\" | \"off\"",
    doc: "Log severity level: the JSON of Rust's `LogLevel`.",
};

/// Published logging state in TS.
pub const LOGGING_STATE: TsAlias = TsAlias {
    name: "LoggingState",
    ts: "{ minLevel: LogLevel; filePath: string | null }",
    doc: "Current minimum severity level and active log file path (when file-backed): the JSON of Rust's `LoggingState`.",
};

/// The app's logging service, for TSX: `services.getRequiredService(LoggingService)`.
///
/// Wraps whichever `dyn LoggingService` is registered (Tinto's `addFileLogging` /
/// `addInMemoryLogging`, or a custom Rust/TS implementation of `LoggingServiceContract`).
#[class]
pub struct LoggingService {
    service: Arc<dyn Logging>,
    listeners: Listeners,
}

impl ServiceClass for LoggingService {
    type Service = dyn Logging;

    fn wrap(service: Arc<dyn Logging>) -> Self {
        Self {
            service,
            listeners: Listeners::default(),
        }
    }
}

fn service(this: &Instance<LoggingService>) -> Arc<dyn Logging> {
    this.with(|this| Arc::clone(&this.service))
}

#[class]
impl LoggingService {
    /// The contract this class is the token of (TS types only: `null` at run time).
    #[getter]
    #[ts("(): LoggingServiceContract | null")]
    pub fn contract(&self) -> Option<bool> {
        None
    }

    /// Current minimum severity level accepted by the logger.
    #[getter]
    #[ts("(): LogLevel")]
    pub fn min_level(&self) -> String {
        self.service.min_level().as_str().to_owned()
    }

    /// Active log file path when backed by a file sink, or `null` otherwise.
    #[getter]
    #[ts("(): string | null")]
    pub fn log_file_path(&self) -> Option<String> {
        self.service.log_file_path()
    }

    /// Writes a non-blocking log entry at `level` for `target`.
    #[ts("(level: LogLevel, target: string, message: string): void")]
    pub fn log(&self, level: String, target: String, message: String) {
        self.service.write(level, target, message);
    }

    /// Writes a `"trace"`-level log entry for `target`.
    pub fn trace(&self, target: String, message: String) {
        self.service.trace(target, message);
    }

    /// Writes a `"debug"`-level log entry for `target`.
    pub fn debug(&self, target: String, message: String) {
        self.service.debug(target, message);
    }

    /// Writes an `"info"`-level log entry for `target`.
    pub fn info(&self, target: String, message: String) {
        self.service.info(target, message);
    }

    /// Writes a `"warn"`-level log entry for `target`.
    pub fn warn(&self, target: String, message: String) {
        self.service.warn(target, message);
    }

    /// Writes an `"error"`-level log entry for `target`.
    pub fn error(&self, target: String, message: String) {
        self.service.error(target, message);
    }

    /// Updates the minimum severity level at runtime.
    #[ts("(level: LogLevel): void")]
    pub fn set_min_level(&self, level: String) {
        self.service.set_min_level(level);
    }

    /// Flushes all buffered log entries to the underlying sink.
    pub async fn flush(this: Instance<Self>) -> Result<(), String> {
        service(&this)
            .flush()
            .await
            .map_err(|error| error.to_string())
    }

    /// Calls `listener` whenever the published logging state changes, until the returned stop
    /// function is called (or the enclosing reactive owner or this object is disposed).
    #[ts("(listener: (state: LoggingState) => void): () => void")]
    pub fn on_change(
        &mut self,
        #[args(state)] listener: Callback<JsonValue>,
    ) -> Result<Stop, String> {
        let service = Arc::clone(&self.service);
        self.listeners.listen(listener, move |post| {
            Ok::<ChangeSubscription, String>(
                service
                    .logging()
                    .subscribe(move |state| post(json(&**state))),
            )
        })
    }
}

impl LoggingService {
    /// The underlying Rust service, for Rust bridges taking an `Instance<LoggingService>`.
    pub fn service(&self) -> &Arc<dyn Logging> {
        &self.service
    }
}
