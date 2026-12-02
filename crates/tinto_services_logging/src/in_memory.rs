//! Bounded ring-buffer [`LoggingService`] implementation working on all targets including `wasm32`.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, PoisonError};

use futures::FutureExt as _;
use futures::future::BoxFuture;
use tinto_app::StateCell;
use tinto_app::services::logging::{
    LogLevel, LogRecord, LoggingError, LoggingService, LoggingState,
};

use crate::options::InMemoryLoggingOptions;

/// Thread-safe, bounded in-memory [`LoggingService`].
///
/// Keeps up to `max_entries` recent [`LogRecord`] values in a FIFO ring buffer, evicting the
/// oldest entry when capacity is reached. Available on every target including `wasm32`.
pub struct InMemoryLoggingService {
    min_level: AtomicU8,
    max_entries: usize,
    state: StateCell<LoggingState>,
    entries: Mutex<VecDeque<LogRecord>>,
}

impl InMemoryLoggingService {
    /// Creates a new in-memory logger configured by `options`.
    pub fn new(options: InMemoryLoggingOptions) -> Self {
        let initial_level = options.min_level;
        Self {
            min_level: AtomicU8::new(initial_level.to_u8()),
            max_entries: options.max_entries,
            state: StateCell::new(LoggingState {
                min_level: initial_level,
                file_path: None,
            }),
            entries: Mutex::new(VecDeque::with_capacity(options.max_entries.min(1024))),
        }
    }

    /// Returns a snapshot of all currently buffered log records in chronological order.
    pub fn entries(&self) -> Vec<LogRecord> {
        let guard = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        guard.iter().cloned().collect()
    }

    /// Removes all buffered log records.
    pub fn clear(&self) {
        let mut guard = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        guard.clear();
    }
}

impl LoggingService for InMemoryLoggingService {
    fn logging(&self) -> &StateCell<LoggingState> {
        &self.state
    }

    fn write(&self, level: String, target: String, message: String) {
        let Some(level) = LogLevel::parse(&level) else {
            return;
        };
        if level == LogLevel::Off {
            return;
        }
        let min_level = LogLevel::from_u8(self.min_level.load(Ordering::Relaxed));
        if level < min_level || self.max_entries == 0 {
            return;
        }
        let record = LogRecord {
            timestamp_unix_millis: now_unix_millis(),
            level,
            target,
            message,
        };
        let mut guard = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        if guard.len() >= self.max_entries {
            guard.pop_front();
        }
        guard.push_back(record);
    }

    fn set_min_level(&self, level: String) {
        let Some(parsed) = LogLevel::parse(&level) else {
            return;
        };
        let previous = self.min_level.swap(parsed.to_u8(), Ordering::AcqRel);
        if previous != parsed.to_u8() {
            self.state.publish(LoggingState {
                min_level: parsed,
                file_path: None,
            });
        }
    }

    fn flush(&self) -> BoxFuture<'_, Result<(), LoggingError>> {
        futures::future::ready(Ok(())).boxed()
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn now_unix_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn now_unix_millis() -> u64 {
    0
}
