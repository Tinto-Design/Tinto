//! Dedicated single-writer SQLite worker thread with Akavache-style coalescable write batching.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle, ThreadId};
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, TryRecvError};
use futures::channel::oneshot;
use rusqlite::{Connection, OpenFlags};

use crate::error::{EngineError, Result};

/// Where the SQLite database lives.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SqliteTarget {
    /// A file-backed database on disk (parent directories are created automatically).
    File(PathBuf),
    /// An ephemeral in-memory database (`:memory:`).
    InMemory,
}

/// Configuration for opening a [`SqliteEngine`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SqliteEngineConfig {
    /// Target file path or in-memory database.
    pub target: SqliteTarget,
    /// Name of the dedicated background worker thread (for debuggers and profilers).
    pub thread_name: String,
    /// SQLite busy timeout applied at connection open.
    pub busy_timeout: Duration,
    /// Enable `PRAGMA journal_mode = WAL` for file-backed databases (ignored for `:memory:`).
    pub wal_mode: bool,
    /// Enable `PRAGMA synchronous = NORMAL` for file-backed databases.
    pub synchronous_normal: bool,
    /// Enable `PRAGMA secure_delete = ON` (overwrites deleted/freed content with zeros).
    pub secure_delete: bool,
    /// Enable `PRAGMA foreign_keys = ON`.
    pub foreign_keys: bool,
}

impl SqliteEngineConfig {
    /// Default configuration for a file-backed database (WAL + `synchronous=NORMAL` + 5s busy
    /// timeout + foreign keys).
    pub fn file(path: impl Into<PathBuf>) -> Self {
        Self {
            target: SqliteTarget::File(path.into()),
            thread_name: "tinto-sqlite".to_owned(),
            busy_timeout: Duration::from_secs(5),
            wal_mode: true,
            synchronous_normal: true,
            secure_delete: false,
            foreign_keys: true,
        }
    }

    /// Default configuration for an in-memory database (`:memory:`).
    pub fn in_memory() -> Self {
        Self {
            target: SqliteTarget::InMemory,
            thread_name: "tinto-sqlite-mem".to_owned(),
            busy_timeout: Duration::from_secs(5),
            wal_mode: false,
            synchronous_normal: false,
            secure_delete: false,
            foreign_keys: true,
        }
    }

    /// Sets the worker thread name.
    pub fn with_thread_name(mut self, name: impl Into<String>) -> Self {
        self.thread_name = name.into();
        self
    }

    /// Sets the SQLite `busy_timeout`.
    pub fn with_busy_timeout(mut self, timeout: Duration) -> Self {
        self.busy_timeout = timeout;
        self
    }

    /// Enables or disables `PRAGMA secure_delete = ON`.
    pub fn with_secure_delete(mut self, enabled: bool) -> Self {
        self.secure_delete = enabled;
        self
    }

    /// Enables or disables `PRAGMA journal_mode = WAL` (file targets only).
    pub fn with_wal_mode(mut self, enabled: bool) -> Self {
        self.wal_mode = enabled;
        self
    }

    /// Enables or disables `PRAGMA foreign_keys = ON`.
    pub fn with_foreign_keys(mut self, enabled: bool) -> Self {
        self.foreign_keys = enabled;
        self
    }
}

/// WAL checkpoint mode passed to `PRAGMA wal_checkpoint(...)`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CheckpointMode {
    /// Checkpoint as many frames as possible without blocking writers or readers.
    #[default]
    Passive,
    /// Block until all current readers finish, then checkpoint all frames.
    Full,
    /// Like `Full`, and also truncate the WAL file to zero bytes.
    Truncate,
}

impl CheckpointMode {
    fn as_pragma_arg(self) -> &'static str {
        match self {
            Self::Passive => "PASSIVE",
            Self::Full => "FULL",
            Self::Truncate => "TRUNCATE",
        }
    }
}

/// Outcome returned by `PRAGMA wal_checkpoint(...)`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CheckpointResult {
    /// Non-zero if the checkpoint was blocked by a busy connection.
    pub busy: i64,
    /// Total number of modified pages written to the WAL file.
    pub log_frames: i64,
    /// Total number of WAL frames successfully moved back into the database file.
    pub checkpointed_frames: i64,
}

/// A coalescable write operation whose result is buffered until the enclosing batch commits,
/// ensuring callers never observe `Ok` for a write that was subsequently rolled back.
trait CoalescableOp: Send {
    /// Runs the operation against `conn` and buffers its output without sending to the caller yet.
    /// Returns `Ok(())` if the operation succeeded, or `Err(error)` if it failed.
    fn try_run(&mut self, conn: &Connection) -> Result<()>;

    /// Delivers the buffered `Ok` result to the waiting caller after the transaction committed.
    fn deliver_ok(self: Box<Self>);

    /// Delivers `error` to the waiting caller.
    fn deliver_err(self: Box<Self>, error: EngineError);

    /// Runs the operation directly (outside a coalesced batch) and delivers its result immediately.
    fn run_and_deliver(self: Box<Self>, conn: &Connection);
}

/// Replayable coalescable write operation backed by `FnMut(&Connection) -> Result<T>`.
struct ReplayableWriteOp<T, F> {
    work: F,
    reply: Option<oneshot::Sender<Result<T>>>,
    buffered: Option<T>,
}

impl<T: Send + 'static, F: FnMut(&Connection) -> Result<T> + Send + 'static> CoalescableOp
    for ReplayableWriteOp<T, F>
{
    fn try_run(&mut self, conn: &Connection) -> Result<()> {
        let value = (self.work)(conn)?;
        self.buffered = Some(value);
        Ok(())
    }

    fn deliver_ok(mut self: Box<Self>) {
        if let (Some(reply), Some(value)) = (self.reply.take(), self.buffered.take()) {
            let _ = reply.send(Ok(value));
        }
    }

    fn deliver_err(mut self: Box<Self>, error: EngineError) {
        self.buffered = None;
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(Err(error));
        }
    }

    fn run_and_deliver(mut self: Box<Self>, conn: &Connection) {
        let result = (self.work)(conn);
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(result);
        }
    }
}

type DirectOp = Box<dyn FnOnce(&Connection) + Send>;

enum WorkerMessage {
    /// Non-coalescable operation (reads, explicit transactions, schema migrations, checkpoint, vacuum).
    Direct(DirectOp),
    /// Coalescable write operation eligible to share a `BEGIN IMMEDIATE … COMMIT` transaction
    /// with adjacent writes.
    CoalescableWrite(Box<dyn CoalescableOp>),
    /// Ordered shutdown sentinel: drains prior messages, closes the connection on the worker
    /// thread, and replies when done.
    Shutdown(Option<oneshot::Sender<()>>),
}

struct EngineInner {
    inbox: Sender<WorkerMessage>,
    closed: AtomicBool,
    worker_id: ThreadId,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl Drop for EngineInner {
    fn drop(&mut self) {
        let _ = self.shutdown_sync();
    }
}

impl EngineInner {
    fn shutdown_sync(&self) -> Result<()> {
        let on_worker = thread::current().id() == self.worker_id;
        let first = !self.closed.swap(true, Ordering::AcqRel);
        if first {
            let _ = self.inbox.send(WorkerMessage::Shutdown(None));
        }
        if on_worker {
            return Ok(());
        }
        let handle = self
            .worker
            .lock()
            .map_err(|_| EngineError::WorkerExited)?
            .take();
        if let Some(handle) = handle {
            handle.join().map_err(|_| EngineError::WorkerExited)?;
        }
        Ok(())
    }
}

/// Handle to a single-writer SQLite worker thread owning one [`rusqlite::Connection`].
///
/// Cheap to clone (`Arc`-backed). Every operation is `Send + 'static` and executes sequentially
/// on the database's dedicated worker thread.
#[derive(Clone)]
pub struct SqliteEngine {
    inner: Arc<EngineInner>,
}

impl SqliteEngine {
    /// Opens the database described by `config` on a dedicated worker thread and configures its
    /// PRAGMAs (`busy_timeout`, WAL, `synchronous=NORMAL`, `secure_delete`, `foreign_keys`).
    pub fn open(config: SqliteEngineConfig) -> Result<Self> {
        if let SqliteTarget::File(ref path) = config.target
            && let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }

        let (inbox_tx, inbox_rx) = crossbeam_channel::unbounded::<WorkerMessage>();
        let (init_tx, init_rx) = crossbeam_channel::bounded::<Result<()>>(1);
        let thread_name = config.thread_name.clone();

        let worker = thread::Builder::new().name(thread_name).spawn(move || {
            match open_and_configure(&config) {
                Ok(conn) => {
                    let _ = init_tx.send(Ok(()));
                    worker_loop(conn, inbox_rx);
                }
                Err(error) => {
                    let _ = init_tx.send(Err(error));
                }
            }
        })?;

        let worker_id = worker.thread().id();
        match init_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                inner: Arc::new(EngineInner {
                    inbox: inbox_tx,
                    closed: AtomicBool::new(false),
                    worker_id,
                    worker: Mutex::new(Some(worker)),
                }),
            }),
            Ok(Err(error)) => {
                let _ = worker.join();
                Err(error)
            }
            Err(_) => {
                let _ = worker.join();
                Err(EngineError::WorkerExited)
            }
        }
    }

    /// Returns `true` once shutdown has started.
    pub fn is_closed(&self) -> bool {
        self.inner.closed.load(Ordering::Acquire)
    }

    /// Runs a read-only or non-coalescable query against the connection on the worker thread.
    pub fn read<T, F>(
        &self,
        work: F,
    ) -> impl std::future::Future<Output = Result<T>> + Send + 'static
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> Result<T> + Send + 'static,
    {
        self.enqueue_direct(work)
    }

    /// Runs an exclusive non-coalescable operation (for explicit transactions, migrations, or
    /// multi-statement batches that manage their own transaction).
    pub fn execute_exclusive<T, F>(
        &self,
        work: F,
    ) -> impl std::future::Future<Output = Result<T>> + Send + 'static
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> Result<T> + Send + 'static,
    {
        self.enqueue_direct(work)
    }

    /// Enqueues a coalescable write operation. When multiple writes arrive back-to-back in the
    /// inbox, the worker thread batches them into a single `BEGIN IMMEDIATE … COMMIT` transaction;
    /// if any op fails mid-batch, the transaction is rolled back, the failing op receives its
    /// error, and the remaining ops in the batch are replayed individually so no valid write is
    /// lost.
    ///
    /// Because a coalesced batch may roll back and replay individual writes on mid-batch failure,
    /// `work` takes `FnMut(&Connection) -> Result<T>`.
    pub fn write<T, F>(
        &self,
        work: F,
    ) -> impl std::future::Future<Output = Result<T>> + Send + 'static
    where
        T: Send + 'static,
        F: FnMut(&Connection) -> Result<T> + Send + 'static,
    {
        if self.is_closed() {
            return futures::future::Either::Left(futures::future::ready(Err(EngineError::Closed)));
        }
        let (tx, rx) = oneshot::channel();
        let op = Box::new(ReplayableWriteOp {
            work,
            reply: Some(tx),
            buffered: None,
        });
        if self
            .inner
            .inbox
            .send(WorkerMessage::CoalescableWrite(op))
            .is_err()
        {
            return futures::future::Either::Left(futures::future::ready(Err(EngineError::Closed)));
        }
        futures::future::Either::Right(
            async move { rx.await.unwrap_or(Err(EngineError::WorkerExited)) },
        )
    }

    /// Enqueues a non-coalescable single-shot write (`FnOnce`) that will not be replayed.
    pub fn write_once<T, F>(
        &self,
        work: F,
    ) -> impl std::future::Future<Output = Result<T>> + Send + 'static
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> Result<T> + Send + 'static,
    {
        self.enqueue_direct(work)
    }

    /// Runs `PRAGMA wal_checkpoint(<mode>)` on the worker thread.
    pub fn checkpoint(
        &self,
        mode: CheckpointMode,
    ) -> impl std::future::Future<Output = Result<CheckpointResult>> + Send + 'static {
        self.enqueue_direct(move |conn| {
            let pragma = format!("PRAGMA wal_checkpoint({})", mode.as_pragma_arg());
            let mut stmt = conn.prepare(&pragma)?;
            let mut rows = stmt.query([])?;
            if let Some(row) = rows.next()? {
                Ok(CheckpointResult {
                    busy: row.get(0)?,
                    log_frames: row.get(1)?,
                    checkpointed_frames: row.get(2)?,
                })
            } else {
                Ok(CheckpointResult::default())
            }
        })
    }

    /// Runs `VACUUM` on the worker thread.
    pub fn vacuum(&self) -> impl std::future::Future<Output = Result<()>> + Send + 'static {
        self.enqueue_direct(|conn| {
            conn.execute_batch("VACUUM")?;
            Ok(())
        })
    }

    /// Drains all previously enqueued operations, closes the SQLite connection on the worker
    /// thread, and waits for the worker thread to exit. Idempotent.
    pub fn shutdown(&self) -> impl std::future::Future<Output = Result<()>> + Send + 'static {
        let inner = Arc::clone(&self.inner);
        let on_worker = thread::current().id() == inner.worker_id;
        let first = !inner.closed.swap(true, Ordering::AcqRel);
        let rx = if first {
            let (tx, rx) = oneshot::channel();
            let _ = inner.inbox.send(WorkerMessage::Shutdown(Some(tx)));
            Some(rx)
        } else {
            None
        };
        async move {
            if on_worker {
                return Ok(());
            }
            if let Some(rx) = rx {
                let _ = rx.await;
            }
            let handle = inner
                .worker
                .lock()
                .map_err(|_| EngineError::WorkerExited)?
                .take();
            if let Some(handle) = handle {
                handle.join().map_err(|_| EngineError::WorkerExited)?;
            }
            Ok(())
        }
    }

    /// Synchronously drains pending operations, closes the connection, and joins the worker
    /// thread. Safe to call multiple times or from inside an engine callback (avoids deadlock).
    pub fn shutdown_blocking(&self) -> Result<()> {
        self.inner.shutdown_sync()
    }

    fn enqueue_direct<T, F>(
        &self,
        work: F,
    ) -> impl std::future::Future<Output = Result<T>> + Send + 'static
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> Result<T> + Send + 'static,
    {
        if self.is_closed() {
            return futures::future::Either::Left(futures::future::ready(Err(EngineError::Closed)));
        }
        let (tx, rx) = oneshot::channel();
        let op: DirectOp = Box::new(move |conn| {
            let _ = tx.send(work(conn));
        });
        if self.inner.inbox.send(WorkerMessage::Direct(op)).is_err() {
            return futures::future::Either::Left(futures::future::ready(Err(EngineError::Closed)));
        }
        futures::future::Either::Right(
            async move { rx.await.unwrap_or(Err(EngineError::WorkerExited)) },
        )
    }
}

fn open_and_configure(config: &SqliteEngineConfig) -> Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_CREATE
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = match &config.target {
        SqliteTarget::File(path) => Connection::open_with_flags(path, flags)?,
        SqliteTarget::InMemory => Connection::open_in_memory_with_flags(flags)?,
    };

    conn.busy_timeout(config.busy_timeout)?;

    if matches!(config.target, SqliteTarget::File(_)) {
        if config.wal_mode {
            conn.pragma_update(None, "journal_mode", "WAL")?;
        }
        if config.synchronous_normal {
            conn.pragma_update(None, "synchronous", "NORMAL")?;
        }
    }
    if config.secure_delete {
        conn.pragma_update(None, "secure_delete", "ON")?;
    }
    if config.foreign_keys {
        conn.pragma_update(None, "foreign_keys", "ON")?;
    }

    Ok(conn)
}

fn worker_loop(conn: Connection, inbox: Receiver<WorkerMessage>) {
    let mut batch: Vec<Box<dyn CoalescableOp>> = Vec::new();
    let mut shutdown_reply: Option<oneshot::Sender<()>> = None;

    while let Ok(msg) = inbox.recv() {
        match msg {
            WorkerMessage::Shutdown(reply) => {
                shutdown_reply = reply;
                break;
            }
            WorkerMessage::Direct(op) => {
                op(&conn);
            }
            WorkerMessage::CoalescableWrite(first) => {
                let mut after_batch: Option<WorkerMessage> = None;

                // Fast path: check if another message is already waiting.
                match inbox.try_recv() {
                    Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => {
                        first.run_and_deliver(&conn);
                        continue;
                    }
                    Ok(WorkerMessage::CoalescableWrite(second)) => {
                        batch.clear();
                        batch.push(first);
                        batch.push(second);
                        loop {
                            match inbox.try_recv() {
                                Ok(WorkerMessage::CoalescableWrite(next)) => batch.push(next),
                                Ok(other) => {
                                    after_batch = Some(other);
                                    break;
                                }
                                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
                            }
                        }
                        execute_coalesced_batch(&conn, &mut batch);
                    }
                    Ok(other) => {
                        // Only one coalescable op followed by a non-coalescable op.
                        first.run_and_deliver(&conn);
                        after_batch = Some(other);
                    }
                }

                if let Some(next) = after_batch {
                    match next {
                        WorkerMessage::Shutdown(reply) => {
                            shutdown_reply = reply;
                            break;
                        }
                        WorkerMessage::Direct(op) => op(&conn),
                        WorkerMessage::CoalescableWrite(op) => op.run_and_deliver(&conn),
                    }
                }
            }
        }
    }

    // Fail any messages that raced into the channel after the shutdown sentinel.
    drain_leftovers(&inbox);

    // Explicitly close the SQLite connection on the worker thread before notifying shutdown.
    let _ = conn.close();
    if let Some(reply) = shutdown_reply {
        let _ = reply.send(());
    }
}

fn execute_coalesced_batch(conn: &Connection, batch: &mut Vec<Box<dyn CoalescableOp>>) {
    if let Err(begin_err) = conn.execute_batch("BEGIN IMMEDIATE") {
        // Could not open a coalesced transaction; fall back to individual execution.
        let _ = begin_err;
        for op in batch.drain(..) {
            op.run_and_deliver(conn);
        }
        return;
    }

    let mut failed: Option<(usize, EngineError)> = None;
    for (idx, op) in batch.iter_mut().enumerate() {
        if let Err(error) = op.try_run(conn) {
            failed = Some((idx, error));
            break;
        }
    }

    match failed {
        None => match conn.execute_batch("COMMIT") {
            Ok(()) => {
                for op in batch.drain(..) {
                    op.deliver_ok();
                }
            }
            Err(commit_err) => {
                let _ = conn.execute_batch("ROLLBACK");
                let message = format!("coalesced batch commit failed: {commit_err}");
                for op in batch.drain(..) {
                    op.deliver_err(EngineError::Transaction(message.clone()));
                }
            }
        },
        Some((failed_idx, error)) => {
            let _ = conn.execute_batch("ROLLBACK");
            let mut failed_error = Some(error);
            for (idx, op) in batch.drain(..).enumerate() {
                if idx == failed_idx {
                    let err = failed_error.take().unwrap_or_else(|| {
                        EngineError::Transaction("batch operation failed".into())
                    });
                    op.deliver_err(err);
                } else {
                    // Replay both earlier (rolled-back) ops and remaining ops individually so
                    // valid writes are never lost due to an unrelated sibling's failure.
                    op.run_and_deliver(conn);
                }
            }
        }
    }
}

fn drain_leftovers(inbox: &Receiver<WorkerMessage>) {
    while let Ok(leftover) = inbox.try_recv() {
        match leftover {
            WorkerMessage::Shutdown(Some(reply)) => {
                let _ = reply.send(());
            }
            WorkerMessage::Shutdown(None) => {}
            WorkerMessage::Direct(_) => {
                // Dropping the DirectOp drops its oneshot::Sender, which yields WorkerExited/Closed.
            }
            WorkerMessage::CoalescableWrite(op) => {
                op.deliver_err(EngineError::Closed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::executor::block_on;
    use std::sync::atomic::AtomicUsize;

    fn temp_db_path(name: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        dir.push(format!("tinto-sqlite-engine-test-{name}-{nanos}"));
        dir.push("test.sqlite");
        dir
    }

    #[test]
    fn configures_wal_synchronous_and_secure_delete_pragmas() {
        let path = temp_db_path("pragmas");
        let engine = SqliteEngine::open(
            SqliteEngineConfig::file(&path)
                .with_thread_name("test-pragmas")
                .with_secure_delete(true),
        )
        .unwrap();

        let (journal_mode, sync_mode, secure_delete, foreign_keys): (String, i64, i64, i64) =
            block_on(engine.read(|conn| {
                let jm: String = conn.pragma_query_value(None, "journal_mode", |r| r.get(0))?;
                let sm: i64 = conn.pragma_query_value(None, "synchronous", |r| r.get(0))?;
                let sd: i64 = conn.pragma_query_value(None, "secure_delete", |r| r.get(0))?;
                let fk: i64 = conn.pragma_query_value(None, "foreign_keys", |r| r.get(0))?;
                Ok((jm, sm, sd, fk))
            }))
            .unwrap();

        assert_eq!(journal_mode.to_ascii_lowercase(), "wal");
        assert_eq!(sync_mode, 1); // NORMAL = 1
        assert_eq!(secure_delete, 1);
        assert_eq!(foreign_keys, 1);

        let cp = block_on(engine.checkpoint(CheckpointMode::Truncate)).unwrap();
        assert_eq!(cp.busy, 0);
        block_on(engine.vacuum()).unwrap();
        block_on(engine.shutdown()).unwrap();

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn coalesces_adjacent_writes_into_single_transaction() {
        let engine = SqliteEngine::open(SqliteEngineConfig::in_memory()).unwrap();
        block_on(engine.execute_exclusive(|conn| {
            conn.execute_batch("CREATE TABLE items (id INTEGER PRIMARY KEY, val TEXT NOT NULL)")?;
            Ok(())
        }))
        .unwrap();

        // Pause the worker briefly using a barrier op so multiple writes queue up in the inbox.
        let (gate_tx, gate_rx) = crossbeam_channel::bounded::<()>(0);
        let (started_tx, started_rx) = crossbeam_channel::bounded::<()>(1);
        let blocker_engine = engine.clone();
        let blocker = thread::spawn(move || {
            block_on(blocker_engine.read(move |_conn| {
                let _ = started_tx.send(());
                let _ = gate_rx.recv();
                Ok(())
            }))
            .unwrap();
        });
        started_rx.recv().unwrap();

        // Enqueue 5 coalescable writes while the worker is busy; each observes `!conn.is_autocommit()`.
        let in_tx_count = Arc::new(AtomicUsize::new(0));
        let mut handles = Vec::new();
        for i in 0..5_i64 {
            let eng = engine.clone();
            let counter = Arc::clone(&in_tx_count);
            handles.push(thread::spawn(move || {
                block_on(eng.write(move |conn| {
                    if !conn.is_autocommit() {
                        counter.fetch_add(1, Ordering::SeqCst);
                    }
                    conn.execute(
                        "INSERT INTO items (id, val) VALUES (?1, ?2)",
                        rusqlite::params![i, format!("v{i}")],
                    )?;
                    Ok(i)
                }))
            }));
        }

        // Wait a tiny moment so all 5 threads have posted to the inbox.
        thread::sleep(Duration::from_millis(30));
        drop(gate_tx);
        blocker.join().unwrap();

        for (i, h) in handles.into_iter().enumerate() {
            assert_eq!(h.join().unwrap().unwrap(), i as i64);
        }
        assert!(
            in_tx_count.load(Ordering::SeqCst) >= 2,
            "expected queued writes to share a coalesced transaction, observed {}",
            in_tx_count.load(Ordering::SeqCst)
        );

        let count: i64 = block_on(
            engine.read(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0))?)),
        )
        .unwrap();
        assert_eq!(count, 5);
        block_on(engine.shutdown()).unwrap();
    }

    #[test]
    fn mid_batch_failure_rolls_back_and_replays_valid_writes_individually() {
        let engine = SqliteEngine::open(SqliteEngineConfig::in_memory()).unwrap();
        block_on(engine.execute_exclusive(|conn| {
            conn.execute_batch(
                "CREATE TABLE items (id INTEGER PRIMARY KEY, val TEXT NOT NULL CHECK(val != 'bad'))",
            )?;
            Ok(())
        }))
        .unwrap();

        let (gate_tx, gate_rx) = crossbeam_channel::bounded::<()>(0);
        let (started_tx, started_rx) = crossbeam_channel::bounded::<()>(1);
        let blocker_engine = engine.clone();
        let blocker = thread::spawn(move || {
            block_on(blocker_engine.read(move |_| {
                let _ = started_tx.send(());
                let _ = gate_rx.recv();
                Ok(())
            }))
            .unwrap();
        });
        started_rx.recv().unwrap();

        // Queue op 0 (good), op 1 (fails CHECK constraint), op 2 (good) in deterministic order.
        let f0 = engine.write(|conn| {
            conn.execute("INSERT INTO items (id, val) VALUES (1, 'first')", [])?;
            Ok("first")
        });
        let f1 = engine.write(|conn| {
            conn.execute("INSERT INTO items (id, val) VALUES (2, 'bad')", [])?;
            Ok("bad")
        });
        let f2 = engine.write(|conn| {
            conn.execute("INSERT INTO items (id, val) VALUES (3, 'third')", [])?;
            Ok("third")
        });

        let runner = thread::spawn(move || block_on(futures::future::join3(f0, f1, f2)));
        thread::sleep(Duration::from_millis(25));
        drop(gate_tx);
        blocker.join().unwrap();

        let (r0, r1, r2) = runner.join().unwrap();
        assert_eq!(r0.unwrap(), "first");
        assert!(r1.is_err(), "failing op must receive its error");
        assert_eq!(r2.unwrap(), "third");

        let rows: Vec<(i64, String)> = block_on(engine.read(|conn| {
            let mut stmt = conn.prepare("SELECT id, val FROM items ORDER BY id")?;
            let mapped = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            Ok(mapped)
        }))
        .unwrap();
        assert_eq!(rows, vec![(1, "first".into()), (3, "third".into())]);
        block_on(engine.shutdown()).unwrap();
    }

    #[test]
    fn concurrent_reads_and_writes_from_multiple_threads() {
        let path = temp_db_path("concurrent");
        let engine = SqliteEngine::open(SqliteEngineConfig::file(&path)).unwrap();
        block_on(engine.execute_exclusive(|conn| {
            conn.execute_batch("CREATE TABLE kv (k TEXT PRIMARY KEY, v INTEGER NOT NULL)")?;
            Ok(())
        }))
        .unwrap();

        let mut workers = Vec::new();
        for t in 0..8_i64 {
            let eng = engine.clone();
            workers.push(thread::spawn(move || {
                for j in 0..10_i64 {
                    let key = format!("k-{t}-{j}");
                    let val = t * 100 + j;
                    let key_w = key.clone();
                    block_on(eng.write(move |conn| {
                        conn.execute(
                            "INSERT OR REPLACE INTO kv (k, v) VALUES (?1, ?2)",
                            rusqlite::params![key_w, val],
                        )?;
                        Ok(())
                    }))
                    .unwrap();
                    let read_back: i64 = block_on(eng.read(move |conn| {
                        Ok(conn.query_row(
                            "SELECT v FROM kv WHERE k = ?1",
                            rusqlite::params![key],
                            |r| r.get(0),
                        )?)
                    }))
                    .unwrap();
                    assert_eq!(read_back, val);
                }
            }));
        }
        for w in workers {
            w.join().unwrap();
        }

        let total: i64 = block_on(
            engine.read(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM kv", [], |r| r.get(0))?)),
        )
        .unwrap();
        assert_eq!(total, 80);
        block_on(engine.shutdown()).unwrap();
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn shutdown_drains_pending_work_and_rejects_new_calls() {
        let engine = SqliteEngine::open(SqliteEngineConfig::in_memory()).unwrap();
        block_on(engine.execute_exclusive(|conn| {
            conn.execute_batch("CREATE TABLE log (n INTEGER)")?;
            Ok(())
        }))
        .unwrap();

        let w = engine.write(|conn| {
            conn.execute("INSERT INTO log (n) VALUES (1)", [])?;
            Ok(1)
        });
        let r = engine.read(|conn| {
            Ok(conn.query_row("SELECT COUNT(*) FROM log", [], |row| row.get::<_, i64>(0))?)
        });
        let s = engine.shutdown();
        let (wr, rr, sr) = block_on(futures::future::join3(w, r, s));
        assert_eq!(wr.unwrap(), 1);
        assert_eq!(rr.unwrap(), 1);
        assert!(sr.is_ok());
        assert!(engine.is_closed());

        // Subsequent operations fail cleanly with EngineError::Closed.
        assert!(matches!(
            block_on(engine.read(|_| Ok(()))),
            Err(EngineError::Closed)
        ));
        assert!(matches!(
            block_on(engine.write(|_| Ok(()))),
            Err(EngineError::Closed)
        ));
        // Second shutdown is idempotent.
        assert!(block_on(engine.shutdown()).is_ok());
    }
}
