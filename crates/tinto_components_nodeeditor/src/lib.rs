//! Standalone opt-in visual node graph editor component for Tinto apps
//! (`tinto_components_nodeeditor`).
//!
//! Apps add this package via `nsh.json` `"dependencies"` (or `Cargo.toml` for
//! mixed-Rust apps) to import `NodeEditor` and its graph helpers from
//! `"tinto_components_nodeeditor"`.

use std::sync::{Arc, LazyLock};

use nsh_core::color::{Hsla, rgb};
use nsh_core::element::{
    ComponentLookSchema, LookFieldSchema, LookFieldType, Registry, use_look_provider,
};

/// The TSX module specifier apps import `NodeEditor` from:
/// `import { NodeEditor } from "tinto_components_nodeeditor"`.
pub const SPECIFIER: &str = "tinto_components_nodeeditor";

/// The look schema library specifier for `NodeEditor`.
pub const LOOK_LIBRARY: &str = "tinto/components/nodeeditor";

/// The Rust native module specifier reserved for future native acceleration.
pub const NATIVE_SPECIFIER: &str = "tinto_components_nodeeditor/native";

/// Concrete visual values for `NodeEditor`.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeEditorLook {
    pub canvas_bg: Hsla,
    pub node_bg: Hsla,
    pub node_header_bg: Hsla,
    pub node_border: Hsla,
    pub node_border_selected: Hsla,
    pub wire_color: Hsla,
    pub wire_selected_color: Hsla,
    pub port_bg: Hsla,
    pub port_border: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub radius: f32,
    pub border_width: f32,
}

impl Default for NodeEditorLook {
    fn default() -> Self {
        Self {
            canvas_bg: rgb(0x14171d).into(),
            node_bg: rgb(0x1c2028).into(),
            node_header_bg: rgb(0x242934).into(),
            node_border: rgb(0x3a4150).into(),
            node_border_selected: rgb(0x3b82f6).into(),
            wire_color: rgb(0x9ca3af).into(),
            wire_selected_color: rgb(0x3b82f6).into(),
            port_bg: rgb(0x2b313d).into(),
            port_border: rgb(0x4b5563).into(),
            text: rgb(0xf3f4f6).into(),
            text_muted: rgb(0xa3acb9).into(),
            radius: 6.0,
            border_width: 1.0,
        }
    }
}

/// Provider trait supplying [`NodeEditorLook`].
pub trait NodeEditorLookProvider: Send + Sync + 'static {
    /// Returns the active [`NodeEditorLook`].
    fn node_editor(&self) -> NodeEditorLook {
        NodeEditorLook::default()
    }
}

/// Default provider returning clean neutral [`NodeEditorLook`] values.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultNodeEditorLookProvider;

impl NodeEditorLookProvider for DefaultNodeEditorLookProvider {}

static DEFAULT_PROVIDER: LazyLock<Arc<dyn NodeEditorLookProvider>> =
    LazyLock::new(|| Arc::new(DefaultNodeEditorLookProvider));

/// Reads the active [`NodeEditorLookProvider`] from NSH's look provider chain, falling back to
/// [`DefaultNodeEditorLookProvider`].
pub fn use_node_editor_look() -> Arc<dyn NodeEditorLookProvider> {
    use_look_provider::<dyn NodeEditorLookProvider>()
        .unwrap_or_else(|| Arc::clone(&DEFAULT_PROVIDER))
}

/// Reads the current [`NodeEditorLook`].
pub fn node_editor_look() -> NodeEditorLook {
    use_node_editor_look().node_editor()
}

/// Machine-readable look schema for `tinto/components/nodeeditor::NodeEditor`.
pub fn look_schemas() -> Vec<ComponentLookSchema> {
    use LookFieldType::*;
    let f = |name: &str, ty: LookFieldType| LookFieldSchema::new(name, ty);
    vec![ComponentLookSchema::new(
        LOOK_LIBRARY,
        "NodeEditor",
        Vec::new(),
        vec![
            f("canvasBg", Color),
            f("nodeBg", Color),
            f("nodeHeaderBg", Color),
            f("nodeBorder", Color),
            f("nodeBorderSelected", Color),
            f("wireColor", Color),
            f("wireSelectedColor", Color),
            f("portBg", Color),
            f("portBorder", Color),
            f("text", Color),
            f("textMuted", Color),
            f("radius", Number),
            f("borderWidth", Number),
        ],
    )]
}

/// The `tinto_components_nodeeditor` native UI set (registers `NodeEditor` look schema).
pub fn set() -> Registry {
    registry()
}

#[nsh_core::element::native_module("tinto_components_nodeeditor/native")]
fn native(registry: &mut Registry) {
    registry.look_schemas(look_schemas());
}
