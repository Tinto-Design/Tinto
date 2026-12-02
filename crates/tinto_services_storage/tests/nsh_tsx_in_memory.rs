//! `builder.addInMemoryKeyValueStore()` and `builder.addInMemorySecureKeyValueStore()` in TSX,
//! headless: the app's key-value stores kept in memory (not persistent), reached through the
//! `KeyValueStore` and `SecureKeyValueStore` classes; they replace stores registered before them,
//! and are declared with their doc comments.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use nsh_core::element::Registry;
use tinto_app_nsh::testing;

fn set() -> Registry {
    testing::set(tinto_services_storage::register)
}

const TSX: &str = r#"import { mount, signal, Text } from "nsh";
import { KeyValueStore, TintoAppBuilder, SecureKeyValueStore } from "test/app";

const shown = signal("waiting");
setTimeout(async () => {
  const lines = [];
  try {
    const services = await new TintoAppBuilder().addHostFakes()
      .addDefaultKeyValueStore()
      .addInMemoryKeyValueStore()
      .addInMemorySecureKeyValueStore()
      .start();
    const storage = services.getRequiredService(KeyValueStore);
    lines.push(String(storage.capabilities.persistent));
    await storage.set("prefs", "lang", "hr");
    await storage.setJson("prefs", "theme", { scale: 1.25 });
    lines.push(`${await storage.get("prefs", "lang")} ${(await storage.getJson("prefs", "theme")).scale}`);
    lines.push((await storage.keys("prefs")).join(","));

    const secure = services.getRequiredService(SecureKeyValueStore);
    lines.push(`${secure.capabilities.persistent} ${secure.capabilities.secure} ${secure.capabilities.securityLevel} ${secure.capabilities.hardwareBacked}`);
    await secure.set("auth", "token", "secret");
    lines.push(await secure.get("auth", "token"));
  } catch (error) {
    lines.push(`threw ${error}`);
  }
  shown.set(`done ${lines.join("|")}`);
}, 0);

mount(() => <Text>{shown()}</Text>);
"#;

#[test]
fn add_in_memory_key_value_stores_keep_values_in_memory() {
    assert_eq!(
        testing::run(set(), TSX),
        "done false|hr 1.25|lang,theme|false true none false|secret"
    );
}

#[test]
fn add_in_memory_key_value_stores_are_declared() {
    let ts = testing::declarations(&set());
    for method in [
        "addInMemoryKeyValueStore(): TintoAppBuilder;",
        "addInMemorySecureKeyValueStore(): TintoAppBuilder;",
    ] {
        let declared = ts
            .find(method)
            .unwrap_or_else(|| panic!("no {method} in\n{ts}"));
        assert!(
            ts[..declared].trim_end().ends_with("*/"),
            "no doc comment on {method} in\n{ts}"
        );
    }
}
