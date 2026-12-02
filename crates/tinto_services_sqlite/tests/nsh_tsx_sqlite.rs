//! Relational SQLite storage in TSX through NSH's engine, headless:
//! - `builder.addInMemorySQLiteStorage(...)` with declarative migrations, JS primitive ↔
//!   `SqlValue` conversion (`null`, `boolean`, `number`, `string`, `Uint8Array`), tagged
//!   `SqlValue`, `queryOne`, atomic `executeBatch` / `transaction` rollback, multi-DB
//!   `open(...)` + `database(name)` scoped handle, `checkpoint`, `vacuum`, and `close`.
//! - `builder.addSQLiteStorage(...)` persisting across app restarts on disk.
//! - Complete TypeScript declarations and doc comments (`set().undocumented().is_empty()`).

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use nsh_core::element::Registry;
use tinto_app_nsh::testing;

fn set() -> Registry {
    testing::set(|set| {
        tinto_services_sqlite::register(set);
    })
}

fn temp_db_path(label: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, Ordering::SeqCst);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "tinto-sqlite-tsx-{label}-{}-{id}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("app.sqlite")
}

const IN_MEMORY_TSX: &str = r#"import { mount, signal, Text } from "nsh";
import { TintoAppBuilder, SQLiteStorage } from "test/app";

const shown = signal("waiting");
setTimeout(async () => {
  const lines = [];
  try {
    const services = await new TintoAppBuilder()
      .addHostFakes()
      .addInMemorySQLiteStorage((opts) => {
        opts
          .migration(1, "init", "CREATE TABLE notes (id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, score REAL, active INTEGER, note TEXT, raw BLOB);")
          .migration(2, "idx", "CREATE UNIQUE INDEX idx_notes_title ON notes(title);");
      })
      .start();

    const sqlite = services.getRequiredService(SQLiteStorage);
    lines.push(String(sqlite === services.getRequiredService(SQLiteStorage)));

    const blob = new Uint8Array([0, 7, 42, 255]);
    const ins = await sqlite.execute(
      "INSERT INTO notes (title, score, active, note, raw) VALUES (?1, ?2, ?3, ?4, ?5)",
      ["hello", 9.5, true, null, blob],
    );
    lines.push(`${ins.rowsAffected}:${ins.lastInsertRowId}`);

    const row = await sqlite.queryOne("SELECT id, title, score, active, note, raw FROM notes WHERE id = ?1", [1]);
    lines.push(`${row.title}|${row.score}|${row.active}|${row.note}|${row.raw instanceof Uint8Array}|${Array.from(row.raw).join(",")}`);

    // Atomic transaction commit + rollback on UNIQUE violation.
    const batch = await sqlite.transaction([
      { sql: "INSERT INTO notes (title, score, active, note, raw) VALUES (?1, ?2, ?3, ?4, ?5)", params: ["second", 1.25, false, "ok", new Uint8Array([1, 2])] },
    ]);
    lines.push(String(batch.length));

    let rolledBack = false;
    try {
      await sqlite.executeBatch([
        { sql: "INSERT INTO notes (title) VALUES (?1)", params: ["third"] },
        { sql: "INSERT INTO notes (title) VALUES (?1)", params: ["hello"] }, // duplicate title
      ]);
    } catch (_err) {
      rolledBack = true;
    }
    const countRow = await sqlite.queryOne("SELECT COUNT(*) AS cnt FROM notes");
    lines.push(`${rolledBack}:${countRow.cnt}`);

    // Multi-DB open + scoped SQLiteDatabase handle.
    await sqlite.open("audit", [
      { version: 1, name: "audit_init", sql: "CREATE TABLE events (id INTEGER PRIMARY KEY, tag TEXT NOT NULL);" },
    ]);
    const audit = sqlite.database("audit");
    await audit.execute("INSERT INTO events (tag) VALUES (?1)", ["boot"]);
    const ev = await audit.queryOne("SELECT tag FROM events");
    lines.push(`${audit.name}:${ev.tag}`);

    await audit.checkpoint();
    await audit.vacuum();
    await audit.close();
    await sqlite.close();
    lines.push("closed");
  } catch (error) {
    lines.push(`threw ${error}`);
  }
  shown.set(`done ${lines.join("/")}`);
}, 0);

mount(() => <Text>{shown()}</Text>);
"#;

#[test]
fn in_memory_sqlite_storage_works_end_to_end_in_tsx() {
    assert_eq!(
        testing::run(set(), IN_MEMORY_TSX),
        "done true/1:1/hello|9.5|1|null|true|0,7,42,255/1/true:2/audit:boot/closed"
    );
}

#[test]
fn persistent_sqlite_storage_persists_across_tsx_app_restarts() {
    let db_path = temp_db_path("persist");
    let dir = db_path.parent().unwrap().to_path_buf();
    let escaped_path = db_path.to_string_lossy().replace('\\', "\\\\");

    let run1 = format!(
        r#"import {{ mount, signal, Text }} from "nsh";
import {{ TintoAppBuilder, SQLiteStorage }} from "test/app";

const shown = signal("waiting");
setTimeout(async () => {{
  try {{
    const services = await new TintoAppBuilder()
      .addHostFakes()
      .addSQLiteStorage((opts) => {{
        opts
          .path("{escaped_path}")
          .webVfs("relaxedIdb")
          .migration(1, "init", "CREATE TABLE kv (k TEXT PRIMARY KEY, v TEXT NOT NULL);");
      }})
      .start();
    const sqlite = services.getRequiredService(SQLiteStorage);
    await sqlite.execute("INSERT INTO kv (k, v) VALUES (?1, ?2)", ["greeting", "persisted"]);
    await sqlite.checkpoint();
    await sqlite.close();
    shown.set("done run1");
  }} catch (error) {{
    shown.set(`done threw ${{error}}`);
  }}
}}, 0);

mount(() => <Text>{{shown()}}</Text>);
"#
    );

    let run2 = format!(
        r#"import {{ mount, signal, Text }} from "nsh";
import {{ TintoAppBuilder, SQLiteStorage }} from "test/app";

const shown = signal("waiting");
setTimeout(async () => {{
  try {{
    const services = await new TintoAppBuilder()
      .addHostFakes()
      .addSQLiteStorage((opts) => {{
        opts
          .path("{escaped_path}")
          .migration(1, "init", "CREATE TABLE kv (k TEXT PRIMARY KEY, v TEXT NOT NULL);")
          .migration(2, "add_meta", "ALTER TABLE kv ADD COLUMN meta TEXT DEFAULT 'v2';");
      }})
      .start();
    const sqlite = services.getRequiredService(SQLiteStorage);
    const row = await sqlite.queryOne("SELECT v, meta FROM kv WHERE k = ?1", ["greeting"]);
    await sqlite.close();
    shown.set(`done ${{row.v}}:${{row.meta}}`);
  }} catch (error) {{
    shown.set(`done threw ${{error}}`);
  }}
}}, 0);

mount(() => <Text>{{shown()}}</Text>);
"#
    );

    assert_eq!(testing::run(set(), &run1), "done run1");
    assert_eq!(testing::run(set(), &run2), "done persisted:v2");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sqlite_classes_options_contract_and_builder_methods_are_declared_and_documented() {
    let registry = set();
    let ts = testing::declarations(&registry);

    for expected in [
        "export declare class SQLiteStorage {",
        "export declare class SQLiteDatabase {",
        "export declare class SQLiteOptions {",
        "export interface SQLiteStorageContract {",
        "export type SqlValue =",
        "export type SqlParam =",
        "export type SqlRow =",
        "export type SqlMigration =",
        "export type SqlExecResult =",
        "export type SqlStatement =",
        "export type SqlBatchStatement =",
        "export type WebVfsMode =",
        "addSQLiteStorage(",
        "addInMemorySQLiteStorage(",
        "database(name: string): SQLiteDatabase;",
        "open(name: string, migrations?: (SqlMigration)[] | null): Promise<void>;",
    ] {
        assert!(ts.contains(expected), "missing `{expected}` in\n{ts}");
    }

    for method in ["addSQLiteStorage(", "addInMemorySQLiteStorage("] {
        let idx = ts
            .find(method)
            .unwrap_or_else(|| panic!("missing {method} in\n{ts}"));
        assert!(
            ts[..idx].trim_end().ends_with("*/"),
            "missing doc comment on {method} in\n{ts}"
        );
    }

    assert_eq!(registry.undocumented(), Vec::<String>::new());
}
