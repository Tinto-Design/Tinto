//! Standalone `nshm` packaging, neutrality, theme-role hygiene, and Meta v2 tests
//! for `tinto_components_nodeeditor`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::Path;

use nsh_core::element::Registry;

#[test]
fn crate_manifest_and_nsh_json_are_valid_nshm() {
    let cargo_toml = include_str!("../Cargo.toml");
    assert!(
        cargo_toml.contains("keywords = [\"nshm\"]"),
        "Cargo.toml must declare keywords = [\"nshm\"]"
    );
    assert!(
        cargo_toml.contains("license.workspace = true"),
        "Cargo.toml must inherit open-source workspace license"
    );
    assert!(
        cargo_toml.contains("nsh-core.workspace = true"),
        "Cargo.toml must depend on nsh-core"
    );

    let nsh_json: serde_json::Value =
        serde_json::from_str(include_str!("../nsh.json")).expect("valid nsh.json");
    assert_eq!(nsh_json["name"], "tinto_components_nodeeditor");
    assert_eq!(nsh_json["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(nsh_json["nsh"], "^0.8");
    let tokens_path = nsh_json["tokens"]
        .as_str()
        .expect("tokens path in nsh.json");
    assert_eq!(tokens_path, "tokens/default.theme.json");
    assert!(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(tokens_path)
            .is_file(),
        "declared tokens/default.theme.json must exist"
    );
    let parsed_tokens = nsh_theme::read(tinto_components_nodeeditor::DEFAULT_THEME_JSON);
    assert!(
        parsed_tokens.diagnostics.is_empty(),
        "nodeeditor default theme has diagnostics: {:#?}",
        parsed_tokens.diagnostics
    );
    for (name, tok) in parsed_tokens.document.tokens.iter() {
        assert!(
            name.starts_with("tinto.nodeeditor."),
            "unexpected token `{name}`"
        );
        assert!(tok.hidden, "module token `{name}` must be hidden");
    }
    let entry = nsh_json["exports"]["tinto_components_nodeeditor"]
        .as_str()
        .expect("exports.tinto_components_nodeeditor");
    assert_eq!(entry, "src/index.tsx");
    assert!(
        Path::new(env!("CARGO_MANIFEST_DIR")).join(entry).is_file(),
        "exported TSX entry must exist"
    );

    assert_eq!(
        tinto_components_nodeeditor::SPECIFIER,
        "tinto_components_nodeeditor"
    );
    assert_eq!(
        tinto_components_nodeeditor::NATIVE_SPECIFIER,
        "tinto_components_nodeeditor/native"
    );

    let sets = vec![tinto::registry(), tinto_components_nodeeditor::set()];
    let _merged = Registry::merged(&sets);
}

#[test]
fn meta_file_has_required_pure_literal_states() {
    let meta = include_str!("../src/NodeEditor.meta.tsx");
    assert!(meta.contains("ComponentMeta<typeof NodeEditor>"));
    for state in [
        "Empty:",
        "SimpleCondition:",
        "TemplateExpression:",
        "ReadOnly:",
    ] {
        assert!(
            meta.contains(state),
            "missing preview state `{state}` in src/NodeEditor.meta.tsx"
        );
    }
    assert!(
        !meta.contains("=>"),
        "NodeEditor.meta.tsx must contain pure literal props only (no arrow functions)"
    );
}

#[test]
fn sources_stay_tinto_neutral_and_avoid_hardcoded_hex_colors() {
    let sources = [
        ("src/lib.rs", include_str!("../src/lib.rs")),
        ("src/index.tsx", include_str!("../src/index.tsx")),
        ("src/types.ts", include_str!("../src/types.ts")),
        ("src/layout.ts", include_str!("../src/layout.ts")),
        ("src/NodeEditor.tsx", include_str!("../src/NodeEditor.tsx")),
        ("src/NodeCard.tsx", include_str!("../src/NodeCard.tsx")),
        ("src/WireLayer.tsx", include_str!("../src/WireLayer.tsx")),
        (
            "src/NodePalette.tsx",
            include_str!("../src/NodePalette.tsx"),
        ),
        (
            "src/NodeEditor.meta.tsx",
            include_str!("../src/NodeEditor.meta.tsx"),
        ),
    ];

    let forbidden_terms = [
        "Tinto Studio",
        "ComponentEditor",
        "Inspector",
        "Playground",
        "Studio",
    ];

    for (name, content) in sources {
        for term in forbidden_terms {
            assert!(
                !content.contains(term),
                "{name} must remain Tinto-neutral (found forbidden term `{term}`)"
            );
        }
        // Check for hardcoded hex colors (#rgb, #rrggbb, #rrggbbaa).
        let bytes = content.as_bytes();
        for (idx, &b) in bytes.iter().enumerate() {
            if b == b'#' {
                let tail = &bytes[idx + 1..];
                let hex_len = tail.iter().take_while(|c| c.is_ascii_hexdigit()).count();
                if matches!(hex_len, 3 | 6 | 8) {
                    let prev_ok = idx == 0
                        || matches!(bytes[idx - 1], b'"' | b'\'' | b'`' | b' ' | b'(' | b':');
                    if prev_ok {
                        let snippet = &content[idx..idx + 1 + hex_len];
                        panic!(
                            "{name} contains hardcoded hex color `{snippet}`; use Tinto theme roles only"
                        );
                    }
                }
            }
        }
    }
}
