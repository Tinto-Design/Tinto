//! Standalone opt-in Notion/ClickUp-style block editor component for RayX apps
//! (`rayx/components/blockeditor`).
//!
//! Apps add this crate explicitly via `nsh add` / `nsh.json` `"dependencies"` (or `Cargo.toml`
//! for mixed-Rust apps) to import `BlockEditor` without pulling `rich-editor` or icon-set
//! dependencies into core `rayx`.

pub mod controller;
pub mod icons;
pub mod schema;
pub mod theme;

use nsh_core::element::Registry;

/// The module specifier apps import `BlockEditor` from:
/// `import { BlockEditor } from "rayx/components/blockeditor"`.
pub const SPECIFIER: &str = "rayx/components/blockeditor";

/// The `rayx/components/blockeditor` UI set.
pub fn set() -> Registry {
    registry()
}

#[nsh_core::element::native_module("rayx/components/blockeditor")]
fn native(registry: &mut Registry) {
    let _ = registry;
}
