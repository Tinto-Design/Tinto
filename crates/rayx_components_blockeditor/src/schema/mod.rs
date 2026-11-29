//! BlockEditor ProseMirror schema, Tiptap extensions, session factory, and JSON/Markdown
//! serialization.

pub mod blocks;
pub mod plugins;
pub mod positions;

use std::sync::Arc;

use nsh_base::rich_editor::{
    commands::CommandRegistry,
    extensions::{
        Extension, ExtensionError, ExtensionManager, kit,
        suggestion::{self, SuggestionOptions, SuggestionTrigger},
    },
    formats::{DocFormat, MarkdownFormat},
    model::{AttrSpec, AttrType, DomOutputSpec, NodeSpec, ParseRule},
    state::{EditorState, EditorStateConfig, Plugin},
    view::{EditorSession, NodeViews},
};
use serde_json::{Value, json};

use crate::schema::plugins::{
    LinkEditCallback, block_keys_plugin, block_range_plugin, code_pads_plugin,
};
use crate::theme::{MENTION_DECORATION_CLASS, SLASH_DECORATION_CLASS};

/// Suggestion plugin key for `/` block insertion commands.
pub const SLASH_PLUGIN_KEY: &str = "slash";
/// Suggestion plugin key for `@` inline mentions.
pub const MENTION_PLUGIN_KEY: &str = "mention";

/// Callout container node (`callout`): tinted block container for notes/tips.
pub fn callout_extension() -> Extension {
    Extension::node("callout", |_| {
        let mut spec = NodeSpec::default();
        spec.content = Some("block+".into());
        spec.group = Some("block".into());
        spec.defining = true;
        spec.parse_dom = vec![ParseRule::tag("div[data-callout]")];
        spec.to_dom = Some(
            DomOutputSpec::tag("div")
                .attr("data-callout", "")
                .child(DomOutputSpec::Hole),
        );
        spec
    })
}

/// Multi-column row container (`columns`, holding `column+`, up to 12 columns enforced by commands).
pub fn columns_extension() -> Extension {
    Extension::node("columns", |_| {
        let mut spec = NodeSpec::default();
        spec.content = Some("column+".into());
        spec.group = Some("block".into());
        spec.defining = true;
        spec.isolating = true;
        spec.parse_dom = vec![ParseRule::tag("div[data-columns]")];
        spec.to_dom = Some(
            DomOutputSpec::tag("div")
                .attr("data-columns", "")
                .child(DomOutputSpec::Hole),
        );
        spec
    })
}

/// One column cell (`column`) inside a [`columns_extension`] row, with integer `width` weight
/// (`default: 50`, quantized `8..=100`).
pub fn column_extension() -> Extension {
    Extension::node("column", |_| {
        let mut width_attr = AttrSpec::default();
        width_attr.default = Some(Value::from(50));
        width_attr.validate = Some(AttrType::Number);

        let mut spec = NodeSpec::default();
        spec.content = Some("block+".into());
        spec.defining = true;
        spec.isolating = true;
        spec.attrs = vec![("width".into(), width_attr)];
        spec.parse_dom = vec![ParseRule::tag("div[data-column]")];
        spec.to_dom = Some(
            DomOutputSpec::tag("div")
                .attr("data-column", "")
                .attr_of("data-width", "width")
                .child(DomOutputSpec::Hole),
        );
        spec
    })
}

/// Collapsible toggle container (`toggle` holding `toggleTitle toggleBody`).
pub fn toggle_extension() -> Extension {
    Extension::node("toggle", |_| {
        let mut spec = NodeSpec::default();
        spec.content = Some("toggleTitle toggleBody".into());
        spec.group = Some("block".into());
        spec.defining = true;
        spec.parse_dom = vec![ParseRule::tag("div[data-toggle]")];
        spec.to_dom = Some(
            DomOutputSpec::tag("div")
                .attr("data-toggle", "")
                .child(DomOutputSpec::Hole),
        );
        spec
    })
}

/// Summary line of a [`toggle_extension`].
pub fn toggle_title_extension() -> Extension {
    Extension::node("toggleTitle", |_| {
        let mut spec = NodeSpec::default();
        spec.content = Some("inline*".into());
        spec.defining = true;
        spec.parse_dom = vec![ParseRule::tag("div[data-toggle-title]")];
        spec.to_dom = Some(
            DomOutputSpec::tag("div")
                .attr("data-toggle-title", "")
                .child(DomOutputSpec::Hole),
        );
        spec
    })
}

/// Collapsible body of a [`toggle_extension`], carrying `open: bool` (default `true`).
pub fn toggle_body_extension() -> Extension {
    Extension::node("toggleBody", |_| {
        let mut open_attr = AttrSpec::default();
        open_attr.default = Some(Value::Bool(true));
        open_attr.validate = Some(AttrType::Boolean);

        let mut spec = NodeSpec::default();
        spec.content = Some("block+".into());
        spec.defining = true;
        spec.attrs = vec![("open".into(), open_attr)];
        spec.parse_dom = vec![ParseRule::tag("div[data-toggle-body]")];
        spec.to_dom = Some(
            DomOutputSpec::tag("div")
                .attr("data-toggle-body", "")
                .attr_of("data-open", "open")
                .child(DomOutputSpec::Hole),
        );
        spec
    })
}

/// Inline `@mention` atom node (`mention`, via `nsh_base::rich_editor::extensions::suggestion::mention_node`).
pub fn mention_extension() -> Extension {
    let (name, spec) = suggestion::mention_node("mention", "@");
    Extension::node(name, move |_| spec.clone())
}

/// High-priority `/` slash command suggestion extension (`priority = 1000`).
pub fn slash_command_extension() -> Extension {
    Extension::new("slashCommand")
        .with_priority(1000)
        .add_plugins(|_| {
            let mut trigger = SuggestionTrigger::default();
            trigger.char = "/".into();

            let mut options = SuggestionOptions::default();
            options.key = SLASH_PLUGIN_KEY.into();
            options.trigger = trigger;
            options.decoration_class = Some(SLASH_DECORATION_CLASS.into());
            options.capture_keys = vec![
                "ArrowUp".into(),
                "ArrowDown".into(),
                "Enter".into(),
                "Tab".into(),
            ];
            vec![suggestion::suggestion(options)]
        })
}

/// High-priority `@` mention suggestion extension (`priority = 990`).
pub fn mention_trigger_extension() -> Extension {
    Extension::new("mentionTrigger")
        .with_priority(990)
        .add_plugins(|_| {
            let mut trigger = SuggestionTrigger::default();
            trigger.char = "@".into();

            let mut options = SuggestionOptions::default();
            options.key = MENTION_PLUGIN_KEY.into();
            options.trigger = trigger;
            options.decoration_class = Some(MENTION_DECORATION_CLASS.into());
            options.capture_keys = vec![
                "ArrowUp".into(),
                "ArrowDown".into(),
                "Enter".into(),
                "Tab".into(),
            ];
            vec![suggestion::suggestion(options)]
        })
}

/// High-priority block-range selection & inline code padding extension (`priority = 950`).
pub fn block_range_extension() -> Extension {
    Extension::new("blockRange")
        .with_priority(950)
        .add_plugins(|_| vec![block_range_plugin(), code_pads_plugin()])
}

/// High-priority single-block keyboard shortcut extension (`priority = 900`).
pub fn block_keys_extension(on_link_edit: Option<LinkEditCallback>) -> Extension {
    Extension::new("blockKeys")
        .with_priority(900)
        .add_plugins(move |_| vec![block_keys_plugin(on_link_edit.clone())])
}

/// Builds the full resolved [`ExtensionManager`] for `BlockEditor`.
pub fn build_extension_manager(
    on_link_edit: Option<LinkEditCallback>,
) -> Result<ExtensionManager, ExtensionError> {
    let starter = kit::starter_kit().configure(json!({
        "heading": { "levels": [1, 2, 3, 4] }
    }));

    ExtensionManager::with_core(vec![
        starter,
        kit::table_kit(),
        callout_extension(),
        columns_extension(),
        column_extension(),
        toggle_extension(),
        toggle_title_extension(),
        toggle_body_extension(),
        mention_extension(),
        slash_command_extension(),
        mention_trigger_extension(),
        block_range_extension(),
        block_keys_extension(on_link_edit),
    ])
}

/// Result of [`create_session`]: the live [`EditorSession`] together with its resolved
/// [`CommandRegistry`] and plugin list.
#[derive(Clone)]
pub struct CreatedSession {
    pub session: EditorSession,
    pub commands: Arc<CommandRegistry>,
    pub plugins: Vec<Plugin>,
}

/// Creates a live [`EditorSession`] configured with the full `BlockEditor` schema and plugins.
///
/// ProseMirror JSON (`initial_doc`) is the primary lossless format. When `initial_doc` is `None`
/// and `initial_markdown` is `Some`, the Markdown string is parsed via [`MarkdownFormat`].
pub fn create_session(
    initial_doc: Option<Value>,
    initial_markdown: Option<&str>,
    on_link_edit: Option<LinkEditCallback>,
) -> Result<CreatedSession, String> {
    let manager = build_extension_manager(on_link_edit).map_err(|e| e.to_string())?;
    let schema = manager.schema().clone();
    let plugins = manager.plugins();
    let commands = manager.commands().clone();

    let mut config = EditorStateConfig::new(schema.clone()).plugins(plugins.clone());
    if let Some(doc_json) = initial_doc {
        let doc = schema
            .node_from_json(&doc_json)
            .map_err(|e| e.to_string())?;
        config = config.doc(doc);
    } else if let Some(md) = initial_markdown {
        let doc = MarkdownFormat::default()
            .parse(&schema, md)
            .map_err(|e| e.to_string())?;
        config = config.doc(doc);
    }

    let state = EditorState::create(config).map_err(|e| e.to_string())?;
    let session = EditorSession::new(state, NodeViews::new());
    Ok(CreatedSession {
        session,
        commands,
        plugins,
    })
}

/// Serializes the session's current document as lossless ProseMirror JSON.
pub fn doc_to_json(session: &EditorSession) -> Value {
    session.state().doc().to_json()
}

/// Serializes the session's current document as GitHub-Flavored Markdown.
pub fn doc_to_markdown(session: &EditorSession) -> String {
    MarkdownFormat::default()
        .serialize(session.state().doc())
        .unwrap_or_default()
}

/// Replaces the session's document from ProseMirror JSON while preserving all installed plugins.
pub fn set_doc_json(session: &EditorSession, doc: Value) -> Result<(), String> {
    let current = session.state();
    let schema = current.schema().clone();
    let node = schema.node_from_json(&doc).map_err(|e| e.to_string())?;
    node.check().map_err(|e| e.to_string())?;
    let next = EditorState::create(
        EditorStateConfig::new(schema)
            .doc(node)
            .plugins(current.plugins().to_vec()),
    )
    .map_err(|e| e.to_string())?;
    session.update_state(next);
    Ok(())
}

/// Replaces the session's document by parsing `markdown` via [`MarkdownFormat`].
pub fn set_doc_markdown(session: &EditorSession, markdown: &str) -> Result<(), String> {
    let current = session.state();
    let schema = current.schema().clone();
    let node = MarkdownFormat::default()
        .parse(&schema, markdown)
        .map_err(|e| e.to_string())?;
    let next = EditorState::create(
        EditorStateConfig::new(schema)
            .doc(node)
            .plugins(current.plugins().to_vec()),
    )
    .map_err(|e| e.to_string())?;
    session.update_state(next);
    Ok(())
}
