//! Standalone opt-in visual node graph editor component for RayX apps
//! (`rayx_components_nodeeditor`).
//!
//! Apps add this package via `nsh.json` `"dependencies"` (or `Cargo.toml` for
//! mixed-Rust apps) to import `NodeEditor` and its graph helpers from
//! `"rayx_components_nodeeditor"`. The interactive UI is authored in
//! TypeScript/TSX (`src/index.tsx`) and styled exclusively with RayX
//! design-system theme roles.

use nsh_core::element::Registry;

/// The TSX module specifier apps import `NodeEditor` from:
/// `import { NodeEditor } from "rayx_components_nodeeditor"`.
pub const SPECIFIER: &str = "rayx_components_nodeeditor";

/// The Rust native module specifier reserved for future native acceleration.
pub const NATIVE_SPECIFIER: &str = "rayx_components_nodeeditor/native";

/// The `rayx_components_nodeeditor` native UI set (currently empty while the
/// component is implemented in TSX).
pub fn set() -> Registry {
    registry()
}

#[nsh_core::element::native_module("rayx_components_nodeeditor/native")]
fn native(_registry: &mut Registry) {}
