//! Application logging: structured log levels, published logging state ([`LoggingState`]), and
//! the [`LoggingService`] contract.
//!
//! Tinto's implementations live in `tinto_services_logging` (`add_file_logging`,
//! `add_in_memory_logging`); an app may register its own implementation in Rust or in TypeScript.

use serde::{Deserialize, Serialize};

use super::ContractFailure;
use crate::published::StateCell;

/// Log severity threshold and entry level, ordered from most verbose ([`Trace`](Self::Trace)) to
/// disabled ([`Off`](Self::Off)).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "camelCase")]
pub enum LogLevel {
    /// Fine-grained diagnostic tracing.
    Trace,
    /// Developer-oriented debugging details.
    Debug,
    /// General operational milestones (default).
    #[default]
    Info,
    /// Recoverable issues or unexpected conditions.
    Warn,
    /// Failures requiring attention.
    Error,
    /// Disables all log output when used as a minimum level.
    Off,
}

impl LogLevel {
    /// Parses a log level name case-insensitively (`"trace"`, `"debug"`, `"info"`, `"warn"`,
    /// `"warning"`, `"error"`, `"off"`).
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "trace" => Some(Self::Trace),
            "debug" => Some(Self::Debug),
            "info" => Some(Self::Info),
            "warn" | "warning" => Some(Self::Warn),
            "error" => Some(Self::Error),
            "off" => Some(Self::Off),
            _ => None,
        }
    }

    /// Lowercase canonical name (`"trace"`, `"debug"`, `"info"`, `"warn"`, `"error"`, `"off"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
            Self::Off => "off",
        }
    }

    /// Fixed-width 5-character uppercase label for text log formatting.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Trace => "TRACE",
            Self::Debug => "DEBUG",
            Self::Info => "INFO ",
            Self::Warn => "WARN ",
            Self::Error => "ERROR",
            Self::Off => "OFF  ",
        }
    }

    /// Converts the level to a compact numeric discriminant for atomic storage.
    pub const fn to_u8(self) -> u8 {
        match self {
            Self::Trace => 0,
            Self::Debug => 1,
            Self::Info => 2,
            Self::Warn => 3,
            Self::Error => 4,
            Self::Off => 5,
        }
    }

    /// Restores a level from [`Self::to_u8`], defaulting to [`Self::Info`] for unknown values.
    pub const fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::Trace,
            1 => Self::Debug,
            2 => Self::Info,
            3 => Self::Warn,
            4 => Self::Error,
            5 => Self::Off,
            _ => Self::Info,
        }
    }
}

/// Published state of a [`LoggingService`]: the active minimum severity level and, when
/// file-backed, the active log file path.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoggingState {
    /// Minimum severity level accepted by the logger (`LogLevel::Off` drops all entries).
    pub min_level: LogLevel,
    /// Path to the active log file when backed by a file sink, or `None` for in-memory / custom
    /// non-file sinks.
    pub file_path: Option<String>,
}

/// A single structured log entry captured by an in-memory or fake logging service.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogRecord {
    /// Entry timestamp in milliseconds since the Unix epoch (UTC).
    pub timestamp_unix_millis: u64,
    /// Severity level of the entry.
    pub level: LogLevel,
    /// Logical source or subsystem name (for example, `"app.startup"`).
    pub target: String,
    /// Human-readable log message.
    pub message: String,
}

/// Why a logging operation failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LoggingError {
    /// An underlying I/O error occurred while opening, writing, rotating, or flushing the log sink.
    #[error("logging I/O error: {0}")]
    Io(String),
    /// A configured log directory or file name is invalid.
    #[error("invalid logging path: {0}")]
    InvalidPath(String),
    /// A contract call failed (for example, a TS implementation threw or the engine stopped).
    #[error("logging service failed: {0}")]
    Contract(#[from] ContractFailure),
}

/// The application logging service: writes non-blocking log entries, publishes its active
/// [`LoggingState`], supports runtime level changes, and flushes buffered output on demand.
#[tinto_app_macros::contract(ts = "LoggingServiceContract")]
pub trait LoggingService {
    /// Published logging state (`minLevel`, active `filePath` if file-backed).
    #[state(ts = "LoggingState")]
    fn logging(&self) -> &StateCell<LoggingState>;

    /// Non-blocking fire-and-forget log entry; entries below `min_level` are dropped.
    /// `level` accepts `"trace" | "debug" | "info" | "warn" | "error"`.
    fn write(&self, level: String, target: String, message: String);

    /// Updates minimum level at runtime (`"trace" | "debug" | "info" | "warn" | "error" | "off"`).
    fn set_min_level(&self, level: String);

    /// Flushes buffered log entries to the underlying sink.
    async fn flush(&self) -> Result<(), LoggingError>;
}

impl dyn LoggingService {
    /// Writes a log entry at `level` for `target`.
    pub fn log(&self, level: LogLevel, target: impl Into<String>, message: impl Into<String>) {
        if level == LogLevel::Off {
            return;
        }
        self.write(level.as_str().to_owned(), target.into(), message.into());
    }

    /// Writes a `Trace`-level log entry for `target`.
    pub fn trace(&self, target: impl Into<String>, message: impl Into<String>) {
        self.log(LogLevel::Trace, target, message);
    }

    /// Writes a `Debug`-level log entry for `target`.
    pub fn debug(&self, target: impl Into<String>, message: impl Into<String>) {
        self.log(LogLevel::Debug, target, message);
    }

    /// Writes an `Info`-level log entry for `target`.
    pub fn info(&self, target: impl Into<String>, message: impl Into<String>) {
        self.log(LogLevel::Info, target, message);
    }

    /// Writes a `Warn`-level log entry for `target`.
    pub fn warn(&self, target: impl Into<String>, message: impl Into<String>) {
        self.log(LogLevel::Warn, target, message);
    }

    /// Writes an `Error`-level log entry for `target`.
    pub fn error(&self, target: impl Into<String>, message: impl Into<String>) {
        self.log(LogLevel::Error, target, message);
    }

    /// The current minimum severity level published by the service.
    pub fn min_level(&self) -> LogLevel {
        self.logging().get().min_level
    }

    /// The active log file path when backed by a file sink, or `None` otherwise.
    pub fn log_file_path(&self) -> Option<String> {
        self.logging().get().file_path.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_level_parsing_ordering_and_labels() {
        assert_eq!(LogLevel::parse("trace"), Some(LogLevel::Trace));
        assert_eq!(LogLevel::parse("DEBUG"), Some(LogLevel::Debug));
        assert_eq!(LogLevel::parse(" Info "), Some(LogLevel::Info));
        assert_eq!(LogLevel::parse("warn"), Some(LogLevel::Warn));
        assert_eq!(LogLevel::parse("WARNING"), Some(LogLevel::Warn));
        assert_eq!(LogLevel::parse("error"), Some(LogLevel::Error));
        assert_eq!(LogLevel::parse("off"), Some(LogLevel::Off));
        assert_eq!(LogLevel::parse("verbose"), None);

        assert!(LogLevel::Trace < LogLevel::Debug);
        assert!(LogLevel::Debug < LogLevel::Info);
        assert!(LogLevel::Info < LogLevel::Warn);
        assert!(LogLevel::Warn < LogLevel::Error);
        assert!(LogLevel::Error < LogLevel::Off);

        assert_eq!(LogLevel::Trace.as_str(), "trace");
        assert_eq!(LogLevel::Info.label(), "INFO ");
        assert_eq!(LogLevel::Warn.label(), "WARN ");
        assert_eq!(LogLevel::Error.label(), "ERROR");
        assert_eq!(LogLevel::Off.label(), "OFF  ");

        for level in [
            LogLevel::Trace,
            LogLevel::Debug,
            LogLevel::Info,
            LogLevel::Warn,
            LogLevel::Error,
            LogLevel::Off,
        ] {
            assert_eq!(LogLevel::from_u8(level.to_u8()), level);
        }
    }

    #[test]
    fn logging_state_serializes_with_camel_case_fields() {
        let state = LoggingState {
            min_level: LogLevel::Warn,
            file_path: Some("/var/log/app.log".to_owned()),
        };
        let value = serde_json::to_value(&state).unwrap_or_default();
        assert_eq!(value["minLevel"], "warn");
        assert_eq!(value["filePath"], "/var/log/app.log");
    }
}
