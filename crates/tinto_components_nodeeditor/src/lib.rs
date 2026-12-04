//! Standalone opt-in visual node graph editor component for Tinto apps
//! (`tinto_components_nodeeditor`).
//!
//! Apps add this package via `nsh.json` `"dependencies"` (or `Cargo.toml` for
//! mixed-Rust apps) to import `NodeEditor` and its graph helpers from
//! `"tinto_components_nodeeditor"`. Visual styling is driven purely by the
//! package's default `tinto.nodeeditor.*` component tokens (`tokens/default.theme.json`).

use nsh_core::element::{ModuleTokens, Registry};

/// The TSX module specifier apps import `NodeEditor` from:
/// `import { NodeEditor } from "tinto_components_nodeeditor"`.
pub const SPECIFIER: &str = "tinto_components_nodeeditor";

/// The Rust native module specifier reserved for future native acceleration.
pub const NATIVE_SPECIFIER: &str = "tinto_components_nodeeditor/native";

/// Package identifier for `tinto_components_nodeeditor`'s default tokens.
pub const MODULE_ID: &str = "tinto_components_nodeeditor";

/// Human-readable label for `tinto_components_nodeeditor`'s default tokens.
pub const MODULE_LABEL: &str = "Tinto Node Editor";

/// Default `nsh-theme` JSON document declaring `tinto.nodeeditor.*` component tokens.
pub const DEFAULT_THEME_JSON: &str = include_str!("../tokens/default.theme.json");

/// Returns the [`ModuleTokens`] payload for `tinto_components_nodeeditor`.
pub fn module_tokens() -> ModuleTokens {
    ModuleTokens::new(MODULE_ID, MODULE_LABEL, DEFAULT_THEME_JSON)
}

/// The `tinto_components_nodeeditor` native UI set.
pub fn set() -> Registry {
    registry()
}

#[nsh_core::element::native_module("tinto_components_nodeeditor/native")]
fn native(registry: &mut Registry) {
    registry.module_tokens(module_tokens());
}
