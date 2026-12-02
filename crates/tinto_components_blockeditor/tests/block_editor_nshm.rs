//! Standalone `nshm` packaging and coexistence tests for `tinto_components_blockeditor`:
//! verifies `Cargo.toml` declares `keywords = ["nshm"]`, `nsh_specifier_of` discovers
//! `"tinto/components/blockeditor"`, `Registry::merged(&[tinto::registry(), tinto_components_blockeditor::registry()])`
//! succeeds with zero duplicate-registration errors, and TSX importing simultaneously from
//! `"tinto"`, `"tinto/components"`, and `"tinto/components/blockeditor"` bundles and mounts cleanly.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use nsh_core::element::Registry;
use nsh_core::element::description::Description;
use support::Tsx;

/// Mirrors NSH's `specifier_of` line scan (`nsh-cli/src/rust_app.rs`).
fn nsh_specifier_of(code: &str) -> Option<String> {
    code.lines().find_map(|line| {
        const ATTR: &str = "native_module";
        let attr = line.trim().strip_prefix("#[")?;
        let rest = attr[attr.find(ATTR)? + ATTR.len()..].trim_start();
        let rest = rest.strip_prefix('(')?.trim_start().strip_prefix('"')?;
        Some(rest[..rest.find('"')?].to_owned())
    })
}

const COEXISTENCE_TSX: &str = r##"import { mount, signal, Text, View } from "nsh";
import { TintoAppBuilder } from "tinto";
import { Button, Icon } from "tinto/components";
import { BlockEditor } from "tinto/components/blockeditor";

const CHECK_ICON = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='currentColor'%3E%3Ccircle cx='12' cy='12' r='6'/%3E%3C/svg%3E";
const builderOk = signal(typeof TintoAppBuilder === "function" ? "builder:ok" : "builder:missing");

mount(() => (
  <View class="flex-1 gap-gap2">
    <View class="flex-row items-center gap-gap2">
      <Icon icon={CHECK_ICON} size="small" />
      <Button text="Save" variant="primary" />
      <Text>{builderOk()}</Text>
    </View>
    <BlockEditor
      defaultMarkdown={"# Coexisting App\n\nAll three Tinto modules loaded together."}
    />
  </View>
));
"##;

#[test]
fn crate_is_a_valid_standalone_rust_nshm() {
    let manifest = include_str!("../Cargo.toml");
    assert!(
        manifest.contains("keywords = [\"nshm\"]"),
        "crates/tinto_components_blockeditor/Cargo.toml must declare keywords = [\"nshm\"]"
    );
    assert!(
        manifest.contains("nsh-core.workspace = true") || manifest.contains("nsh-core ="),
        "crates/tinto_components_blockeditor/Cargo.toml must depend on nsh-core"
    );

    let lib_source = include_str!("../src/lib.rs");
    assert_eq!(
        nsh_specifier_of(lib_source).as_deref(),
        Some("tinto/components/blockeditor")
    );

    let reg = tinto_components_blockeditor::registry();
    assert_eq!(reg.specifier(), Some("tinto/components/blockeditor"));
    assert_eq!(reg.undocumented(), Vec::<String>::new());
}

#[test]
fn blockeditor_coexists_with_tinto_and_tinto_components_in_merged_registry_and_tsx() {
    let sets = vec![tinto::registry(), tinto_components_blockeditor::registry()];

    // 1. Registry::merged succeeds with zero duplicate-registration panics.
    let _merged = Registry::merged(&sets);

    // 2. Description includes all three specifiers cleanly.
    let description = Description::of(&sets);
    let specifiers: Vec<&str> = description
        .sets
        .iter()
        .map(|s| s.specifier.as_str())
        .collect();
    assert_eq!(
        specifiers,
        ["tinto", "tinto/components", "tinto/components/blockeditor"]
    );

    // 3. TypeScript definitions generate cleanly for all three sets.
    let defs = nsh_js::type_definitions(&description.sets);
    assert!(defs.iter().any(|(p, _)| p == "tinto.d.ts"));
    assert!(defs.iter().any(|(p, _)| p == "tinto/components.d.ts"));
    assert!(
        defs.iter()
            .any(|(p, _)| p == "tinto/components/blockeditor.d.ts")
    );

    // 4. TSX importing "tinto", "tinto/components", and "tinto/components/blockeditor" mounts cleanly.
    let mut app = Tsx::start_with(
        COEXISTENCE_TSX,
        vec![
            nsh_base::registry(),
            tinto::registry(),
            tinto_components_blockeditor::registry(),
        ],
    );
    assert!(
        app.wait(|s| {
            s.text_node("builder:ok").is_some()
                && s.text_node("Save").is_some()
                && s.by_test_id("block-editor").is_some()
                && s.has_text_containing("Coexisting App")
        }),
        "{:?}",
        app.screen.shown()
    );
    drop(app.engine);
}
