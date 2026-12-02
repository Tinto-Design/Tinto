//! Native relational SQLite storage integration tests:
//! - Declarative monotonic migrations, idempotent reopen, incremental upgrade, and atomic rollback
//! - Parameterized CRUD for all `SqlValue` types (`Null`, `Integer`, `Real`, `Text`, `Blob`) and
//!   SQL injection safety
//! - Atomic `execute_batch` commit and constraint-violation rollback
//! - Multi-database registry, `checkpoint`, `vacuum`, and `close`
//! - Concurrent multi-thread reads & writes against a WAL database
//! - `:memory:` isolation and DI builder replacement

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use futures::executor::block_on;
use tinto_app::di::StartupInitializationContext;
use tinto_app::services::sqlite::{SQLiteStorage, SqlError, SqlMigration, SqlStatement, SqlValue};
use tinto_app::{TintoAppBuilder, ServiceProvider};
use tinto_services_sqlite::{SQLiteAppBuilderExt as _, WebVfsMode};

fn temp_dir(label: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "tinto-services-sqlite-{label}-{}-{id}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn start_builder(builder: TintoAppBuilder) -> ServiceProvider {
    let services = builder.build().unwrap();
    block_on(
        services
            .startup_registry()
            .initialize(StartupInitializationContext::new(services.clone())),
    )
    .unwrap();
    services
}

fn migration(version: u32, name: &str, sql: &str) -> SqlMigration {
    SqlMigration {
        version,
        name: name.into(),
        sql: sql.into(),
    }
}

#[test]
fn migrations_apply_reopen_idempotently_and_upgrade_incrementally() {
    let dir = TempDirGuard(temp_dir("migrations"));
    let db_path = dir.0.join("app.sqlite");
    let path_str = db_path.to_string_lossy().into_owned();

    let m1 = migration(
        1,
        "create_users",
        "CREATE TABLE users (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL);",
    );
    let m2 = migration(
        2,
        "add_email",
        "ALTER TABLE users ADD COLUMN email TEXT DEFAULT '';",
    );

    // First open: runs v1 and v2.
    {
        let p = path_str.clone();
        let m1c = m1.clone();
        let m2c = m2.clone();
        let services = start_builder(TintoAppBuilder::new().add_sqlite_storage(move |opts| {
            opts.path(p.clone())
                .migration(m1c.version, m1c.name.clone(), m1c.sql.clone())
                .migration(m2c.version, m2c.name.clone(), m2c.sql.clone());
        }));
        let sqlite = services.required_service::<dyn SQLiteStorage>().unwrap();

        let ver_row =
            block_on(sqlite.query_one("default".into(), "PRAGMA user_version".into(), vec![]))
                .unwrap()
                .unwrap();
        assert_eq!(ver_row.get("user_version"), Some(&SqlValue::Integer(2)));

        let exec = block_on(sqlite.execute(
            "default".into(),
            "INSERT INTO users (name, email) VALUES (?1, ?2)".into(),
            vec![
                SqlValue::Text("Ada".into()),
                SqlValue::Text("ada@example.com".into()),
            ],
        ))
        .unwrap();
        assert_eq!(exec.rows_affected, 1);
        assert_eq!(exec.last_insert_row_id, 1);

        block_on(sqlite.close("default".into())).unwrap();
    }

    // Reopen with same migrations + new v3: v1 and v2 are skipped (idempotent), v3 runs.
    let m3 = migration(
        3,
        "add_active",
        "ALTER TABLE users ADD COLUMN active INTEGER NOT NULL DEFAULT 1;",
    );
    {
        let p = path_str.clone();
        let services = start_builder(TintoAppBuilder::new().add_sqlite_storage(move |opts| {
            opts.path(p.clone())
                .migrations([m1.clone(), m2.clone(), m3.clone()]);
        }));
        let sqlite = services.required_service::<dyn SQLiteStorage>().unwrap();

        let ver_row =
            block_on(sqlite.query_one("default".into(), "PRAGMA user_version".into(), vec![]))
                .unwrap()
                .unwrap();
        assert_eq!(ver_row.get("user_version"), Some(&SqlValue::Integer(3)));

        let row = block_on(sqlite.query_one(
            "default".into(),
            "SELECT id, name, email, active FROM users WHERE name = ?1".into(),
            vec![SqlValue::Text("Ada".into())],
        ))
        .unwrap()
        .unwrap();
        assert_eq!(row.get("name"), Some(&SqlValue::Text("Ada".into())));
        assert_eq!(
            row.get("email"),
            Some(&SqlValue::Text("ada@example.com".into()))
        );
        assert_eq!(row.get("active"), Some(&SqlValue::Integer(1)));

        block_on(sqlite.close("default".into())).unwrap();
    }
}

#[test]
fn failed_migration_rolls_back_atomically_and_leaves_user_version_unchanged() {
    let dir = TempDirGuard(temp_dir("mig_rollback"));
    let db_path = dir.0.join("rollback.sqlite");
    let path_str = db_path.to_string_lossy().into_owned();

    // Open and succeed with v1.
    let services = start_builder(TintoAppBuilder::new().add_sqlite_storage(move |opts| {
        opts.path(path_str.clone()).migration(
            1,
            "init",
            "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT NOT NULL);",
        );
    }));
    let sqlite = services.required_service::<dyn SQLiteStorage>().unwrap();

    // Attempt upgrading with valid v2 + invalid v3 inside one `open()` call:
    // the entire migration transaction must roll back so v2's table does NOT exist and
    // `PRAGMA user_version` stays at 1.
    let err = block_on(sqlite.open(
        "default".into(),
        vec![
            migration(
                2,
                "partial_table",
                "CREATE TABLE should_not_exist (id INTEGER PRIMARY KEY);",
            ),
            migration(3, "broken_sql", "CREATE TABLE broken (INVALID SYNTAX HERE"),
        ],
    ))
    .unwrap_err();
    assert!(
        matches!(err, SqlError::MigrationFailed { version: 3, .. }),
        "expected MigrationFailed v3, got {err:?}"
    );

    let ver_row =
        block_on(sqlite.query_one("default".into(), "PRAGMA user_version".into(), vec![]))
            .unwrap()
            .unwrap();
    assert_eq!(ver_row.get("user_version"), Some(&SqlValue::Integer(1)));

    let leaked_table = block_on(sqlite.query_one(
        "default".into(),
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'should_not_exist'".into(),
        vec![],
    ))
    .unwrap();
    assert!(
        leaked_table.is_none(),
        "rolled-back v2 migration table must not persist"
    );

    block_on(sqlite.close("default".into())).unwrap();
}

#[test]
fn rejects_invalid_database_names_and_non_monotonic_migrations() {
    let services = start_builder(TintoAppBuilder::new().add_in_memory_sqlite_storage(|_| {}));
    let sqlite = services.required_service::<dyn SQLiteStorage>().unwrap();

    for bad_name in [
        "",
        "   ",
        "../escape",
        "a/b",
        "CON",
        "nul.sqlite",
        ".hidden",
    ] {
        let err = block_on(sqlite.open(bad_name.into(), vec![])).unwrap_err();
        assert!(
            matches!(err, SqlError::InvalidName(_)),
            "expected InvalidName for {bad_name:?}, got {err:?}"
        );
    }

    let dup_err = block_on(sqlite.open(
        "bad_migs".into(),
        vec![
            migration(1, "a", "SELECT 1;"),
            migration(1, "b", "SELECT 1;"),
        ],
    ))
    .unwrap_err();
    assert!(matches!(
        dup_err,
        SqlError::MigrationFailed { version: 1, .. }
    ));

    let dec_err = block_on(sqlite.open(
        "bad_migs".into(),
        vec![
            migration(2, "a", "SELECT 1;"),
            migration(1, "b", "SELECT 1;"),
        ],
    ))
    .unwrap_err();
    assert!(matches!(
        dec_err,
        SqlError::MigrationFailed { version: 1, .. }
    ));

    let zero_err =
        block_on(sqlite.open("bad_migs".into(), vec![migration(0, "zero", "SELECT 1;")]))
            .unwrap_err();
    assert!(matches!(
        zero_err,
        SqlError::MigrationFailed { version: 0, .. }
    ));
}

#[test]
fn parameterized_crud_supports_all_sql_value_types_and_blocks_sql_injection() {
    let services = start_builder(TintoAppBuilder::new().add_in_memory_sqlite_storage(|opts| {
        opts.migration(
            1,
            "all_types",
            "CREATE TABLE items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                nullable TEXT,
                count INTEGER NOT NULL,
                ratio REAL NOT NULL,
                label TEXT NOT NULL,
                payload BLOB NOT NULL
            );",
        );
    }));
    let sqlite = services.required_service::<dyn SQLiteStorage>().unwrap();

    let injection = "'; DROP TABLE items; --";
    let binary = vec![0_u8, 1, 2, 127, 128, 255, 0, 42];
    let exec = block_on(sqlite.execute(
        "default".into(),
        "INSERT INTO items (nullable, count, ratio, label, payload) VALUES (?1, ?2, ?3, ?4, ?5)"
            .into(),
        vec![
            SqlValue::Null,
            SqlValue::Integer(-9_007_199_254_740_991),
            SqlValue::Real(3.25),
            SqlValue::Text(injection.into()),
            SqlValue::Blob(binary.clone()),
        ],
    ))
    .unwrap();
    assert_eq!(exec.rows_affected, 1);
    assert_eq!(exec.last_insert_row_id, 1);

    // Also test empty blob.
    block_on(sqlite.execute(
        "default".into(),
        "INSERT INTO items (nullable, count, ratio, label, payload) VALUES (?1, ?2, ?3, ?4, ?5)"
            .into(),
        vec![
            SqlValue::Text("present".into()),
            SqlValue::Integer(42),
            SqlValue::Real(-0.5),
            SqlValue::Text("second".into()),
            SqlValue::Blob(Vec::new()),
        ],
    ))
    .unwrap();

    let rows = block_on(sqlite.query(
        "default".into(),
        "SELECT id, nullable, count, ratio, label, payload FROM items ORDER BY id".into(),
        vec![],
    ))
    .unwrap();
    assert_eq!(rows.len(), 2, "table must survive SQL injection payload");
    assert_eq!(rows[0].get("nullable"), Some(&SqlValue::Null));
    assert_eq!(
        rows[0].get("count"),
        Some(&SqlValue::Integer(-9_007_199_254_740_991))
    );
    assert_eq!(rows[0].get("ratio"), Some(&SqlValue::Real(3.25)));
    assert_eq!(
        rows[0].get("label"),
        Some(&SqlValue::Text(injection.into()))
    );
    assert_eq!(rows[0].get("payload"), Some(&SqlValue::Blob(binary)));
    assert_eq!(rows[1].get("payload"), Some(&SqlValue::Blob(Vec::new())));

    let missing = block_on(sqlite.query_one(
        "default".into(),
        "SELECT id FROM items WHERE id = ?1".into(),
        vec![SqlValue::Integer(999)],
    ))
    .unwrap();
    assert!(missing.is_none());
}

#[test]
fn execute_batch_commits_atomically_and_rolls_back_on_constraint_violation() {
    let services = start_builder(TintoAppBuilder::new().add_in_memory_sqlite_storage(|opts| {
        opts.migration(
            1,
            "accounts",
            "CREATE TABLE accounts (
                name TEXT PRIMARY KEY,
                balance INTEGER NOT NULL CHECK(balance >= 0)
            );",
        );
    }));
    let sqlite = services.required_service::<dyn SQLiteStorage>().unwrap();

    // Atomic commit of two inserts.
    let results = block_on(sqlite.execute_batch(
        "default".into(),
        vec![
            SqlStatement {
                sql: "INSERT INTO accounts (name, balance) VALUES (?1, ?2)".into(),
                params: vec![SqlValue::Text("alice".into()), SqlValue::Integer(100)],
            },
            SqlStatement {
                sql: "INSERT INTO accounts (name, balance) VALUES (?1, ?2)".into(),
                params: vec![SqlValue::Text("bob".into()), SqlValue::Integer(50)],
            },
        ],
    ))
    .unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].rows_affected, 1);
    assert_eq!(results[1].rows_affected, 1);

    // Atomic rollback when 2nd statement violates CHECK(balance >= 0).
    let err = block_on(sqlite.execute_batch(
        "default".into(),
        vec![
            SqlStatement {
                sql: "UPDATE accounts SET balance = balance + 200 WHERE name = ?1".into(),
                params: vec![SqlValue::Text("bob".into())],
            },
            SqlStatement {
                sql: "UPDATE accounts SET balance = balance - 200 WHERE name = ?1".into(),
                params: vec![SqlValue::Text("alice".into())],
            },
        ],
    ))
    .unwrap_err();
    assert!(matches!(err, SqlError::Query(_)));

    // Bob's balance must remain 50 because the first statement rolled back.
    let bob = block_on(sqlite.query_one(
        "default".into(),
        "SELECT balance FROM accounts WHERE name = ?1".into(),
        vec![SqlValue::Text("bob".into())],
    ))
    .unwrap()
    .unwrap();
    assert_eq!(bob.get("balance"), Some(&SqlValue::Integer(50)));
}

#[test]
fn multi_database_checkpoint_vacuum_and_close() {
    let dir = TempDirGuard(temp_dir("multi_db"));
    let base = dir.0.to_string_lossy().into_owned();

    let services = start_builder(TintoAppBuilder::new().add_sqlite_storage(move |opts| {
        opts.base_dir(base.clone())
            .name("primary")
            .web_vfs(WebVfsMode::RelaxedIdb)
            .migration(
                1,
                "init",
                "CREATE TABLE kv (k TEXT PRIMARY KEY, v TEXT NOT NULL);",
            );
    }));
    let sqlite = services.required_service::<dyn SQLiteStorage>().unwrap();

    // Open a second named DB alongside the default `"primary"` DB.
    block_on(sqlite.open(
        "analytics".into(),
        vec![migration(
            1,
            "events",
            "CREATE TABLE events (id INTEGER PRIMARY KEY, kind TEXT NOT NULL);",
        )],
    ))
    .unwrap();

    // Write to both DBs (testing `"default"` alias resolving to configured `"primary"` too).
    block_on(sqlite.execute(
        "default".into(),
        "INSERT INTO kv (k, v) VALUES (?1, ?2)".into(),
        vec![
            SqlValue::Text("theme".into()),
            SqlValue::Text("dark".into()),
        ],
    ))
    .unwrap();
    block_on(sqlite.execute(
        "analytics".into(),
        "INSERT INTO events (kind) VALUES (?1)".into(),
        vec![SqlValue::Text("launch".into())],
    ))
    .unwrap();

    // Checkpoint & vacuum both.
    block_on(sqlite.checkpoint("primary".into())).unwrap();
    block_on(sqlite.vacuum("primary".into())).unwrap();
    block_on(sqlite.checkpoint("analytics".into())).unwrap();
    block_on(sqlite.vacuum("analytics".into())).unwrap();

    assert!(dir.0.join("primary.sqlite").exists());
    assert!(dir.0.join("analytics.sqlite").exists());

    // Close `"analytics"`; queries against it now fail with NotOpen while `"primary"` still works.
    block_on(sqlite.close("analytics".into())).unwrap();
    let closed_err =
        block_on(sqlite.query("analytics".into(), "SELECT * FROM events".into(), vec![]))
            .unwrap_err();
    assert!(matches!(closed_err, SqlError::NotOpen(_)));

    let row = block_on(sqlite.query_one(
        "primary".into(),
        "SELECT v FROM kv WHERE k = ?1".into(),
        vec![SqlValue::Text("theme".into())],
    ))
    .unwrap()
    .unwrap();
    assert_eq!(row.get("v"), Some(&SqlValue::Text("dark".into())));

    // Reopening `"analytics"` reads persisted rows back from disk.
    block_on(sqlite.open("analytics".into(), vec![])).unwrap();
    let ev =
        block_on(sqlite.query_one("analytics".into(), "SELECT kind FROM events".into(), vec![]))
            .unwrap()
            .unwrap();
    assert_eq!(ev.get("kind"), Some(&SqlValue::Text("launch".into())));

    block_on(sqlite.close("analytics".into())).unwrap();
    block_on(sqlite.close("primary".into())).unwrap();
}

#[test]
fn concurrent_wal_reads_and_writes_across_threads() {
    let dir = TempDirGuard(temp_dir("concurrent_wal"));
    let db_path = dir.0.join("wal.sqlite").to_string_lossy().into_owned();

    let services = start_builder(TintoAppBuilder::new().add_sqlite_storage(move |opts| {
        opts.path(db_path.clone()).migration(
            1,
            "log",
            "CREATE TABLE log (id INTEGER PRIMARY KEY AUTOINCREMENT, worker INTEGER NOT NULL, seq INTEGER NOT NULL);",
        );
    }));
    let sqlite = services.required_service::<dyn SQLiteStorage>().unwrap();

    // Verify WAL journal mode is active on the file-backed DB.
    let jm = block_on(sqlite.query_one("default".into(), "PRAGMA journal_mode".into(), vec![]))
        .unwrap()
        .unwrap();
    assert_eq!(jm.get("journal_mode"), Some(&SqlValue::Text("wal".into())));

    let mut handles = Vec::new();
    for worker in 0..6_i64 {
        let store = Arc::clone(&sqlite);
        handles.push(thread::spawn(move || {
            for seq in 0..25_i64 {
                block_on(store.execute(
                    "default".into(),
                    "INSERT INTO log (worker, seq) VALUES (?1, ?2)".into(),
                    vec![SqlValue::Integer(worker), SqlValue::Integer(seq)],
                ))
                .unwrap();
                if seq % 5 == 0 {
                    let _ = block_on(store.query_one(
                        "default".into(),
                        "SELECT COUNT(*) AS cnt FROM log".into(),
                        vec![],
                    ))
                    .unwrap();
                }
            }
        }));
    }

    for handle in handles {
        handle.join().unwrap();
    }

    let total = block_on(sqlite.query_one(
        "default".into(),
        "SELECT COUNT(*) AS cnt FROM log".into(),
        vec![],
    ))
    .unwrap()
    .unwrap();
    assert_eq!(total.get("cnt"), Some(&SqlValue::Integer(150)));
    block_on(sqlite.close("default".into())).unwrap();
}

#[test]
fn in_memory_mode_is_isolated_and_replaces_persistent_registration() {
    let dir = TempDirGuard(temp_dir("mem_isolation"));
    let unused_disk_path = dir.0.join("should-never-exist.sqlite");
    let unused_str = unused_disk_path.to_string_lossy().into_owned();

    // Register persistent first, then replace with in-memory: disk file must NOT be created.
    let s1 = start_builder(
        TintoAppBuilder::new()
            .add_sqlite_storage(move |opts| {
                opts.path(unused_str.clone());
            })
            .add_in_memory_sqlite_storage(|opts| {
                opts.migration(
                    1,
                    "init",
                    "CREATE TABLE docs (id INTEGER PRIMARY KEY, title TEXT NOT NULL);",
                );
            }),
    );
    let s2 = start_builder(TintoAppBuilder::new().add_in_memory_sqlite_storage(|opts| {
        opts.migration(
            1,
            "init",
            "CREATE TABLE docs (id INTEGER PRIMARY KEY, title TEXT NOT NULL);",
        );
    }));

    assert!(
        !unused_disk_path.exists(),
        "replaced persistent SQLite registration must not create disk files"
    );

    let db1 = s1.required_service::<dyn SQLiteStorage>().unwrap();
    let db2 = s2.required_service::<dyn SQLiteStorage>().unwrap();

    block_on(db1.execute(
        "default".into(),
        "INSERT INTO docs (title) VALUES (?1)".into(),
        vec![SqlValue::Text("only-in-db1".into())],
    ))
    .unwrap();

    // Also open a second named DB inside db1; it must be isolated from db1's `"default"`.
    block_on(db1.open(
        "other".into(),
        vec![migration(
            1,
            "init",
            "CREATE TABLE docs (id INTEGER PRIMARY KEY, title TEXT NOT NULL);",
        )],
    ))
    .unwrap();

    let rows_db2 =
        block_on(db2.query("default".into(), "SELECT title FROM docs".into(), vec![])).unwrap();
    let rows_other =
        block_on(db1.query("other".into(), "SELECT title FROM docs".into(), vec![])).unwrap();
    assert!(
        rows_db2.is_empty(),
        "separate :memory: instances must be isolated"
    );
    assert!(
        rows_other.is_empty(),
        "separate named :memory: databases must be isolated"
    );
}
