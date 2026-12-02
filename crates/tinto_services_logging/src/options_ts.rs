//! TypeScript option builders for `addFileLogging` and `addInMemoryLogging`.

use nsh_core::prelude::*;
use tinto_app::services::logging::LogLevel;
use tinto_app_nsh::ts::push;

use crate::options::{
    FileLoggingOptions as RustFileLoggingOptions,
    InMemoryLoggingOptions as RustInMemoryLoggingOptions,
};

pub(crate) fn parse_level_or_err(text: &str) -> Result<LogLevel, String> {
    LogLevel::parse(text).ok_or_else(|| {
        format!(
            "`{text}` is not a valid log level: expected \"trace\", \"debug\", \"info\", \"warn\", \"error\", or \"off\""
        )
    })
}

/// Options for configuring `builder.addFileLogging(options => { ... })` in TSX: each method sets
/// one option and returns `this` so calls chain.
#[class]
pub struct FileLoggingOptions {
    steps: Vec<FileLoggingOptionStep>,
}

#[derive(Clone, Debug)]
pub(crate) enum FileLoggingOptionStep {
    Directory(String),
    FileName(String),
    MinLevel(LogLevel),
    MaxFileBytes(u64),
    MaxRotatedFiles(usize),
    AlsoStderr(bool),
}

impl FileLoggingOptionStep {
    pub(crate) fn apply(&self, options: &mut RustFileLoggingOptions) {
        match self {
            Self::Directory(path) => {
                options.directory(path);
            }
            Self::FileName(name) => {
                options.file_name(name);
            }
            Self::MinLevel(level) => {
                options.min_level(*level);
            }
            Self::MaxFileBytes(bytes) => {
                options.max_file_bytes(*bytes);
            }
            Self::MaxRotatedFiles(count) => {
                options.max_rotated_files(*count);
            }
            Self::AlsoStderr(enabled) => {
                options.also_stderr(*enabled);
            }
        }
    }
}

impl FileLoggingOptions {
    pub(crate) fn new() -> Self {
        Self { steps: Vec::new() }
    }

    pub(crate) fn take(&mut self) -> Vec<FileLoggingOptionStep> {
        std::mem::take(&mut self.steps)
    }
}

#[class]
impl FileLoggingOptions {
    /// Sets an explicit directory where log files are written.
    pub fn directory(this: Instance<Self>, path: String) -> Instance<Self> {
        push(this, |o| {
            o.steps.push(FileLoggingOptionStep::Directory(path))
        })
    }

    /// Sets the log file name inside the logs directory (defaults to `"app.log"`).
    pub fn file_name(this: Instance<Self>, name: String) -> Instance<Self> {
        push(this, |o| {
            o.steps.push(FileLoggingOptionStep::FileName(name))
        })
    }

    /// Sets the initial minimum severity level (defaults to `"info"`).
    #[ts("(level: LogLevel): FileLoggingOptions")]
    pub fn min_level(this: Instance<Self>, level: String) -> Result<Instance<Self>, String> {
        let parsed = parse_level_or_err(&level)?;
        Ok(push(this, |o| {
            o.steps.push(FileLoggingOptionStep::MinLevel(parsed))
        }))
    }

    /// Sets the maximum size in bytes before rotating the active log file (defaults to 10 MiB;
    /// clamped to at least 4096 bytes).
    #[ts("(bytes: number): FileLoggingOptions")]
    pub fn max_file_bytes(this: Instance<Self>, bytes: f64) -> Result<Instance<Self>, String> {
        if !bytes.is_finite() || bytes < 0.0 {
            return Err("maxFileBytes must be a non-negative finite number".to_owned());
        }
        let clamped = bytes.trunc().min(u64::MAX as f64) as u64;
        Ok(push(this, |o| {
            o.steps.push(FileLoggingOptionStep::MaxFileBytes(clamped))
        }))
    }

    /// Sets how many rotated files are retained alongside the active log file (defaults to 5).
    pub fn max_rotated_files(this: Instance<Self>, count: u32) -> Instance<Self> {
        push(this, |o| {
            o.steps
                .push(FileLoggingOptionStep::MaxRotatedFiles(count as usize))
        })
    }

    /// Controls whether formatted log lines are also echoed to `stderr` (defaults to `false`).
    pub fn also_stderr(this: Instance<Self>, enabled: bool) -> Instance<Self> {
        push(this, |o| {
            o.steps.push(FileLoggingOptionStep::AlsoStderr(enabled))
        })
    }
}

/// Options for configuring `builder.addInMemoryLogging(options => { ... })` in TSX: each method
/// sets one option and returns `this` so calls chain.
#[class]
pub struct InMemoryLoggingOptions {
    steps: Vec<InMemoryLoggingOptionStep>,
}

#[derive(Clone, Debug)]
pub(crate) enum InMemoryLoggingOptionStep {
    MinLevel(LogLevel),
    MaxEntries(usize),
}

impl InMemoryLoggingOptionStep {
    pub(crate) fn apply(&self, options: &mut RustInMemoryLoggingOptions) {
        match self {
            Self::MinLevel(level) => {
                options.min_level(*level);
            }
            Self::MaxEntries(count) => {
                options.max_entries(*count);
            }
        }
    }
}

impl InMemoryLoggingOptions {
    pub(crate) fn new() -> Self {
        Self { steps: Vec::new() }
    }

    pub(crate) fn take(&mut self) -> Vec<InMemoryLoggingOptionStep> {
        std::mem::take(&mut self.steps)
    }
}

#[class]
impl InMemoryLoggingOptions {
    /// Sets the initial minimum severity level (defaults to `"debug"`).
    #[ts("(level: LogLevel): InMemoryLoggingOptions")]
    pub fn min_level(this: Instance<Self>, level: String) -> Result<Instance<Self>, String> {
        let parsed = parse_level_or_err(&level)?;
        Ok(push(this, |o| {
            o.steps.push(InMemoryLoggingOptionStep::MinLevel(parsed))
        }))
    }

    /// Sets the maximum number of log entries retained in the bounded ring buffer (defaults to
    /// 1000).
    pub fn max_entries(this: Instance<Self>, count: u32) -> Instance<Self> {
        push(this, |o| {
            o.steps
                .push(InMemoryLoggingOptionStep::MaxEntries(count as usize))
        })
    }
}
