//! Standalone opt-in Notion/ClickUp-style block editor component for Tinto apps
//! (`tinto/components/blockeditor`).
//!
//! Apps add this crate explicitly via `nsh add` / `nsh.json` `"dependencies"` (or `Cargo.toml`
//! for mixed-Rust apps) to import `BlockEditor` without pulling `rich-editor` or icon-set
//! dependencies into core `tinto`.

pub mod block_editor;
pub mod controller;
pub mod icons;
pub mod parts;
pub mod schema;
pub mod theme;

use nsh_core::element::Registry;

/// The module specifier apps import `BlockEditor` from:
/// `import { BlockEditor } from "tinto/components/blockeditor"`.
pub const SPECIFIER: &str = "tinto/components/blockeditor";

/// The `tinto/components/blockeditor` UI set.
pub fn set() -> Registry {
    registry()
}

/// Commonly used types and builders for embedding [`BlockEditor`](crate::block_editor::BlockEditor)
/// in Rust or TypeScript apps.
pub mod prelude {
    pub use crate::block_editor::{
        BlockEditor, BlockEditorApi, BlockEditorEvent, BlockEditorProps, block_editor,
    };
    pub use crate::schema::blocks::MentionItem;
    pub use crate::theme::{
        BlockEditorLook, BlockEditorLookProvider, CompiledBlockEditorLookProvider,
        DefaultBlockEditorLookProvider, module_tokens, use_block_editor_look,
    };
}

#[nsh_core::element::native_module("tinto/components/blockeditor")]
fn native(registry: &mut Registry) {
    registry
        .module_tokens(theme::module_tokens())
        .register::<block_editor::BlockEditor>();
}
