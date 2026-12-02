//! Unit and integration tests for `tinto_services_logging`: file-backed rotating text logger,
//! bounded in-memory ring-buffer logger, Rust builder extensions, and headless QuickJS/TS wiring.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "../../tinto_app_nsh/tests/headless/mod.rs"]
mod headless;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use futures::executor::block_on;
use tinto_app::TintoAppBuilder;
use tinto_app::services::logging::{LogLevel, LoggingError, LoggingService};
use tinto_services_logging::{
    FileLoggingOptions, FileLoggingService, InMemoryLoggingOptions, InMemoryLoggingService,
    LoggingAppBuilderExt as _,
};

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("tinto-logging-test-{label}-{pid}-{id}"));
        let _ = fs::remove_dir_all(&path);
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn is_iso8601_utc_prefix(line: &str) -> bool {
    let bytes = line.as_bytes();
    bytes.len() >= 24
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[10] == b'T'
        && bytes[13] == b':'
        && bytes[16] == b':'
        && bytes[19] == b'.'
        && bytes[23] == b'Z'
        && bytes[0..4].iter().all(u8::is_ascii_digit)
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[8..10].iter().all(u8::is_ascii_digit)
        && bytes[11..13].iter().all(u8::is_ascii_digit)
        && bytes[14..16].iter().all(u8::is_ascii_digit)
        && bytes[17..19].iter().all(u8::is_ascii_digit)
        && bytes[20..23].iter().all(u8::is_ascii_digit)
}

#[test]
fn file_logger_creates_nested_directory_formats_iso_lines_and_flushes() {
    let tmp = TempDir::new("nested");
    let nested = tmp.path().join("deep").join("nested").join("logs");
    assert!(!nested.exists());

    let mut options = FileLoggingOptions::default();
    options
        .directory(&nested)
        .file_name("service.log")
        .min_level(LogLevel::Info);

    let logger: Arc<dyn LoggingService> = Arc::new(FileLoggingService::open(options).unwrap());
    let expected_file = nested.join("service.log");
    assert_eq!(
        logger.log_file_path().as_deref(),
        Some(expected_file.to_string_lossy().as_ref())
    );
    assert_eq!(logger.min_level(), LogLevel::Info);

    logger.debug("app.boot", "dropped debug entry");
    logger.info("app.boot", "starting up");
    logger.warn("app.boot", "disk nearly full");
    logger.error("app.boot", "line one\nline two");
    block_on(logger.flush()).unwrap();

    let content = fs::read_to_string(&expected_file).unwrap();
    let lines: Vec<&str> = content.lines().collect();
    assert_eq!(lines.len(), 4, "content:\n{content}");
    assert!(is_iso8601_utc_prefix(lines[0]), "line 0: {}", lines[0]);
    assert!(lines[0].ends_with(" [INFO ] [app.boot] starting up"));
    assert!(is_iso8601_utc_prefix(lines[1]), "line 1: {}", lines[1]);
    assert!(lines[1].ends_with(" [WARN ] [app.boot] disk nearly full"));
    assert!(is_iso8601_utc_prefix(lines[2]), "line 2: {}", lines[2]);
    assert!(lines[2].ends_with(" [ERROR] [app.boot] line one"));
    assert_eq!(lines[3], "    line two");
}

#[test]
fn file_logger_updates_min_level_at_runtime_and_publishes_state() {
    let tmp = TempDir::new("level");
    let mut options = FileLoggingOptions::default();
    options.directory(tmp.path()).min_level(LogLevel::Warn);

    let logger: Arc<dyn LoggingService> = Arc::new(FileLoggingService::open(options).unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen);
    let _sub = logger.logging().subscribe(move |state| {
        seen_clone.lock().unwrap().push(state.min_level);
    });

    logger.info("core", "skipped while warn");
    logger.warn("core", "kept while warn");
    logger.set_min_level("debug".to_owned());
    assert_eq!(logger.min_level(), LogLevel::Debug);
    logger.debug("core", "kept after lowering");
    logger.set_min_level("off".to_owned());
    logger.error("core", "dropped when off");
    block_on(logger.flush()).unwrap();

    let content = fs::read_to_string(tmp.path().join("app.log")).unwrap();
    assert!(!content.contains("skipped while warn"));
    assert!(content.contains("kept while warn"));
    assert!(content.contains("kept after lowering"));
    assert!(!content.contains("dropped when off"));
    assert_eq!(*seen.lock().unwrap(), vec![LogLevel::Debug, LogLevel::Off]);
}

#[test]
fn file_logger_flushes_info_entries_when_idle_without_explicit_flush_or_drop() {
    let tmp = TempDir::new("idle-flush");
    let log_path = tmp.path().join("app.log");
    let mut options = FileLoggingOptions::default();
    options.directory(tmp.path()).min_level(LogLevel::Info);
    let logger: Arc<dyn LoggingService> = Arc::new(FileLoggingService::open(options).unwrap());

    logger.info("startup", "visible while logger is still alive");

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    let mut content = String::new();
    while std::time::Instant::now() < deadline {
        content = fs::read_to_string(&log_path).unwrap_or_default();
        if content.contains("[INFO ] [startup] visible while logger is still alive") {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }

    assert!(
        content.contains("[INFO ] [startup] visible while logger is still alive"),
        "expected INFO line to flush to disk without flush() or drop; got:\n{content}"
    );
    // Explicitly keep `logger` alive past the assertion so Drop cannot mask an unflushed buffer.
    drop(logger);
}

#[test]
fn file_logger_drains_and_flushes_on_drop() {
    let tmp = TempDir::new("drop");
    let log_path = tmp.path().join("app.log");
    {
        let mut options = FileLoggingOptions::default();
        options.directory(tmp.path()).min_level(LogLevel::Info);
        let logger: Arc<dyn LoggingService> = Arc::new(FileLoggingService::open(options).unwrap());
        logger.info("shutdown", "final message before drop");
    }

    let content = fs::read_to_string(&log_path).unwrap();
    assert!(
        content.contains("[INFO ] [shutdown] final message before drop"),
        "content:\n{content}"
    );
}

#[test]
fn file_logger_handles_concurrent_multithreaded_writes_without_loss_or_interleaving() {
    let tmp = TempDir::new("concurrent");
    let mut options = FileLoggingOptions::default();
    options.directory(tmp.path()).min_level(LogLevel::Trace);
    let logger: Arc<dyn LoggingService> = Arc::new(FileLoggingService::open(options).unwrap());

    let threads = 8;
    let per_thread = 50;
    let mut handles = Vec::new();
    for worker in 0..threads {
        let logger = Arc::clone(&logger);
        handles.push(thread::spawn(move || {
            for seq in 0..per_thread {
                logger.info(format!("worker.{worker}"), format!("msg-{worker}-{seq}"));
            }
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    block_on(logger.flush()).unwrap();

    let content = fs::read_to_string(tmp.path().join("app.log")).unwrap();
    let lines: Vec<&str> = content.lines().collect();
    assert_eq!(lines.len(), threads * per_thread);
    for line in &lines {
        assert!(is_iso8601_utc_prefix(line), "corrupt line: {line}");
        assert!(line.contains(" [INFO ] [worker."), "corrupt line: {line}");
    }
}

#[test]
fn file_logger_rotates_by_size_and_respects_max_rotated_files() {
    let tmp = TempDir::new("rotate");
    let mut options = FileLoggingOptions::default();
    options
        .directory(tmp.path())
        .file_name("app.log")
        .min_level(LogLevel::Info)
        .max_file_bytes(4096)
        .max_rotated_files(2);

    let logger: Arc<dyn LoggingService> = Arc::new(FileLoggingService::open(options).unwrap());
    let payload = "x".repeat(120);
    // Write ~15 KiB across ~100 lines to force at least 3 rotations.
    for i in 0..100 {
        logger.info("rotator", format!("entry-{i:03}-{payload}"));
    }
    block_on(logger.flush()).unwrap();

    let active = tmp.path().join("app.log");
    let rot1 = tmp.path().join("app.log.1");
    let rot2 = tmp.path().join("app.log.2");
    let rot3 = tmp.path().join("app.log.3");

    assert!(active.exists(), "active log must exist");
    assert!(rot1.exists(), "app.log.1 must exist after rotation");
    assert!(rot2.exists(), "app.log.2 must exist after rotation");
    assert!(
        !rot3.exists(),
        "app.log.3 must not exist when max_rotated_files = 2"
    );
    assert!(
        fs::metadata(&active).unwrap().len() <= 4096,
        "active file exceeded max_file_bytes"
    );
    assert!(
        fs::read_to_string(&active).unwrap().contains("entry-099-"),
        "latest entry must be in active log file"
    );
}

#[test]
fn file_logger_rejects_invalid_file_name() {
    let tmp = TempDir::new("invalid");
    let mut options = FileLoggingOptions::default();
    options.directory(tmp.path()).file_name("../escape.log");

    let err = match FileLoggingService::open(options) {
        Ok(_) => panic!("expected InvalidPath error"),
        Err(err) => err,
    };
    assert!(matches!(err, LoggingError::InvalidPath(_)), "{err:?}");
}

#[test]
fn in_memory_logger_enforces_ring_buffer_eviction_and_level_filtering() {
    let mut options = InMemoryLoggingOptions::default();
    options.min_level(LogLevel::Info).max_entries(3);
    let logger = InMemoryLoggingService::new(options);
    assert_eq!(logger.logging().get().min_level, LogLevel::Info);
    assert_eq!(logger.logging().get().file_path, None);

    logger.write("debug".into(), "mem".into(), "dropped".into());
    for i in 1..=5 {
        logger.write("info".into(), "mem".into(), format!("entry-{i}"));
    }

    let entries = logger.entries();
    let messages: Vec<&str> = entries.iter().map(|r| r.message.as_str()).collect();
    assert_eq!(messages, vec!["entry-3", "entry-4", "entry-5"]);

    logger.set_min_level("error".into());
    logger.write("warn".into(), "mem".into(), "dropped-warn".into());
    logger.write("error".into(), "mem".into(), "kept-error".into());
    let messages: Vec<String> = logger.entries().into_iter().map(|r| r.message).collect();
    assert_eq!(messages, vec!["entry-4", "entry-5", "kept-error"]);

    logger.clear();
    assert!(logger.entries().is_empty());
}

#[test]
fn rust_builder_extensions_register_file_and_in_memory_loggers() {
    let tmp = TempDir::new("builder");
    let dir = tmp.path().to_path_buf();
    let services = TintoAppBuilder::new()
        .add_file_logging(move |options| {
            options
                .directory(&dir)
                .file_name("builder.log")
                .min_level(LogLevel::Debug);
        })
        .build()
        .unwrap();

    let logger = services.required_service::<dyn LoggingService>().unwrap();
    logger.debug("builder.test", "hello from builder");
    block_on(logger.flush()).unwrap();

    let content = fs::read_to_string(tmp.path().join("builder.log")).unwrap();
    assert!(content.contains("[DEBUG] [builder.test] hello from builder"));

    // Replacing with in-memory logging works cleanly.
    let mem_services = TintoAppBuilder::new()
        .add_in_memory_logging(|options| {
            options.min_level(LogLevel::Warn).max_entries(10);
        })
        .build()
        .unwrap();
    let mem_logger = mem_services
        .required_service::<dyn LoggingService>()
        .unwrap();
    assert_eq!(mem_logger.min_level(), LogLevel::Warn);
    assert_eq!(mem_logger.log_file_path(), None);
}

#[test]
fn ts_builder_and_logging_service_class_work_end_to_end() {
    let tmp = TempDir::new("ts-e2e");
    let dir_json = serde_json::to_string(&tmp.path().to_string_lossy().to_string()).unwrap();

    let tsx = format!(
        r#"import {{ mount, signal, Text }} from "nsh";
import {{ LoggingService, TintoAppBuilder }} from "test/app";

const shown = signal("waiting");
setTimeout(async () => {{
  const lines = [];
  try {{
    const services = await new TintoAppBuilder()
      .addFileLogging((options) =>
        options
          .directory({dir_json})
          .fileName("ts-app.log")
          .minLevel("info")
          .maxFileBytes(65536)
          .maxRotatedFiles(2)
          .alsoStderr(false)
      )
      .addHostFakes()
      .start();
    const logger = services.getRequiredService(LoggingService);
    const changes = [];
    const stop = logger.onChange((state) => changes.push(state.minLevel));
    lines.push(logger.minLevel);
    lines.push(logger.logFilePath !== null && logger.logFilePath.endsWith("ts-app.log") ? "path-ok" : "path-bad");
    logger.debug("ts.app", "dropped-debug");
    logger.info("ts.app", "hello-from-ts");
    logger.setMinLevel("debug");
    logger.debug("ts.app", "kept-debug");
    await logger.flush();
    for (let i = 0; i < 40 && changes.length === 0; i++) {{
      await new Promise((resolve) => setTimeout(resolve, 5));
    }}
    stop();
    lines.push(logger.minLevel);
    lines.push(changes.join(","));
  }} catch (error) {{
    lines.push(`threw ${{error}}`);
  }}
  shown.set(`done ${{lines.join("|")}}`);
}}, 0);

mount(() => <Text>{{shown()}}</Text>);
"#
    );

    let set = headless::set(|set| {
        tinto_services_logging::register(set);
    });
    let shown = headless::run(set, &tsx);
    assert_eq!(shown, "done info|path-ok|debug|debug", "{shown}");

    let content = fs::read_to_string(tmp.path().join("ts-app.log")).unwrap();
    assert!(!content.contains("dropped-debug"), "content:\n{content}");
    assert!(
        content.contains("[INFO ] [ts.app] hello-from-ts"),
        "content:\n{content}"
    );
    assert!(
        content.contains("[DEBUG] [ts.app] kept-debug"),
        "content:\n{content}"
    );
}
