//! File-backed, rotating, thread-safe UTF-8 text [`LoggingService`] for native targets.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write as _};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use futures::FutureExt as _;
use futures::channel::oneshot;
use futures::future::{BoxFuture, LocalBoxFuture};
use nsh_core::prelude::runtime_entered;
use tinto_app::StateCell;
use tinto_app::di::{
    AsyncInitializable, StartupInitializable, StartupInitializationContext,
    StartupInitializationResult, StartupInitializationState, StartupServiceType,
};
use tinto_app::services::logging::{LogLevel, LoggingError, LoggingService, LoggingState};
use tinto_app_nsh::EngineRunner;

use crate::in_memory::now_unix_millis;
use crate::options::FileLoggingOptions;

enum WriterCommand {
    Write {
        timestamp_unix_millis: u64,
        level: LogLevel,
        target: String,
        message: String,
    },
    Flush {
        ack: oneshot::Sender<Result<(), LoggingError>>,
    },
    Shutdown,
}

struct ActiveWriter {
    sender: Sender<WriterCommand>,
    handle: Option<JoinHandle<()>>,
    file_path: String,
}

enum WriterSlot {
    Uninitialized,
    Active(ActiveWriter),
    Failed(LoggingError),
}

/// Thread-safe, non-blocking, size-rotating file [`LoggingService`].
///
/// Each log entry is formatted as a UTF-8 line with an ISO-8601 UTC millisecond timestamp:
///
/// ```text
/// 2026-11-28T19:45:12.345Z [INFO ] [app.startup] Application started
/// ```
///
/// Entries are sent over an asynchronous channel to a dedicated background writer thread so
/// [`LoggingService::write`] never stalls the UI thread. `Warn` and `Error` entries flush
/// immediately, [`LoggingService::flush`] waits for all prior entries to be flushed to disk, and
/// dropping the service cleanly drains and flushes the background writer thread.
pub struct FileLoggingService {
    options: FileLoggingOptions,
    runner: Option<EngineRunner>,
    min_level: AtomicU8,
    state: StateCell<LoggingState>,
    slot: Mutex<WriterSlot>,
}

impl FileLoggingService {
    /// Opens a file-backed logger immediately using `options`, creating parent directories as
    /// needed and spawning its background writer thread.
    pub fn open(options: FileLoggingOptions) -> Result<Self, LoggingError> {
        let dir = resolve_directory_sync(options.directory.as_deref())?;
        let active = start_writer(&dir, &options)?;
        let file_path = active.file_path.clone();
        let initial_level = options.min_level;
        Ok(Self {
            options,
            runner: None,
            min_level: AtomicU8::new(initial_level.to_u8()),
            state: StateCell::new(LoggingState {
                min_level: initial_level,
                file_path: Some(file_path),
            }),
            slot: Mutex::new(WriterSlot::Active(active)),
        })
    }

    /// Creates a [`FileLoggingService`] inside DI. When the target directory is already known
    /// (explicit `options.directory`, active NSH runtime, or no `EngineRunner`), opens the file
    /// immediately; otherwise defers directory resolution until [`FileLoggingStartup`] resolves
    /// `nsh_core::element::data_dir()` on the engine thread.
    pub(crate) fn from_options(options: FileLoggingOptions, runner: Option<EngineRunner>) -> Self {
        let initial_level = options.min_level;
        let can_resolve_now = options.directory.is_some() || runtime_entered() || runner.is_none();

        if can_resolve_now {
            match resolve_directory_sync(options.directory.as_deref())
                .and_then(|dir| start_writer(&dir, &options))
            {
                Ok(active) => {
                    let file_path = active.file_path.clone();
                    return Self {
                        options,
                        runner,
                        min_level: AtomicU8::new(initial_level.to_u8()),
                        state: StateCell::new(LoggingState {
                            min_level: initial_level,
                            file_path: Some(file_path),
                        }),
                        slot: Mutex::new(WriterSlot::Active(active)),
                    };
                }
                Err(error) => {
                    return Self {
                        options,
                        runner,
                        min_level: AtomicU8::new(initial_level.to_u8()),
                        state: StateCell::new(LoggingState {
                            min_level: initial_level,
                            file_path: None,
                        }),
                        slot: Mutex::new(WriterSlot::Failed(error)),
                    };
                }
            }
        }

        Self {
            options,
            runner,
            min_level: AtomicU8::new(initial_level.to_u8()),
            state: StateCell::new(LoggingState {
                min_level: initial_level,
                file_path: None,
            }),
            slot: Mutex::new(WriterSlot::Uninitialized),
        }
    }

    /// Ensures the writer is initialized using NSH's `data_dir()` (via `EngineRunner` when
    /// needed) if `options.directory` was not explicitly specified.
    pub(crate) async fn ensure_initialized(&self) -> Result<(), LoggingError> {
        {
            let guard = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
            match &*guard {
                WriterSlot::Active(_) => return Ok(()),
                WriterSlot::Failed(error) => return Err(error.clone()),
                WriterSlot::Uninitialized => {}
            }
        }

        let dir = resolve_directory_async(self.options.directory.as_deref(), self.runner.as_ref())
            .await?;
        let started = start_writer(&dir, &self.options);
        let mut guard = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        match &*guard {
            WriterSlot::Active(_) => {
                if let Ok(mut extra) = started {
                    shutdown_writer(&mut extra);
                }
                return Ok(());
            }
            WriterSlot::Failed(error) => {
                if let Ok(mut extra) = started {
                    shutdown_writer(&mut extra);
                }
                return Err(error.clone());
            }
            WriterSlot::Uninitialized => {}
        }

        match started {
            Ok(active) => {
                let file_path = active.file_path.clone();
                *guard = WriterSlot::Active(active);
                drop(guard);
                let min_level = LogLevel::from_u8(self.min_level.load(Ordering::Acquire));
                self.state.publish(LoggingState {
                    min_level,
                    file_path: Some(file_path),
                });
                Ok(())
            }
            Err(error) => {
                *guard = WriterSlot::Failed(error.clone());
                Err(error)
            }
        }
    }

    fn ensure_started_sync(&self) -> Result<Sender<WriterCommand>, LoggingError> {
        let mut guard = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        match &*guard {
            WriterSlot::Active(active) => return Ok(active.sender.clone()),
            WriterSlot::Failed(error) => return Err(error.clone()),
            WriterSlot::Uninitialized => {}
        }

        let dir = resolve_directory_sync(self.options.directory.as_deref())?;
        match start_writer(&dir, &self.options) {
            Ok(active) => {
                let sender = active.sender.clone();
                let file_path = active.file_path.clone();
                *guard = WriterSlot::Active(active);
                drop(guard);
                let min_level = LogLevel::from_u8(self.min_level.load(Ordering::Acquire));
                self.state.publish(LoggingState {
                    min_level,
                    file_path: Some(file_path),
                });
                Ok(sender)
            }
            Err(error) => {
                *guard = WriterSlot::Failed(error.clone());
                Err(error)
            }
        }
    }
}

impl LoggingService for FileLoggingService {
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
        if level < min_level {
            return;
        }
        let Ok(sender) = self.ensure_started_sync() else {
            return;
        };
        let _ = sender.send(WriterCommand::Write {
            timestamp_unix_millis: now_unix_millis(),
            level,
            target,
            message,
        });
    }

    fn set_min_level(&self, level: String) {
        let Some(parsed) = LogLevel::parse(&level) else {
            return;
        };
        let previous = self.min_level.swap(parsed.to_u8(), Ordering::AcqRel);
        if previous != parsed.to_u8() {
            let file_path = {
                let guard = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
                match &*guard {
                    WriterSlot::Active(active) => Some(active.file_path.clone()),
                    WriterSlot::Uninitialized | WriterSlot::Failed(_) => None,
                }
            };
            self.state.publish(LoggingState {
                min_level: parsed,
                file_path,
            });
        }
    }

    fn flush(&self) -> BoxFuture<'_, Result<(), LoggingError>> {
        async move {
            let sender = self.ensure_started_sync()?;
            let (tx, rx) = oneshot::channel();
            sender
                .send(WriterCommand::Flush { ack: tx })
                .map_err(|_| LoggingError::Io("log writer thread stopped".to_owned()))?;
            rx.await
                .map_err(|_| LoggingError::Io("log writer thread exited before flush".to_owned()))?
        }
        .boxed()
    }
}

impl Drop for FileLoggingService {
    fn drop(&mut self) {
        let mut guard = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        if let WriterSlot::Active(mut active) =
            std::mem::replace(&mut *guard, WriterSlot::Uninitialized)
        {
            drop(guard);
            shutdown_writer(&mut active);
        }
    }
}

/// Startup initializer for [`FileLoggingService`], keyed by `dyn LoggingService` so `System.data_dir`
/// is resolved on the engine thread before other services begin logging.
pub(crate) struct FileLoggingStartup {
    logger: Arc<FileLoggingService>,
    initialization: StartupInitializationState,
}

impl FileLoggingStartup {
    pub(crate) fn new(logger: Arc<FileLoggingService>) -> Self {
        Self {
            logger,
            initialization: StartupInitializationState::default(),
        }
    }
}

impl AsyncInitializable for FileLoggingStartup {
    fn is_initialized(&self) -> bool {
        self.initialization.is_initialized()
    }

    fn initialize(
        &self,
        _context: StartupInitializationContext,
    ) -> LocalBoxFuture<'static, StartupInitializationResult> {
        let logger = Arc::clone(&self.logger);
        let initialization = self.initialization.clone();
        async move {
            logger
                .ensure_initialized()
                .await
                .map_err(|error| error.to_string())?;
            initialization.mark_initialized();
            Ok(())
        }
        .boxed_local()
    }
}

impl StartupInitializable for FileLoggingStartup {
    fn startup_service_type(&self) -> Option<StartupServiceType> {
        Some(StartupServiceType::of::<dyn LoggingService>())
    }
}

fn shutdown_writer(active: &mut ActiveWriter) {
    let _ = active.sender.send(WriterCommand::Shutdown);
    if let Some(handle) = active.handle.take() {
        let _ = handle.join();
    }
}

fn validate_file_name(name: &str) -> Result<&str, LoggingError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(LoggingError::InvalidPath(
            "log file name cannot be empty".to_owned(),
        ));
    }
    let mut components = Path::new(trimmed).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(_)), None) => Ok(trimmed),
        _ => Err(LoggingError::InvalidPath(format!(
            "log file name `{name}` must be a single file name without path separators"
        ))),
    }
}

fn resolve_directory_sync(explicit: Option<&Path>) -> Result<PathBuf, LoggingError> {
    if let Some(dir) = explicit {
        if dir.as_os_str().is_empty() {
            return Err(LoggingError::InvalidPath(
                "configured logging directory is empty".to_owned(),
            ));
        }
        return Ok(dir.to_path_buf());
    }

    if runtime_entered()
        && let Some(data_dir) = nsh_core::element::data_dir()
    {
        return Ok(data_dir.join("logs"));
    }

    Ok(std::env::temp_dir().join("tinto-logs"))
}

async fn resolve_directory_async(
    explicit: Option<&Path>,
    runner: Option<&EngineRunner>,
) -> Result<PathBuf, LoggingError> {
    if let Some(dir) = explicit {
        if dir.as_os_str().is_empty() {
            return Err(LoggingError::InvalidPath(
                "configured logging directory is empty".to_owned(),
            ));
        }
        return Ok(dir.to_path_buf());
    }

    let data_dir = if runtime_entered() && runner.is_none_or(EngineRunner::is_engine_thread) {
        nsh_core::element::data_dir()
    } else if let Some(runner) = runner {
        runner
            .run(|| async { nsh_core::element::data_dir() })
            .await
            .ok()
            .flatten()
    } else {
        None
    };

    Ok(data_dir
        .map(|dir| dir.join("logs"))
        .unwrap_or_else(|| std::env::temp_dir().join("tinto-logs")))
}

fn start_writer(dir: &Path, options: &FileLoggingOptions) -> Result<ActiveWriter, LoggingError> {
    let file_name = validate_file_name(&options.file_name)?;
    fs::create_dir_all(dir).map_err(|error| {
        LoggingError::Io(format!(
            "failed to create log directory `{}`: {error}",
            dir.display()
        ))
    })?;

    let path = dir.join(file_name);
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| {
            LoggingError::Io(format!(
                "failed to open log file `{}`: {error}",
                path.display()
            ))
        })?;
    let initial_bytes = file.metadata().map(|meta| meta.len()).unwrap_or(0);
    let display_path = path.to_string_lossy().into_owned();

    let (sender, receiver) = mpsc::channel();
    let worker_path = path.clone();
    let max_file_bytes = options.effective_max_file_bytes();
    let max_rotated_files = options.max_rotated_files;
    let also_stderr = options.also_stderr;

    let handle = thread::Builder::new()
        .name("tinto-file-logger".to_owned())
        .spawn(move || {
            writer_loop(
                receiver,
                worker_path,
                file,
                initial_bytes,
                max_file_bytes,
                max_rotated_files,
                also_stderr,
            );
        })
        .map_err(|error| LoggingError::Io(format!("failed to spawn log writer thread: {error}")))?;

    Ok(ActiveWriter {
        sender,
        handle: Some(handle),
        file_path: display_path,
    })
}

fn writer_loop(
    receiver: Receiver<WriterCommand>,
    path: PathBuf,
    file: File,
    mut current_bytes: u64,
    max_file_bytes: u64,
    max_rotated_files: usize,
    also_stderr: bool,
) {
    let mut writer = Some(BufWriter::new(file));
    let mut last_error: Option<LoggingError> = None;
    let mut dirty = false;

    'outer: while let Ok(first) = receiver.recv() {
        let mut next = Some(first);
        while let Some(command) = next.take() {
            match command {
                WriterCommand::Write {
                    timestamp_unix_millis,
                    level,
                    target,
                    message,
                } => {
                    let line = format_log_line(timestamp_unix_millis, level, &target, &message);
                    let line_len = line.len() as u64;

                    if also_stderr {
                        let mut stderr = std::io::stderr().lock();
                        let _ = stderr.write_all(line.as_bytes());
                    }

                    let mut ready = true;
                    if current_bytes > 0 && current_bytes.saturating_add(line_len) > max_file_bytes
                    {
                        if let Some(mut existing) = writer.take() {
                            let _ = existing.flush();
                            dirty = false;
                            drop(existing);
                        }
                        match rotate_and_reopen(&path, max_rotated_files) {
                            Ok(fresh) => {
                                writer = Some(BufWriter::new(fresh));
                                current_bytes = 0;
                            }
                            Err(error) => {
                                last_error = Some(error);
                                ready = false;
                            }
                        }
                    }

                    if ready && writer.is_none() {
                        match OpenOptions::new().create(true).append(true).open(&path) {
                            Ok(fresh) => {
                                current_bytes = fresh.metadata().map(|m| m.len()).unwrap_or(0);
                                writer = Some(BufWriter::new(fresh));
                            }
                            Err(error) => {
                                last_error = Some(LoggingError::Io(format!(
                                    "failed to reopen log file `{}`: {error}",
                                    path.display()
                                )));
                                ready = false;
                            }
                        }
                    }

                    if ready && let Some(active) = writer.as_mut() {
                        match active.write_all(line.as_bytes()) {
                            Ok(()) => {
                                current_bytes = current_bytes.saturating_add(line_len);
                                dirty = true;
                                if level >= LogLevel::Warn {
                                    match active.flush() {
                                        Ok(()) => dirty = false,
                                        Err(error) => {
                                            last_error = Some(LoggingError::Io(format!(
                                                "failed to flush log file `{}`: {error}",
                                                path.display()
                                            )));
                                        }
                                    }
                                }
                            }
                            Err(error) => {
                                last_error = Some(LoggingError::Io(format!(
                                    "failed to write to log file `{}`: {error}",
                                    path.display()
                                )));
                            }
                        }
                    }
                }
                WriterCommand::Flush { ack } => {
                    let result = if let Some(active) = writer.as_mut() {
                        match active.flush() {
                            Ok(()) => {
                                dirty = false;
                                match last_error.take() {
                                    Some(error) => Err(error),
                                    None => Ok(()),
                                }
                            }
                            Err(error) => {
                                let _ = last_error.take();
                                Err(LoggingError::Io(format!(
                                    "failed to flush log file `{}`: {error}",
                                    path.display()
                                )))
                            }
                        }
                    } else {
                        Err(last_error.take().unwrap_or_else(|| {
                            LoggingError::Io("log file writer is not open".to_owned())
                        }))
                    };
                    let _ = ack.send(result);
                }
                WriterCommand::Shutdown => {
                    if let Some(mut active) = writer.take() {
                        let _ = active.flush();
                    }
                    break 'outer;
                }
            }

            // Drain any immediately queued burst before flushing so concurrent writes coalesce
            // into one flush, then flush when the channel drains so INFO/DEBUG/TRACE entries are
            // durable on disk even when `Drop` never runs (live tailing, static loggers, crash).
            match receiver.try_recv() {
                Ok(queued) => next = Some(queued),
                Err(mpsc::TryRecvError::Empty) => {
                    if dirty && let Some(active) = writer.as_mut() {
                        match active.flush() {
                            Ok(()) => dirty = false,
                            Err(error) => {
                                last_error = Some(LoggingError::Io(format!(
                                    "failed to flush log file `{}`: {error}",
                                    path.display()
                                )));
                            }
                        }
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    if let Some(mut active) = writer.take() {
                        let _ = active.flush();
                    }
                    break 'outer;
                }
            }
        }
    }

    if let Some(mut active) = writer.take() {
        let _ = active.flush();
    }
}

fn rotated_path(base: &Path, index: usize) -> PathBuf {
    let mut os = OsString::from(base.as_os_str());
    os.push(format!(".{index}"));
    PathBuf::from(os)
}

fn remove_if_exists(path: &Path) -> Result<(), LoggingError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(LoggingError::Io(format!(
            "failed to remove rotated log file `{}`: {error}",
            path.display()
        ))),
    }
}

fn rotate_and_reopen(path: &Path, max_rotated_files: usize) -> Result<File, LoggingError> {
    if max_rotated_files == 0 {
        return OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(path)
            .map_err(|error| {
                LoggingError::Io(format!(
                    "failed to truncate log file `{}`: {error}",
                    path.display()
                ))
            });
    }

    let oldest = rotated_path(path, max_rotated_files);
    remove_if_exists(&oldest)?;

    for index in (1..max_rotated_files).rev() {
        let src = rotated_path(path, index);
        if src.exists() {
            let dst = rotated_path(path, index + 1);
            remove_if_exists(&dst)?;
            fs::rename(&src, &dst).map_err(|error| {
                LoggingError::Io(format!(
                    "failed to rotate `{}` to `{}`: {error}",
                    src.display(),
                    dst.display()
                ))
            })?;
        }
    }

    if path.exists() {
        let first = rotated_path(path, 1);
        remove_if_exists(&first)?;
        fs::rename(path, &first).map_err(|error| {
            LoggingError::Io(format!(
                "failed to rotate `{}` to `{}`: {error}",
                path.display(),
                first.display()
            ))
        })?;
    }

    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| {
            LoggingError::Io(format!(
                "failed to reopen log file `{}` after rotation: {error}",
                path.display()
            ))
        })
}

/// Formats a single log line as `YYYY-MM-DDTHH:MM:SS.mmmZ [LEVEL] [target] message\n`.
pub(crate) fn format_log_line(
    timestamp_unix_millis: u64,
    level: LogLevel,
    target: &str,
    message: &str,
) -> String {
    let timestamp = format_utc_millis(timestamp_unix_millis);
    let sanitized_target = target.replace(['\r', '\n'], " ");
    let normalized_message = message.replace("\r\n", "\n").replace('\r', "\n");
    if normalized_message.contains('\n') {
        let indented = normalized_message.replace('\n', "\n    ");
        format!(
            "{timestamp} [{}] [{sanitized_target}] {indented}\n",
            level.label()
        )
    } else {
        format!(
            "{timestamp} [{}] [{sanitized_target}] {normalized_message}\n",
            level.label()
        )
    }
}

/// Formats a Unix millisecond timestamp as ISO-8601 UTC (`YYYY-MM-DDTHH:MM:SS.mmmZ`).
pub(crate) fn format_utc_millis(unix_millis: u64) -> String {
    let total_secs = unix_millis / 1000;
    let millis = unix_millis % 1000;
    let days = (total_secs / 86_400) as i64;
    let secs_of_day = total_secs % 86_400;
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

/// Converts days since 1970-01-01 (Unix epoch) into proleptic Gregorian `(year, month, day)`.
///
/// Uses Howard Hinnant's `civil_from_days` algorithm so UTC formatting requires zero external
/// date/time crates.
pub(crate) fn civil_from_days(days_since_unix_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_unix_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    (year, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_from_days_handles_epoch_and_leap_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        assert_eq!(civil_from_days(19_782), (2024, 2, 29));
        assert_eq!(civil_from_days(20_785), (2026, 11, 28));
    }

    #[test]
    fn format_utc_millis_produces_iso_8601_utc() {
        assert_eq!(format_utc_millis(0), "1970-01-01T00:00:00.000Z");
        // 2024-02-29T23:59:59.999Z
        let leap_end = (19_782_u64 * 86_400 + 86_399) * 1000 + 999;
        assert_eq!(format_utc_millis(leap_end), "2024-02-29T23:59:59.999Z");
        // 2026-11-28T19:45:12.345Z
        let sample = (20_785_u64 * 86_400 + 19 * 3600 + 45 * 60 + 12) * 1000 + 345;
        assert_eq!(format_utc_millis(sample), "2026-11-28T19:45:12.345Z");
    }

    #[test]
    fn format_log_line_indents_multiline_messages() {
        let line = format_log_line(0, LogLevel::Info, "app.core", "line one\r\nline two");
        assert_eq!(
            line,
            "1970-01-01T00:00:00.000Z [INFO ] [app.core] line one\n    line two\n"
        );
    }

    #[test]
    fn validate_file_name_rejects_traversal_and_separators() {
        assert!(validate_file_name("app.log").is_ok());
        assert!(validate_file_name("").is_err());
        assert!(validate_file_name("   ").is_err());
        assert!(validate_file_name("../app.log").is_err());
        assert!(validate_file_name("sub/app.log").is_err());
        assert!(validate_file_name(".").is_err());
    }
}
