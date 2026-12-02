//! Configuration options for [`crate::FileLoggingService`] and [`crate::InMemoryLoggingService`].

use std::path::PathBuf;

use tinto_app::services::logging::LogLevel;

/// Default log file name inside the configured or resolved logs directory.
pub const DEFAULT_FILE_NAME: &str = "app.log";

/// Default maximum size of an active log file before rotation (10 MiB).
pub const DEFAULT_MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;

/// Minimum allowed rotation threshold so misconfigured tiny limits do not thrash disk I/O.
pub const MIN_MAX_FILE_BYTES: u64 = 4096;

/// Default number of rotated historical files kept alongside the active log file.
pub const DEFAULT_MAX_ROTATED_FILES: usize = 5;

/// Default capacity of [`crate::InMemoryLoggingService`]'s ring buffer.
pub const DEFAULT_MAX_ENTRIES: usize = 1000;

/// Configuration for [`crate::FileLoggingService`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileLoggingOptions {
    /// Directory where log files are written. When `None`, resolves to `<data_dir>/logs` from
    /// NSH's app data directory (falling back to `<temp_dir>/tinto-logs` when unavailable).
    pub directory: Option<PathBuf>,
    /// File name inside `directory` (defaults to `"app.log"`).
    pub file_name: String,
    /// Minimum severity level written to the log (defaults to [`LogLevel::Info`]).
    pub min_level: LogLevel,
    /// Maximum file size in bytes before rotation (defaults to 10 MiB; clamped to at least 4096).
    pub max_file_bytes: u64,
    /// Maximum number of rotated files kept (`<file>.1` .. `<file>.N`, defaults to 5).
    pub max_rotated_files: usize,
    /// Whether formatted log lines are also echoed to `stderr` (defaults to `false`).
    pub also_stderr: bool,
}

impl Default for FileLoggingOptions {
    fn default() -> Self {
        Self {
            directory: None,
            file_name: DEFAULT_FILE_NAME.to_owned(),
            min_level: LogLevel::Info,
            max_file_bytes: DEFAULT_MAX_FILE_BYTES,
            max_rotated_files: DEFAULT_MAX_ROTATED_FILES,
            also_stderr: false,
        }
    }
}

impl FileLoggingOptions {
    /// Sets an explicit directory for log files.
    pub fn directory(&mut self, path: impl Into<PathBuf>) -> &mut Self {
        self.directory = Some(path.into());
        self
    }

    /// Sets the log file name inside the logs directory (defaults to `"app.log"`).
    pub fn file_name(&mut self, name: impl Into<String>) -> &mut Self {
        self.file_name = name.into();
        self
    }

    /// Sets the initial minimum severity level (defaults to [`LogLevel::Info`]).
    pub fn min_level(&mut self, level: LogLevel) -> &mut Self {
        self.min_level = level;
        self
    }

    /// Sets the maximum size in bytes before rotating the active log file (clamped to at least
    /// [`MIN_MAX_FILE_BYTES`]).
    pub fn max_file_bytes(&mut self, bytes: u64) -> &mut Self {
        self.max_file_bytes = bytes;
        self
    }

    /// Sets how many rotated files are retained alongside the active log file.
    pub fn max_rotated_files(&mut self, count: usize) -> &mut Self {
        self.max_rotated_files = count;
        self
    }

    /// Controls whether formatted lines are also written to `stderr`.
    pub fn also_stderr(&mut self, enabled: bool) -> &mut Self {
        self.also_stderr = enabled;
        self
    }

    /// Returns `max_file_bytes` clamped to [`MIN_MAX_FILE_BYTES`].
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn effective_max_file_bytes(&self) -> u64 {
        self.max_file_bytes.max(MIN_MAX_FILE_BYTES)
    }
}

/// Configuration for [`crate::InMemoryLoggingService`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InMemoryLoggingOptions {
    /// Minimum severity level captured in memory (defaults to [`LogLevel::Debug`]).
    pub min_level: LogLevel,
    /// Maximum number of log entries retained before evicting the oldest entries (defaults to 1000).
    pub max_entries: usize,
}

impl Default for InMemoryLoggingOptions {
    fn default() -> Self {
        Self {
            min_level: LogLevel::Debug,
            max_entries: DEFAULT_MAX_ENTRIES,
        }
    }
}

impl InMemoryLoggingOptions {
    /// Sets the initial minimum severity level (defaults to [`LogLevel::Debug`]).
    pub fn min_level(&mut self, level: LogLevel) -> &mut Self {
        self.min_level = level;
        self
    }

    /// Sets the maximum number of retained entries in the ring buffer.
    pub fn max_entries(&mut self, count: usize) -> &mut Self {
        self.max_entries = count;
        self
    }
}
