//! [`BlockEditor`]: standalone Notion/ClickUp-style native Rust block editor component for RayX
//! apps (`rayx/components/blockeditor`).

use std::collections::BTreeMap;

use nsh_base::rich_editor::view::{
    RichEditorChange, RichEditorEvent, RichEditorPastedFiles, RichEditorSelection, rich_editor,
};
use nsh_core::element::{is_desktop, window};
use nsh_core::prelude::*;
use serde_json::Value;

use crate::controller::{BlockEditorController, LinkMode};
use crate::parts::{
    BlockEditorContext, block_ghost, block_handle, block_menu, column_chrome, column_menu,
    format_bar, link_bubble, mention_menu, slash_menu, toggle_chevrons, touch_action_bar,
};
use crate::schema::blocks::MentionItem;
use crate::theme::{BlockEditorLook, rich_editor_classes, rich_editor_styles};

const DEFAULT_PLACEHOLDER: &str = "Type '/' for blocks";

/// The props of [`BlockEditor`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct BlockEditorProps {
    /// Initial document as lossless ProseMirror JSON (preserves callouts, columns and widths,
    /// toggles, mentions, images, and tables). Takes precedence over `defaultMarkdown`.
    pub default_content: Prop<Option<Value>>,
    /// Initial document as GitHub-Flavored Markdown, parsed into a ProseMirror document on mount
    /// when `defaultContent` is omitted.
    pub default_markdown: Prop<Option<SharedString>>,
    /// Whether the user can edit the document (default `true`). Read-only editors still allow
    /// text selection, copying, and expanding or collapsing toggles.
    #[prop(default = true)]
    pub editable: Prop<bool>,
    /// Placeholder text shown in empty paragraphs (default `"Type '/' for blocks"`).
    pub placeholder: Prop<Option<SharedString>>,
    /// Candidate items displayed in the `@` mention suggestion popup.
    #[prop(default)]
    pub mention_items: Prop<Vec<MentionItem>>,
    /// Accessible label announced by assistive technologies for the document editing surface.
    pub accessibility_label: Prop<Option<SharedString>>,
}

/// The events emitted by [`BlockEditor`].
#[derive(Debug, Clone, PartialEq, Event)]
#[non_exhaustive]
pub enum BlockEditorEvent {
    /// The document changed. Read the latest ProseMirror JSON or Markdown on demand via the
    /// component ref (`getJson()` / `getMarkdown()`).
    Change {
        /// Monotonic editor state revision after the applied transaction.
        revision: u64,
    },
    /// The text or node selection changed.
    SelectionChange {
        /// Start document position of the selection.
        from: u32,
        /// End document position of the selection.
        to: u32,
        /// Whether the selection is collapsed (a caret with no selected range).
        empty: bool,
    },
    /// The editor took keyboard focus.
    Focus,
    /// The editor lost keyboard focus.
    Blur,
    /// Local file URIs were pasted or dropped into the editor so the host application can store
    /// and insert them.
    ImageDrop {
        /// Local file URIs pasted or dropped by the user.
        uris: Vec<SharedString>,
    },
}

/// Imperative methods exposed on a [`BlockEditor`] ref (both in Rust and TypeScript).
pub struct BlockEditorApi {
    ctrl: Option<BlockEditorController>,
}

#[methods]
impl BlockEditorApi {
    /// Serializes the current document as lossless ProseMirror JSON.
    pub fn get_json(&self) -> Value {
        self.ctrl
            .as_ref()
            .map_or(Value::Null, BlockEditorController::get_json)
    }

    /// Replaces the current document from ProseMirror JSON. Returns an error if `doc` does not
    /// conform to the block editor schema.
    pub fn set_json(&self, doc: Value) -> Result<(), String> {
        match &self.ctrl {
            Some(ctrl) => ctrl.set_json(doc),
            None => Err("block editor controller is unavailable".to_owned()),
        }
    }

    /// Exports the current document as GitHub-Flavored Markdown.
    pub fn get_markdown(&self) -> String {
        self.ctrl
            .as_ref()
            .map_or_else(String::new, BlockEditorController::get_markdown)
    }

    /// Replaces the current document by parsing GitHub-Flavored Markdown.
    pub fn set_markdown(&self, markdown: String) -> Result<(), String> {
        match &self.ctrl {
            Some(ctrl) => ctrl.set_markdown(&markdown),
            None => Err("block editor controller is unavailable".to_owned()),
        }
    }

    /// Returns the plain text content of the entire document.
    pub fn get_text(&self) -> String {
        self.ctrl
            .as_ref()
            .map_or_else(String::new, BlockEditorController::get_text)
    }

    /// Requests keyboard focus on the editor surface.
    pub fn focus(&self) {
        if let Some(ctrl) = &self.ctrl {
            ctrl.focus();
        }
    }

    /// Releases keyboard focus from the editor surface.
    pub fn blur(&self) {
        if let Some(ctrl) = &self.ctrl {
            ctrl.blur();
        }
    }

    /// Undoes the last history step. Returns `true` if a step was undone.
    pub fn undo(&self) -> bool {
        self.ctrl.as_ref().is_some_and(BlockEditorController::undo)
    }

    /// Redoes the last undone history step. Returns `true` if a step was redone.
    pub fn redo(&self) -> bool {
        self.ctrl.as_ref().is_some_and(BlockEditorController::redo)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveBubble {
    None,
    Slash,
    Mention,
    Link,
    Format,
}

/// Notion/ClickUp-style native block editor for RayX apps, built on `nsh/base`'s ProseMirror +
/// Tiptap kernel and styled exclusively through RayX semantic theme roles.
///
/// Supports ProseMirror JSON (lossless primary format) and GitHub-Flavored Markdown import/export,
/// `/` slash block commands (including H1–H4, lists, code, divider, callout, toggle, table,
/// image, and 2–12 column layouts), `@` mentions, floating formatting & semantic text-color bar,
/// link bubble, drag-and-drop block handles with list nesting, ClickUp-style column resize
/// dividers and drag-to-reorder column menus, and a mobile touch action bar.
#[component(methods = BlockEditorApi)]
pub fn BlockEditor(props: BlockEditorProps, cx: Scope<BlockEditorEvent>) -> impl IntoElement {
    let look = computed(BlockEditorLook::current);
    let pointer = is_desktop();

    let initial_doc = props.default_content.get_untracked();
    let initial_md = props.default_markdown.get_untracked();
    let initial_mentions = props.mention_items.get_untracked();

    let ctrl =
        match BlockEditorController::new(initial_doc, initial_md.as_deref(), initial_mentions) {
            Ok(ctrl) => ctrl,
            Err(err) => {
                cx.methods(BlockEditorApi { ctrl: None });
                return view()
                    .test_id("block-editor-error")
                    .p(move || px(look.with(|l| l.inset4)))
                    .rounded(move || px(look.with(|l| l.radius_large)))
                    .border(move || px(look.with(|l| l.border_width_outline)))
                    .border_color(move || look.with(|l| l.text_danger))
                    .bg(move || look.with(|l| l.danger_bg_translucent))
                    .child(
                        text(err)
                            .typography(move || look.with(|l| l.text_regular.clone()))
                            .text_color(move || look.with(|l| l.text_danger)),
                    )
                    .into_element();
            }
        };

    cx.methods(BlockEditorApi {
        ctrl: Some(ctrl.clone()),
    });

    // Keep controller mention items synchronized with reactive `mentionItems` prop.
    {
        let ctrl = ctrl.clone();
        let mention_prop = props.mention_items;
        effect(move || {
            ctrl.set_mention_items(mention_prop.get());
        });
    }

    // Keep controller window width synchronized for slash menu right-edge clamping.
    {
        let ctrl = ctrl.clone();
        effect(move || {
            ctrl.set_window_width(window().width.0);
        });
    }

    // Mirror editable prop into a shared signal for modular UI parts in `BlockEditorContext`.
    let editable_sig = signal(props.editable.get_untracked());
    {
        let editable_prop = props.editable;
        effect(move || {
            editable_sig.set(editable_prop.get());
        });
    }

    provide_context(BlockEditorContext {
        ctrl: ctrl.clone(),
        look,
        editable: editable_sig,
    });

    let active_bubble = computed({
        let ctrl = ctrl.clone();
        move || {
            if !editable_sig.get() {
                ActiveBubble::None
            } else if ctrl.slash.open.get() {
                ActiveBubble::Slash
            } else if ctrl.mention.open.get() {
                ActiveBubble::Mention
            } else if ctrl.link_mode() != LinkMode::Closed {
                ActiveBubble::Link
            } else if ctrl.selected() {
                ActiveBubble::Format
            } else {
                ActiveBubble::None
            }
        }
    });

    let bubble_slot = view()
        .pointer_events(PointerEvents::BoxNone)
        .child(when(
            move || active_bubble.get() == ActiveBubble::Slash,
            slash_menu,
        ))
        .child(when(
            move || active_bubble.get() == ActiveBubble::Mention,
            mention_menu,
        ))
        .child(when(
            move || active_bubble.get() == ActiveBubble::Link,
            link_bubble,
        ))
        .child(when(
            move || active_bubble.get() == ActiveBubble::Format,
            format_bar,
        ));

    let content_slot = view()
        .pointer_events(PointerEvents::BoxNone)
        .child(toggle_chevrons())
        .child(block_handle())
        .child(column_chrome());

    let placeholders_prop = props.placeholder;
    let a11y_label = props.accessibility_label;

    let ctrl_change = ctrl.clone();
    let ctrl_size = ctrl.clone();
    let ctrl_move = ctrl.clone();

    let editor_el = rich_editor()
        .test_id("block-document")
        .editor(ctrl.session())
        .editable(props.editable)
        .accessibility_label(move || {
            a11y_label
                .get()
                .or_else(|| Some(SharedString::new_static("Document")))
        })
        .placeholders(move || {
            let mut map = BTreeMap::new();
            let para = placeholders_prop
                .get()
                .map(|s| s.to_string())
                .unwrap_or_else(|| DEFAULT_PLACEHOLDER.to_owned());
            map.insert("paragraph".to_owned(), para);
            map.insert("heading".to_owned(), "Heading".to_owned());
            Some(map)
        })
        .classes(rich_editor_classes(pointer))
        .styles(rich_editor_styles())
        .bubble_menu(bubble_slot)
        .bubble_menu_placement(move || match active_bubble.get() {
            ActiveBubble::Slash | ActiveBubble::Mention => Placement::Bottom,
            _ => Placement::Top,
        })
        .bubble_menu_offset(px(6.0))
        .content_layer(content_slot)
        .on_change(move |change: &RichEditorChange| {
            ctrl_change.refresh_overlays();
            cx.emit(BlockEditorEvent::Change {
                revision: change.revision,
            });
        })
        .on_selection_change(move |sel: &RichEditorSelection| {
            cx.emit(BlockEditorEvent::SelectionChange {
                from: sel.from,
                to: sel.to,
                empty: sel.empty,
            });
        })
        .on_focus(move || cx.emit(BlockEditorEvent::Focus))
        .on_blur(move || cx.emit(BlockEditorEvent::Blur))
        .on_paste_files(move |paste: &RichEditorPastedFiles| {
            if !paste.uris.is_empty() {
                let uris = paste
                    .uris
                    .iter()
                    .map(|u| SharedString::from(u.clone()))
                    .collect();
                cx.emit(BlockEditorEvent::ImageDrop { uris });
            }
        })
        .on_content_size_change(move |_: &RichEditorEvent| {
            ctrl_size.refresh_overlays();
        })
        .flex_1();

    let mut container = view()
        .test_id("block-editor")
        .flex_1()
        .min_h(px(240.0))
        .rounded(move || px(look.with(|l| l.radius_large)))
        .border(move || px(look.with(|l| l.border_width_outline)))
        .border_color(move || look.with(|l| l.border_muted))
        .bg(move || look.with(|l| l.surface_panel))
        .overflow_hidden();

    if pointer {
        container = container.on_mouse_move(move |e: &MouseEvent| {
            if editable_sig.get_untracked() {
                ctrl_move.on_pointer_move(e.page_position);
            }
        });
    }

    container
        .child(editor_el)
        .child(touch_action_bar())
        .child(block_ghost())
        .child(block_menu())
        .child(column_menu())
        .into_element()
}
