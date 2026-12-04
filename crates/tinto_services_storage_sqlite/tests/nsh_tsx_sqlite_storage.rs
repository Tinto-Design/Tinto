//! Headless TSX integration tests for `tinto_services_storage_sqlite`:
//! - Co-registration with `tinto_services_storage` (idempotent contract registration, zero duplicates)
//! - End-to-end `addSQLiteKeyValueStorage` + `addSQLiteSecureKeyValueStorage` with `KeyValueStore`,
//!   `SecureKeyValueStore`, `InputMapService`, and `HistoryService`
//! - Persistence across separate engine runs (simulated app restart)
//! - TypeScript declarations, documentation completeness, and Web security warning presence

#![cfg(not(target_arch = "wasm32"))]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use nsh_core::element::Registry;
use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};
use tinto_app::services::operations::{
    DomainOperation, OperationApplyResult, OperationOrigin, OperationService,
    OperationTargetHandler, OperationTargetId,
};
use tinto_app_nsh::testing;
use tinto_app_nsh::ts::ServiceProvider;

#[derive(Clone, Deserialize, Serialize)]
struct SetDocValue(u32);

impl DomainOperation for SetDocValue {
    const KIND: &'static str = "sqlite.test.set";
    const VERSION: u32 = 1;
}

static DOC_VALUE: Mutex<u32> = Mutex::new(0);

struct DocTarget;

impl OperationTargetHandler<SetDocValue> for DocTarget {
    fn apply_atomically(
        &self,
        operation: &SetDocValue,
        _origin: &OperationOrigin,
    ) -> Result<OperationApplyResult<SetDocValue>, String> {
        let mut value = DOC_VALUE.lock().unwrap();
        let before = std::mem::replace(&mut *value, operation.0);
        Ok(OperationApplyResult::applied(
            SetDocValue(before),
            ["value"],
            u64::from(before),
            u64::from(operation.0),
        ))
    }
}

/// Rust operation probe for driving `HistoryService` over SQLite `KeyValueStore`.
#[module]
struct HistoryProbe;

#[module]
impl HistoryProbe {
    /// Registers target `doc` if needed and submits `SetDocValue(value)` as `LocalUser`.
    pub(crate) fn edit(services: Instance<ServiceProvider>, value: u32) {
        let operations = services
            .with(|services| {
                services
                    .services()
                    .required_service::<dyn OperationService>()
            })
            .unwrap();
        let id = OperationTargetId::new("doc").unwrap();
        if !operations.has_target(&id) {
            futures::executor::block_on(
                operations.register_handler(id.clone(), Arc::new(DocTarget)),
            )
            .unwrap();
        }
        futures::executor::block_on(operations.submit(
            &id,
            SetDocValue(value),
            OperationOrigin::LocalUser,
        ))
        .unwrap();
    }
}

fn temp_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let seq = NEXT.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let pid = std::process::id();
    std::env::temp_dir().join(format!("tinto-sqlite-kv-tsx-{label}-{pid}-{nanos}-{seq}"))
}

fn full_set() -> Registry {
    testing::set(|set| {
        // Register BOTH `storage` and `storage_sqlite` to prove idempotent shared registration.
        tinto_services_storage::register(set);
        tinto_services_storage_sqlite::register(set);
        tinto_services_operations::register(set);
        tinto_services_history::register(set);
        tinto_services_input_map::register(set);
        set.module::<HistoryProbe>();
    })
}

fn sqlite_only_set() -> Registry {
    testing::set(tinto_services_storage_sqlite::register)
}

#[test]
fn tsx_sqlite_kv_secure_kv_input_map_and_history_end_to_end_and_persist() {
    let dir = temp_dir("e2e");
    let kv_path = dir.join("app-kv.sqlite");
    let secure_path = dir.join("app-secure.sqlite");
    let kv_js = serde_json::to_string(&kv_path.to_string_lossy().as_ref()).unwrap();
    let secure_js = serde_json::to_string(&secure_path.to_string_lossy().as_ref()).unwrap();

    // Run 1: write KV, Secure KV, InputMap user binding, and persistent History operation.
    let run1 = format!(
        r#"import {{ mount, signal, Text }} from "nsh";
import {{
  HistoryProbe,
  HistoryService,
  InputMapService,
  KeyValueStore,
  TintoAppBuilder,
  SecureKeyValueStore,
}} from "test/app";

const shown = signal("waiting");
setTimeout(async () => {{
  const lines = [];
  try {{
    const services = await new TintoAppBuilder()
      .addHostFakes()
      .addSQLiteKeyValueStorage((o) => o.path({kv_js}))
      .addSQLiteSecureKeyValueStorage((o) =>
        o.path({secure_js}).passphrase("tsx-test-pass").pbkdf2Iterations(1000)
      )
      .addOperations()
      .addPersistentHistory()
      .addInputMap((o) => o.bindKey("Editor", "ctrl-s", "save"))
      .start();

    const kv = services.getRequiredService(KeyValueStore);
    lines.push(`${{kv.capabilities.persistent}} ${{kv.capabilities.secure}} ${{kv.capabilities.securityLevel}}`);
    await kv.set("prefs", "lang", "en");
    await kv.setJson("prefs", "zoom", {{ pct: 125 }});
    lines.push(`${{await kv.get("prefs", "lang")}} ${{(await kv.getJson("prefs", "zoom")).pct}}`);
    lines.push((await kv.keys("prefs")).join(","));

    const secure = services.getRequiredService(SecureKeyValueStore);
    lines.push(`${{secure.capabilities.persistent}} ${{secure.capabilities.secure}} ${{secure.capabilities.securityLevel}} ${{secure.capabilities.hardwareBacked}}`);
    await secure.set("auth", "token", "secret-bearer-42");
    await secure.setJson("auth", "session", {{ user: "ada" }});
    lines.push(`${{await secure.get("auth", "token")}} ${{(await secure.getJson("auth", "session")).user}}`);
    lines.push((await secure.keys("auth")).join(","));

    // InputMap persists user rebinding into SQLite KeyValueStore.
    const inputMap = services.getRequiredService(InputMapService);
    const revBefore = inputMap.revision();
    await inputMap.applyUserDocument(revBefore, {{
      schema_version: 1,
      source: "user",
      revision: revBefore,
      entries: [{{
        context: "Editor",
        binding: {{ kind: "keyboard", value: "ctrl-shift-s" }},
        action: "save",
      }}],
    }});
    lines.push(`imap-rev-${{inputMap.revision()}}`);

    // History persists a recorded transaction into SQLite KeyValueStore.
    const history = services.getRequiredService(HistoryService);
    await history.bindTargetScope("doc", "main");
    HistoryProbe.edit(services, 7);
    lines.push(`hist-undo-${{history.canUndo("main")}}`);
    // The history saves behind its changes, so the scope's key comes a moment after the edit.
    let histKeys = await kv.keys("tinto.history");
    for (let tries = 0; histKeys.length === 0 && tries < 200; tries++) {{
      await new Promise((resolve) => setTimeout(resolve, 10));
      histKeys = await kv.keys("tinto.history");
    }}
    lines.push(`hist-keys-${{histKeys.join(",")}}`);
  }} catch (error) {{
    lines.push(`threw ${{error}}`);
  }}
  shown.set(`done ${{lines.join("|")}}`);
}}, 0);

mount(() => <Text>{{shown()}}</Text>);
"#
    );

    let out1 = testing::run(full_set(), &run1);
    assert_eq!(
        out1,
        "done true false none|en 125|lang,zoom|true true passphrase false|secret-bearer-42 ada|session,token|imap-rev-1|hist-undo-true|hist-keys-main",
        "unexpected run1 output: {out1}"
    );

    // Run 2: fresh engine reopening the same SQLite files verifies durability across restart.
    let run2 = format!(
        r#"import {{ mount, signal, Text }} from "nsh";
import {{
  InputMapService,
  KeyValueStore,
  TintoAppBuilder,
  SecureKeyValueStore,
}} from "test/app";

const shown = signal("waiting");
setTimeout(async () => {{
  const lines = [];
  try {{
    const services = await new TintoAppBuilder()
      .addHostFakes()
      .addSQLiteKeyValueStorage((o) => o.path({kv_js}))
      .addSQLiteSecureKeyValueStorage((o) =>
        o.path({secure_js}).passphrase("tsx-test-pass")
      )
      .addInputMap((o) => o.bindKey("Editor", "ctrl-s", "save"))
      .start();

    const kv = services.getRequiredService(KeyValueStore);
    lines.push(await kv.get("prefs", "lang"));

    const secure = services.getRequiredService(SecureKeyValueStore);
    lines.push(await secure.get("auth", "token"));

    const inputMap = services.getRequiredService(InputMapService);
    const resolved = inputMap.resolve(["Editor"], {{ kind: "keyboard", value: "ctrl-shift-s" }});
    lines.push(resolved ? resolved.action : "none");
  }} catch (error) {{
    lines.push(`threw ${{error}}`);
  }}
  shown.set(`done ${{lines.join("|")}}`);
}}, 0);

mount(() => <Text>{{shown()}}</Text>);
"#
    );

    let out2 = testing::run(full_set(), &run2);
    assert_eq!(
        out2, "done en|secret-bearer-42|save",
        "unexpected run2 output: {out2}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn declarations_include_options_builders_and_web_security_warnings() {
    let set = sqlite_only_set();
    let ts = testing::declarations(&set);

    for expected in [
        "export declare class KeyValueStore {",
        "export declare class SecureKeyValueStore {",
        "export declare class SQLiteKeyValueOptions {",
        "export declare class SQLiteSecureKeyValueOptions {",
        "export interface KeyValueStoreContract {",
        "export interface SecureKeyValueStoreContract {",
        "export type StorageSecurityLevel =",
        "export type StorageCapabilities =",
        "addSQLiteKeyValueStorage(",
        "addSQLiteSecureKeyValueStorage(",
        "fileName(name: string): SQLiteKeyValueOptions;",
        "dbName(name: string): SQLiteKeyValueOptions;",
        "serviceName(name: string): SQLiteSecureKeyValueOptions;",
        "accountName(name: string): SQLiteSecureKeyValueOptions;",
        "passphrase(passphrase: string): SQLiteSecureKeyValueOptions;",
        "webBestEffort(enabled: boolean): SQLiteSecureKeyValueOptions;",
        "NOT XSS-proof",
        "Security Warning (Web)",
    ] {
        assert!(ts.contains(expected), "missing `{expected}` in\n{ts}");
    }

    assert_eq!(set.undocumented(), Vec::<String>::new());
}
