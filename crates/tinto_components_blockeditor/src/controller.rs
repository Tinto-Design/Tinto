//! [`BlockEditorController`]: reactive state and typed command facade over [`EditorSession`].
//!
//! All Wave 2 UI sub-components (`parts/*.rs` and `block_editor.rs`) read reactive signals from
//! [`BlockEditorController`] and invoke its typed command methods — zero raw ProseMirror
//! manipulation belongs inside UI components.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use nsh_base::rich_editor::{
    commands::{CommandRegistry, chain, lift_list_item, sink_list_item, tiptap, wrap_in},
    extensions::{
        history::{self, redo, undo, undo_depth},
        link as link_ext,
        suggestion::{self, suggestion_state},
    },
    model::{Attrs, Fragment},
    state::{Selection, TextSelection},
    view::EditorSession,
};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::schema::blocks::{
    BlockDescriptor, BlockKind, MarkKind, MentionItem, TextColorKind, TouchActionKind,
    block_descriptor, filter_blocks, filter_mentions,
};
use crate::schema::plugins::{delete_block_tr, duplicate_block_tr, move_block_tr};
use crate::schema::positions::{
    block_end, blocks_around, caret_into, collect_columns_rows, collect_toggles, columns_info,
    find_columns_around, handle_target, is_list_item_type, is_list_type, join_adjacent_lists,
    plain_text, redistribute_columns_evenly, snap_column_split,
};
use crate::schema::{
    MENTION_PLUGIN_KEY, SLASH_PLUGIN_KEY, create_session, doc_to_json, doc_to_markdown,
    set_doc_json, set_doc_markdown,
};

/// Horizontal drag distance (in points) required to indent or outdent a dropped list item.
const DRAG_INDENT_THRESHOLD: f32 = 32.0;
/// Total width of the desktop slash menu + preview pane for caret alignment clamping.
const SLASH_POPUP_TOTAL_WIDTH: f32 = 508.0;

// --- Reactive sub-states & overlay models ------------------------------------

/// Reactive signals for the `/` slash block insertion popup.
#[derive(Clone, Copy)]
pub struct SlashState {
    pub open: Signal<bool>,
    pub query: Signal<String>,
    pub index: Signal<usize>,
    pub shift: Signal<f32>,
}

/// Reactive signals for the `@` inline mention popup.
#[derive(Clone, Copy)]
pub struct MentionState {
    pub open: Signal<bool>,
    pub query: Signal<String>,
    pub index: Signal<usize>,
}

/// Display mode of the floating link bubble.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkMode {
    Closed,
    Link,
    Edit,
}

/// Reactive signals for the floating link bubble & URL editor.
#[derive(Clone, Copy)]
pub struct LinkState {
    pub editing: Signal<bool>,
    pub draft: Signal<String>,
}

/// Content-coordinate target for the hovered block handle (`+` & drag grip) and block menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockHandleTarget {
    pub start: usize,
    pub top: usize,
    pub column: Option<usize>,
    pub x: f32,
    pub y: f32,
    pub left: f32,
    pub width: f32,
}

/// Floating ghost preview following the pointer while dragging a block.
#[derive(Debug, Clone, PartialEq)]
pub struct DragGhostState {
    pub x: f32,
    pub y: f32,
    pub text: String,
    /// `-1` for outdent, `0` for normal drop, `1` for indent.
    pub nest: i8,
    pub is_list_item: bool,
}

/// Content-coordinate target for a ClickUp-style per-column hover grip and column menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnHandleTarget {
    pub columns_pos: usize,
    pub col_index: usize,
    pub col_count: usize,
    pub col_pos: usize,
    pub width_pct: u32,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Content-coordinate geometry for a draggable vertical divider between two adjacent columns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnDivider {
    pub columns_pos: usize,
    pub left_index: usize,
    pub left_width_pct: u32,
    pub right_width_pct: u32,
    pub x: f32,
    pub y: f32,
    pub height: f32,
    pub row_width: f32,
}

/// Live drag state while resizing two adjacent columns via their shared divider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnResizeState {
    pub columns_pos: usize,
    pub left_index: usize,
    pub pair_total_pct: u32,
    pub start_left_pct: u32,
    pub current_left_pct: u32,
    pub current_right_pct: u32,
    pub start_page_x: f32,
    pub row_width: f32,
    pub divider_x: f32,
    pub y: f32,
    pub height: f32,
}

/// Live drag state while reordering a column horizontally inside its `columns` row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnDragState {
    pub columns_pos: usize,
    pub from_index: usize,
    pub target_index: usize,
    pub col_count: usize,
    pub page_x: f32,
    pub page_y: f32,
    pub drop_x: f32,
    pub y: f32,
    pub height: f32,
}

/// Content-coordinate overlay for one collapsible toggle chevron button.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToggleOverlay {
    pub pos: usize,
    pub body_pos: usize,
    pub open: bool,
    pub x: f32,
    pub y: f32,
}

// --- Async wake bridge -------------------------------------------------------

#[derive(Clone, Default)]
struct Wake(Arc<std::sync::Mutex<(bool, Option<std::task::Waker>)>>);

impl Wake {
    fn wake(&self) {
        let waker = {
            let mut inner = self.0.lock().unwrap_or_else(|e| e.into_inner());
            inner.0 = true;
            inner.1.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    async fn wait(&self) {
        std::future::poll_fn(|cx| {
            let mut inner = self.0.lock().unwrap_or_else(|e| e.into_inner());
            if std::mem::take(&mut inner.0) {
                std::task::Poll::Ready(())
            } else {
                inner.1 = Some(cx.waker().clone());
                std::task::Poll::Pending
            }
        })
        .await;
    }
}

// --- Controller --------------------------------------------------------------

struct InternalState {
    session: EditorSession,
    commands: Arc<CommandRegistry>,
    pending_link_edit: Arc<AtomicBool>,
    wake: Wake,
    slash_key_seen: Cell<u64>,
    mention_key_seen: Cell<u64>,
    last_doc_rev: Cell<u64>,
    last_undo_depth: Cell<usize>,
    joining_lists: Cell<bool>,
    drag_start_x: Cell<f32>,
    last_pointer: Cell<(f32, f32)>,
    window_width: Cell<f32>,
    last_doc_ptr: RefCell<nsh_base::rich_editor::model::Node>,
}

/// Central controller for a [`BlockEditor`](crate) instance.
///
/// Cheaply `Clone` (wraps `Rc` + `Copy` signals). Owns the [`EditorSession`] and exposes every
/// reactive signal and typed editing command needed by UI sub-components.
#[derive(Clone)]
pub struct BlockEditorController {
    inner: Rc<InternalState>,
    /// Monotonic revision bumped whenever document or selection changes.
    pub revision: Signal<u64>,
    /// Layout tick bumped after geometry changes to refresh overlay positions.
    overlay_tick: Signal<u64>,
    /// `/` slash menu signals.
    pub slash: SlashState,
    /// `@` mention menu signals.
    pub mention: MentionState,
    /// Available candidates for `@` mentions.
    pub mention_items: Signal<Vec<MentionItem>>,
    /// Hovered block handle target (`+` and drag grip).
    pub handle: Signal<Option<BlockHandleTarget>>,
    /// Open block context menu target.
    pub block_menu: Signal<Option<BlockHandleTarget>>,
    /// Whether a block drag is active.
    pub dragging: Signal<bool>,
    /// Drag preview ghost following the pointer.
    pub ghost: Signal<Option<DragGhostState>>,
    /// Hovered column handle box target.
    pub column_hover: Signal<Option<ColumnHandleTarget>>,
    /// Open column menu target.
    pub column_menu: Signal<Option<ColumnHandleTarget>>,
    /// Active adjacent-column divider resize drag.
    pub column_resize: Signal<Option<ColumnResizeState>>,
    /// Active horizontal column reorder drag.
    pub column_drag: Signal<Option<ColumnDragState>>,
    /// Whether the floating text format bar should display.
    pub format_bar_open: Signal<bool>,
    /// Whether the floating format bar is currently showing the semantic text color picker.
    pub coloring: Signal<bool>,
    /// Floating link bubble signals.
    pub link: LinkState,
    /// Positioned toggle chevron overlays for all toggles in the document.
    pub toggles: Memo<Vec<ToggleOverlay>>,
    /// Positioned resize dividers between every adjacent column pair in the document.
    pub column_dividers: Memo<Vec<ColumnDivider>>,
}

impl BlockEditorController {
    /// Creates a live [`BlockEditorController`] connected to the current NSH reactive runtime
    /// and engine executor (subscribing to `EditorSession` and cleaning up on unmount).
    pub fn new(
        initial_doc: Option<Value>,
        initial_markdown: Option<&str>,
        mention_items: Vec<MentionItem>,
    ) -> Result<Self, String> {
        let ctrl = Self::build(initial_doc, initial_markdown, mention_items)?;
        ctrl.connect_runtime();
        Ok(ctrl)
    }

    /// Creates a [`BlockEditorController`] inside a bare reactive graph without spawning an
    /// engine background task (for synchronous headless unit tests; call [`Self::sync_now`]
    /// after direct session mutations).
    pub fn new_headless(
        initial_doc: Option<Value>,
        initial_markdown: Option<&str>,
        mention_items: Vec<MentionItem>,
    ) -> Result<Self, String> {
        Self::build(initial_doc, initial_markdown, mention_items)
    }

    fn build(
        initial_doc: Option<Value>,
        initial_markdown: Option<&str>,
        mention_items: Vec<MentionItem>,
    ) -> Result<Self, String> {
        let wake = Wake::default();
        let pending_link_edit = Arc::new(AtomicBool::new(false));

        let cb_flag = pending_link_edit.clone();
        let cb_wake = wake.clone();
        let on_link_edit = Arc::new(move || {
            cb_flag.store(true, Ordering::Relaxed);
            cb_wake.wake();
        });

        let created = create_session(initial_doc, initial_markdown, Some(on_link_edit))?;
        let state = created.session.state();
        let initial_rev = state.revision();
        let initial_undo = undo_depth(&state);
        let initial_doc_node = state.doc().clone();

        let revision = signal(initial_rev);
        let overlay_tick = signal(0u64);

        let slash = SlashState {
            open: signal(false),
            query: signal(String::new()),
            index: signal(0usize),
            shift: signal(0.0f32),
        };
        let mention = MentionState {
            open: signal(false),
            query: signal(String::new()),
            index: signal(0usize),
        };
        let link = LinkState {
            editing: signal(false),
            draft: signal(String::new()),
        };

        let toggle_session = created.session.clone();
        let toggles = computed(move || {
            revision.get();
            overlay_tick.get();
            let state = toggle_session.state();
            collect_toggles(state.doc())
                .into_iter()
                .filter_map(|t| {
                    let rect = toggle_session.node_rect(t.pos)?;
                    Some(ToggleOverlay {
                        pos: t.pos,
                        body_pos: t.body_pos,
                        open: t.open,
                        x: rect.origin.x.0,
                        y: rect.origin.y.0,
                    })
                })
                .collect()
        });

        let divider_session = created.session.clone();
        let column_dividers = computed(move || {
            revision.get();
            overlay_tick.get();
            let state = divider_session.state();
            let mut out = Vec::new();
            for row in collect_columns_rows(state.doc()) {
                let Some(row_rect) = divider_session.node_rect(row.pos) else {
                    continue;
                };
                for i in 0..row.columns.len().saturating_sub(1) {
                    let left = row.columns[i];
                    let right = row.columns[i + 1];
                    let (Some(left_rect), Some(right_rect)) = (
                        divider_session.node_rect(left.pos),
                        divider_session.node_rect(right.pos),
                    ) else {
                        continue;
                    };
                    let left_right_edge = left_rect.origin.x.0 + left_rect.size.width.0;
                    let mid_x = (left_right_edge + right_rect.origin.x.0) * 0.5;
                    out.push(ColumnDivider {
                        columns_pos: row.pos,
                        left_index: i,
                        left_width_pct: left.width,
                        right_width_pct: right.width,
                        x: mid_x,
                        y: row_rect.origin.y.0,
                        height: row_rect.size.height.0,
                        row_width: row_rect.size.width.0,
                    });
                }
            }
            out
        });

        let inner = Rc::new(InternalState {
            session: created.session,
            commands: created.commands,
            pending_link_edit,
            wake,
            slash_key_seen: Cell::new(0),
            mention_key_seen: Cell::new(0),
            last_doc_rev: Cell::new(initial_rev),
            last_undo_depth: Cell::new(initial_undo),
            joining_lists: Cell::new(false),
            drag_start_x: Cell::new(0.0),
            last_pointer: Cell::new((-1.0, -1.0)),
            window_width: Cell::new(1024.0),
            last_doc_ptr: RefCell::new(initial_doc_node),
        });

        Ok(Self {
            inner,
            revision,
            overlay_tick,
            slash,
            mention,
            mention_items: signal(mention_items),
            handle: signal(None),
            block_menu: signal(None),
            dragging: signal(false),
            ghost: signal(None),
            column_hover: signal(None),
            column_menu: signal(None),
            column_resize: signal(None),
            column_drag: signal(None),
            format_bar_open: signal(false),
            coloring: signal(false),
            link,
            toggles,
            column_dividers,
        })
    }

    fn connect_runtime(&self) {
        let notified = signal(0u64);
        let wake = self.inner.wake.clone();
        let changed = wake.clone();
        let sub_id = self
            .inner
            .session
            .subscribe(Arc::new(move |_| changed.wake()));

        spawn(async move {
            loop {
                wake.wait().await;
                notified.update(|n| *n += 1);
            }
        });

        let session = self.inner.session.clone();
        cleanup(move || {
            session.unsubscribe(sub_id);
        });

        let ctrl = self.clone();
        effect(move || {
            notified.get();
            untracked(|| ctrl.sync_now());
        });
    }

    /// Returns a cheap clone of the underlying [`EditorSession`].
    pub fn session(&self) -> EditorSession {
        self.inner.session.clone()
    }

    /// Triggers recomputation of geometry-dependent overlays (`toggles`, `column_dividers`).
    pub fn refresh_overlays(&self) {
        self.overlay_tick.update(|t| *t += 1);
    }

    /// Updates the cached viewport width used to clamp the `/` menu horizontal shift.
    pub fn set_window_width(&self, width: f32) {
        if width.is_finite() && width > 0.0 {
            self.inner.window_width.set(width);
        }
    }

    /// Replaces the available `@` mention candidate list.
    pub fn set_mention_items(&self, items: Vec<MentionItem>) {
        self.mention_items.set(items);
    }

    /// Synchronizes all reactive signals with the latest [`EditorSession`] state, handles
    /// suggestion key captures (`ArrowUp`/`ArrowDown`/`Enter`/`Tab`), opens link editing when
    /// triggered by `Mod-k`, and auto-joins adjacent lists on non-undo edits.
    pub fn sync_now(&self) {
        let state = self.inner.session.state();
        let rev = state.revision();
        let doc_changed = !self.inner.last_doc_ptr.borrow().ptr_eq(state.doc());

        if doc_changed {
            *self.inner.last_doc_ptr.borrow_mut() = state.doc().clone();
            let current_undo = undo_depth(&state);
            let prev_undo = self.inner.last_undo_depth.get();
            let undone = current_undo < prev_undo;
            self.inner.last_undo_depth.set(current_undo);

            if !undone && !self.inner.joining_lists.get() && !self.dragging.get_untracked() {
                self.inner.joining_lists.set(true);
                let joined = join_adjacent_lists(&self.inner.session);
                self.inner.joining_lists.set(false);
                if joined {
                    let after = self.inner.session.state();
                    *self.inner.last_doc_ptr.borrow_mut() = after.doc().clone();
                    self.inner.last_undo_depth.set(undo_depth(&after));
                }
            }

            if !self.dragging.get_untracked() {
                self.handle.set(None);
                self.block_menu.set(None);
                self.column_hover.set(None);
                self.column_menu.set(None);
            }
        }

        let state = self.inner.session.state();
        self.inner.last_doc_rev.set(state.revision());
        self.revision.set(state.revision());

        // Handle pending Mod-k link edit trigger from BlockKeysPlugin.
        if self.inner.pending_link_edit.swap(false, Ordering::Relaxed) {
            self.edit_link();
        }

        // Sync `/` slash suggestion state.
        self.sync_slash(&state);

        // Sync `@` mention suggestion state.
        self.sync_mention(&state);

        // Sync floating format bar visibility.
        let sel = state.selection();
        let has_range = !sel.empty() && (sel.as_text().is_some() || sel.json_id() == "all");
        if !has_range {
            self.coloring.set(false);
        }
        let in_code_block = self.inner.session.is_active(Some("codeBlock"), None);
        self.format_bar_open.set(has_range && !in_code_block);

        let _ = rev;
    }

    fn sync_slash(&self, state: &nsh_base::rich_editor::state::EditorState) {
        let Some(sug) = suggestion_state(state, SLASH_PLUGIN_KEY) else {
            return;
        };
        if sug.active {
            let q = sug.query.clone().unwrap_or_default();
            if !self.slash.open.get_untracked() {
                self.slash.open.set(true);
                self.slash.index.set(0);
                self.align_slash(sug.range.from);
            }
            if q != self.slash.query.get_untracked() {
                self.slash.query.set(q);
                self.slash.index.set(0);
            }
            if sug.key_count > self.inner.slash_key_seen.get() {
                self.inner.slash_key_seen.set(sug.key_count);
                let items = self.filtered_items();
                let n = items.len();
                match sug.last_key.as_deref() {
                    Some("ArrowDown") if n > 0 => {
                        self.slash
                            .index
                            .set((self.slash.index.get_untracked() + 1) % n);
                    }
                    Some("ArrowUp") if n > 0 => {
                        self.slash
                            .index
                            .set((self.slash.index.get_untracked() + n - 1) % n);
                    }
                    Some("Enter" | "Tab") if n > 0 => {
                        let idx = self.slash.index.get_untracked().min(n - 1);
                        let kind = items[idx].kind;
                        self.pick(kind);
                    }
                    _ => {}
                }
            }
        } else if self.slash.open.get_untracked() {
            self.slash.open.set(false);
            self.slash.query.set(String::new());
            self.slash.index.set(0);
            self.inner.slash_key_seen.set(0);
        }
    }

    fn align_slash(&self, from: usize) {
        let shift = self
            .inner
            .session
            .page_coords_at_pos(from)
            .map_or(0.0, |caret| {
                let half = SLASH_POPUP_TOTAL_WIDTH * 0.5;
                let max_shift = self.inner.window_width.get() - 12.0 - caret.origin.x.0 - half;
                max_shift.min(half).max(0.0)
            });
        self.slash.shift.set(shift);
    }

    fn sync_mention(&self, state: &nsh_base::rich_editor::state::EditorState) {
        let Some(sug) = suggestion_state(state, MENTION_PLUGIN_KEY) else {
            return;
        };
        if sug.active {
            let q = sug.query.clone().unwrap_or_default();
            if !self.mention.open.get_untracked() {
                self.mention.open.set(true);
                self.mention.index.set(0);
            }
            if q != self.mention.query.get_untracked() {
                self.mention.query.set(q);
                self.mention.index.set(0);
            }
            if sug.key_count > self.inner.mention_key_seen.get() {
                self.inner.mention_key_seen.set(sug.key_count);
                let items = self.filtered_mentions();
                let n = items.len();
                match sug.last_key.as_deref() {
                    Some("ArrowDown") if n > 0 => {
                        self.mention
                            .index
                            .set((self.mention.index.get_untracked() + 1) % n);
                    }
                    Some("ArrowUp") if n > 0 => {
                        self.mention
                            .index
                            .set((self.mention.index.get_untracked() + n - 1) % n);
                    }
                    Some("Enter" | "Tab") if n > 0 => {
                        let idx = self.mention.index.get_untracked().min(n - 1);
                        let item = items[idx].clone();
                        self.pick_mention(&item);
                    }
                    _ => {}
                }
            }
        } else if self.mention.open.get_untracked() {
            self.mention.open.set(false);
            self.mention.query.set(String::new());
            self.mention.index.set(0);
            self.inner.mention_key_seen.set(0);
        }
    }

    // --- Document serialization & lifecycle ----------------------------------

    /// Serializes the document as lossless ProseMirror JSON.
    pub fn get_json(&self) -> Value {
        doc_to_json(&self.inner.session)
    }

    /// Replaces the document from ProseMirror JSON.
    pub fn set_json(&self, doc: Value) -> Result<(), String> {
        set_doc_json(&self.inner.session, doc)?;
        self.sync_now();
        Ok(())
    }

    /// Exports the document as GitHub-Flavored Markdown.
    pub fn get_markdown(&self) -> String {
        doc_to_markdown(&self.inner.session)
    }

    /// Replaces the document by parsing GitHub-Flavored Markdown.
    pub fn set_markdown(&self, markdown: &str) -> Result<(), String> {
        set_doc_markdown(&self.inner.session, markdown)?;
        self.sync_now();
        Ok(())
    }

    /// Returns the plain text content of the entire document.
    pub fn get_text(&self) -> String {
        self.inner.session.state().doc().text_content()
    }

    /// Requests keyboard focus on the editor view.
    pub fn focus(&self) {
        self.inner.session.focus();
    }

    /// Releases keyboard focus from the editor view.
    pub fn blur(&self) {
        self.inner.session.blur();
    }

    /// Undoes the last history event.
    pub fn undo(&self) -> bool {
        let cmd = nsh_base::rich_editor::commands::command(undo);
        let ok = self.inner.session.run(&cmd);
        if ok {
            self.sync_now();
        }
        ok
    }

    /// Redoes the last undone history event.
    pub fn redo(&self) -> bool {
        let cmd = nsh_base::rich_editor::commands::command(redo);
        let ok = self.inner.session.run(&cmd);
        if ok {
            self.sync_now();
        }
        ok
    }

    /// Runs a registered Tiptap command by name and JSON arguments.
    fn run_named(&self, name: &str, args: Value) -> bool {
        let schema = self.inner.session.state().schema().clone();
        let Ok(cmd) = self.inner.commands.make(name, &args, &schema) else {
            return false;
        };
        let ok = self.inner.session.run(&cmd);
        if ok {
            self.sync_now();
        }
        ok
    }

    // --- Slash menu (`/`) ----------------------------------------------------

    /// Blocks matching the current `/` slash query (reactive when read in a binding).
    pub fn filtered_items(&self) -> Vec<&'static BlockDescriptor> {
        let q = self.slash.query.get();
        filter_blocks(&q)
    }

    /// Moves the highlighted slash menu index by `delta` (wrapping around).
    pub fn move_index(&self, delta: isize) {
        let n = self.filtered_items().len();
        if n == 0 {
            return;
        }
        let cur = self.slash.index.get_untracked() as isize;
        let next = (cur + delta).rem_euclid(n as isize) as usize;
        self.slash.index.set(next);
    }

    /// Updates the slash menu highlight when the pointer genuinely moves over a row.
    pub fn hover(&self, index: usize, page_pos: Point<Points>) {
        let (lx, ly) = self.inner.last_pointer.get();
        if (page_pos.x.0 - lx).abs() > f32::EPSILON || (page_pos.y.0 - ly).abs() > f32::EPSILON {
            self.inner.last_pointer.set((page_pos.x.0, page_pos.y.0));
            self.slash.index.set(index);
        }
    }

    /// Picks `kind` from the active `/` slash menu, removing `/<query>` and converting/inserting
    /// the chosen block.
    pub fn pick(&self, kind: BlockKind) -> bool {
        let state = self.inner.session.state();
        let Some(sug) = suggestion_state(&state, SLASH_PLUGIN_KEY) else {
            return false;
        };
        if !sug.active {
            return false;
        }
        let del = tiptap::delete_range(sug.range.from, sug.range.to);
        self.inner.session.run(&del);
        let ok = self.convert_block(kind);
        self.inner.session.focus();
        self.sync_now();
        ok
    }

    /// Converts the block around the caret into `kind` (lifting out of lists first for non-list
    /// blocks, matching Notion's behavior).
    pub fn convert_block(&self, kind: BlockKind) -> bool {
        let desc = block_descriptor(kind);
        if !desc.is_list {
            for _ in 0..4 {
                let item_name = if self.inner.session.is_active(Some("taskItem"), None) {
                    Some("taskItem")
                } else if self.inner.session.is_active(Some("listItem"), None) {
                    Some("listItem")
                } else {
                    None
                };
                let Some(item_name) = item_name else {
                    break;
                };
                let schema = self.inner.session.state().schema().clone();
                let Some(item_ty) = schema.node_type(item_name) else {
                    break;
                };
                if !self.inner.session.run(&lift_list_item(item_ty)) {
                    break;
                }
            }
        }

        let applied = match kind {
            BlockKind::Text => self.run_named("setParagraph", Value::Null),
            BlockKind::Heading1 => self.run_named("setHeading", json!({ "level": 1 })),
            BlockKind::Heading2 => self.run_named("setHeading", json!({ "level": 2 })),
            BlockKind::Heading3 => self.run_named("setHeading", json!({ "level": 3 })),
            BlockKind::Heading4 => self.run_named("setHeading", json!({ "level": 4 })),
            BlockKind::Quote => self.run_named("toggleBlockquote", Value::Null),
            BlockKind::BulletList => self.run_named("toggleBulletList", Value::Null),
            BlockKind::NumberedList => self.run_named("toggleOrderedList", Value::Null),
            BlockKind::TodoList => self.run_named("toggleTaskList", Value::Null),
            BlockKind::Code => self.run_named("toggleCodeBlock", Value::Null),
            BlockKind::Divider => self.run_named("setHorizontalRule", Value::Null),
            BlockKind::Callout => {
                let schema = self.inner.session.state().schema().clone();
                schema
                    .node_type("callout")
                    .is_some_and(|ty| self.inner.session.run(&wrap_in(ty, None)))
            }
            BlockKind::Columns2 => self.insert_columns(2),
            BlockKind::Columns3 => self.insert_columns(3),
            BlockKind::Toggle => self.insert_toggle(),
            BlockKind::Table => self.run_named(
                "insertTable",
                json!({ "rows": 3, "cols": 3, "withHeaderRow": true }),
            ),
            BlockKind::Image => self.insert_image("", None),
        };
        if applied {
            self.sync_now();
        }
        applied
    }

    fn insert_columns(&self, count: usize) -> bool {
        let state = self.inner.session.state();
        let schema = state.schema();
        let widths = redistribute_columns_evenly(count);
        let mut cols = Vec::with_capacity(widths.len());
        for w in widths {
            let Ok(para) = schema.node("paragraph", None, Fragment::empty(), Vec::new()) else {
                return false;
            };
            let mut attrs = Attrs::new();
            attrs.insert("width".into(), Value::from(w));
            let Ok(col) = schema.node("column", Some(attrs), Fragment::from(para), Vec::new())
            else {
                return false;
            };
            cols.push(col);
        }
        let Ok(row) = schema.node("columns", None, Fragment::from(cols), Vec::new()) else {
            return false;
        };
        let cmd = tiptap::insert_content(Fragment::from(row), Default::default());
        if !self.inner.session.run(&cmd) {
            return false;
        }
        // Move caret into the first column's paragraph (row start + 3).
        let after = self.inner.session.state();
        let head = after.selection().head();
        if let Some(row_anc) = blocks_around(after.doc(), head)
            .into_iter()
            .find(|b| b.node_type == "columns")
        {
            let pos = caret_into(after.doc(), row_anc.start);
            self.inner
                .session
                .run(&tiptap::set_text_selection(pos, pos));
        }
        true
    }

    fn insert_toggle(&self) -> bool {
        let state = self.inner.session.state();
        let schema = state.schema();
        let Ok(title) = schema.node("toggleTitle", None, Fragment::empty(), Vec::new()) else {
            return false;
        };
        let Ok(para) = schema.node("paragraph", None, Fragment::empty(), Vec::new()) else {
            return false;
        };
        let mut body_attrs = Attrs::new();
        body_attrs.insert("open".into(), Value::Bool(true));
        let Ok(body) = schema.node(
            "toggleBody",
            Some(body_attrs),
            Fragment::from(para),
            Vec::new(),
        ) else {
            return false;
        };
        let Ok(toggle) = schema.node(
            "toggle",
            None,
            Fragment::from(vec![title, body]),
            Vec::new(),
        ) else {
            return false;
        };
        let cmd = tiptap::insert_content(Fragment::from(toggle), Default::default());
        if !self.inner.session.run(&cmd) {
            return false;
        }
        // Place caret inside toggleTitle (toggle start + 2).
        let after = self.inner.session.state();
        let head = after.selection().head();
        if let Some(tog) = blocks_around(after.doc(), head)
            .into_iter()
            .find(|b| b.node_type == "toggle")
        {
            let pos = tog.start + 2;
            self.inner
                .session
                .run(&tiptap::set_text_selection(pos, pos));
        }
        true
    }

    /// Inserts an `image` node with `src` and optional `alt` text at the current selection.
    pub fn insert_image(&self, src: &str, alt: Option<&str>) -> bool {
        let ok = self.run_named(
            "setImage",
            json!({
                "src": src,
                "alt": alt.unwrap_or(""),
                "title": Value::Null,
            }),
        );
        if ok {
            self.sync_now();
        }
        ok
    }

    // --- Mention menu (`@`) --------------------------------------------------

    /// Mention candidates matching the current `@` query (reactive when read in a binding).
    pub fn filtered_mentions(&self) -> Vec<MentionItem> {
        let q = self.mention.query.get();
        let items = self.mention_items.get();
        filter_mentions(&items, &q)
    }

    /// Moves the highlighted mention index by `delta` (wrapping around).
    pub fn move_mention_index(&self, delta: isize) {
        let n = self.filtered_mentions().len();
        if n == 0 {
            return;
        }
        let cur = self.mention.index.get_untracked() as isize;
        let next = (cur + delta).rem_euclid(n as isize) as usize;
        self.mention.index.set(next);
    }

    /// Updates the mention highlight when the pointer moves over a mention candidate row.
    pub fn hover_mention(&self, index: usize, page_pos: Point<Points>) {
        let (lx, ly) = self.inner.last_pointer.get();
        if (page_pos.x.0 - lx).abs() > f32::EPSILON || (page_pos.y.0 - ly).abs() > f32::EPSILON {
            self.inner.last_pointer.set((page_pos.x.0, page_pos.y.0));
            self.mention.index.set(index);
        }
    }

    /// Replaces the active `@<query>` suggestion with an inline `mention` node for `item`.
    pub fn pick_mention(&self, item: &MentionItem) -> bool {
        let state = self.inner.session.state();
        let Some(sug) = suggestion_state(&state, MENTION_PLUGIN_KEY) else {
            return false;
        };
        if !sug.active {
            return false;
        }
        let mut attrs = Attrs::new();
        attrs.insert("id".into(), Value::from(item.id.clone()));
        attrs.insert("label".into(), Value::from(item.label.clone()));
        attrs.insert("mentionSuggestionChar".into(), Value::from("@"));
        let cmd = suggestion::insert_mention("mention", sug.range, attrs);
        let ok = self.inner.session.run(&cmd);
        self.inner.session.focus();
        self.sync_now();
        ok
    }

    // --- Hover block handle, block menu & block drag -------------------------

    /// Tracks pointer movement over the document to position both the block handle and any
    /// per-column hover handle.
    pub fn on_pointer_move(&self, page_pos: Point<Points>) {
        self.inner.last_pointer.set((page_pos.x.0, page_pos.y.0));
        if self.dragging.get_untracked()
            || self.block_menu.get_untracked().is_some()
            || self.column_menu.get_untracked().is_some()
            || self.column_resize.get_untracked().is_some()
            || self.column_drag.get_untracked().is_some()
        {
            return;
        }
        let Some(pos) = self.inner.session.pos_at_page_coords(page_pos) else {
            return;
        };
        let state = self.inner.session.state();
        let doc = state.doc();

        // Update block handle target.
        if let Some(target) = handle_target(doc, pos)
            && let Some(rect) = self.inner.session.node_rect(target.start)
        {
            let top_rect = if target.top == target.start {
                rect
            } else {
                self.inner.session.node_rect(target.top).unwrap_or(rect)
            };
            let next = BlockHandleTarget {
                start: target.start,
                top: target.top,
                column: target.column,
                x: top_rect.origin.x.0,
                y: rect.origin.y.0,
                left: rect.origin.x.0,
                width: rect.size.width.0,
            };
            if self.handle.get_untracked() != Some(next) {
                self.handle.set(Some(next));
            }
        }

        // Update ClickUp column hover box when pointer is inside a `columns` row.
        if let Some((columns_pos, col_idx)) = find_columns_around(doc, pos) {
            let cols = columns_info(doc, columns_pos);
            if let Some(col) = cols.get(col_idx)
                && let Some(rect) = self.inner.session.node_rect(col.pos)
            {
                let next = ColumnHandleTarget {
                    columns_pos,
                    col_index: col_idx,
                    col_count: cols.len(),
                    col_pos: col.pos,
                    width_pct: col.width,
                    x: rect.origin.x.0,
                    y: rect.origin.y.0,
                    width: rect.size.width.0,
                    height: rect.size.height.0,
                };
                if self.column_hover.get_untracked() != Some(next) {
                    self.column_hover.set(Some(next));
                }
            }
        } else if self.column_hover.get_untracked().is_some() {
            self.column_hover.set(None);
        }
    }

    /// Opens the block context menu anchored to `target` in page coordinates.
    pub fn open_block_menu(&self, target: BlockHandleTarget) {
        if let Some(page) = self.inner.session.page_node_rect(target.start) {
            let mut anchored = target;
            anchored.x = page.origin.x.0 - (target.left - target.x);
            anchored.y = page.origin.y.0;
            self.block_menu.set(Some(anchored));
        } else {
            self.block_menu.set(Some(target));
        }
    }

    /// Closes the block context menu.
    pub fn close_block_menu(&self) {
        self.block_menu.set(None);
    }

    /// Inserts a new block below the block starting at `start` (a matching list item if `start`
    /// is a list item, otherwise a paragraph) and types `/` so the slash menu opens immediately.
    pub fn add_below(&self, start: usize) -> bool {
        let state = self.inner.session.state();
        let doc = state.doc();
        let schema = state.schema();
        let end = block_end(doc, start);
        let node = doc.node_at(start);
        let item_type = node
            .as_ref()
            .map(|n| n.ty().name())
            .filter(|name| is_list_item_type(name));

        let new_block = if let Some(item_name) = item_type {
            let Ok(para) = schema.node("paragraph", None, Fragment::empty(), Vec::new()) else {
                return false;
            };
            let attrs = if item_name == "taskItem" {
                let mut a = Attrs::new();
                a.insert("checked".into(), Value::Bool(false));
                Some(a)
            } else {
                None
            };
            let Ok(item) = schema.node(item_name, attrs, Fragment::from(para), Vec::new()) else {
                return false;
            };
            item
        } else {
            let Ok(para) = schema.node("paragraph", None, Fragment::empty(), Vec::new()) else {
                return false;
            };
            para
        };

        let mut tr = state.tr();
        if tr.insert_node(end, new_block).is_err() {
            return false;
        }
        let caret = end + if item_type.is_some() { 2 } else { 1 };
        tr.insert_text("/", Some(caret), Some(caret));
        let after_slash = (caret + 1).min(tr.doc().content().size());
        tr.set_selection(TextSelection::create(tr.doc(), after_slash, None));
        tr.scroll_into_view();
        let ok = self.inner.session.dispatch(tr).is_ok();
        self.inner.session.focus();
        self.sync_now();
        ok
    }

    /// Turns the block starting at `start` into `kind`.
    pub fn turn_into(&self, start: usize, kind: BlockKind) -> bool {
        self.block_menu.set(None);
        let state = self.inner.session.state();
        let pos = caret_into(state.doc(), start);
        self.inner
            .session
            .run(&tiptap::set_text_selection(pos, pos));
        let ok = self.convert_block(kind);
        self.inner.session.focus();
        self.sync_now();
        ok
    }

    /// Duplicates the block starting at `start` immediately below itself.
    pub fn duplicate_block(&self, start: usize) -> bool {
        self.block_menu.set(None);
        let state = self.inner.session.state();
        let Some(tr) = duplicate_block_tr(&state, start) else {
            return false;
        };
        let ok = self.inner.session.dispatch(tr).is_ok();
        self.inner.session.focus();
        self.sync_now();
        ok
    }

    /// Deletes the block starting at `start`.
    pub fn delete_block(&self, start: usize) -> bool {
        self.block_menu.set(None);
        let state = self.inner.session.state();
        let Some(tr) = delete_block_tr(&state, start) else {
            return false;
        };
        let ok = self.inner.session.dispatch(tr).is_ok();
        self.inner.session.focus();
        self.sync_now();
        ok
    }

    /// Moves the block starting at `start` up (`dir < 0`) or down (`dir > 0`) among its siblings.
    pub fn move_block(&self, start: usize, dir: i32) -> bool {
        self.block_menu.set(None);
        let state = self.inner.session.state();
        let Some(tr) = move_block_tr(&state, start, dir) else {
            return false;
        };
        let ok = self.inner.session.dispatch(tr).is_ok();
        self.inner.session.focus();
        self.sync_now();
        ok
    }

    /// Requests a fresh page-coordinate layout measurement from `RichEditor` so a subsequent
    /// block drag has an accurate offset even when the editor sits inside an outer `<Scroll>`.
    pub fn prepare_block_drag(&self, start: usize) {
        let _ = self.inner.session.page_node_rect(start);
    }

    /// Starts dragging the block at `start` from page point `page_pos`.
    pub fn start_block_drag(&self, start: usize, page_pos: Point<Points>) {
        self.block_menu.set(None);
        self.inner.drag_start_x.set(page_pos.x.0);
        self.dragging.set(true);
        let state = self.inner.session.state();
        let node = state.doc().node_at(start);
        let is_list_item = node
            .as_ref()
            .is_some_and(|n| is_list_item_type(n.ty().name()));
        let raw_text = node.as_ref().map(plain_text).unwrap_or_default();
        let preview = if raw_text.chars().count() > 80 {
            let truncated: String = raw_text.chars().take(80).collect();
            format!("{truncated}…")
        } else {
            raw_text
        };
        self.ghost.set(Some(DragGhostState {
            x: page_pos.x.0,
            y: page_pos.y.0,
            text: preview,
            nest: 0,
            is_list_item,
        }));
        let _ = self.inner.session.page_node_rect(start);
        self.inner.session.drag_block(start, page_pos);
    }

    /// Updates the dragged block position and list indent/outdent preview hint.
    pub fn move_block_drag(&self, page_pos: Point<Points>) {
        let dx = page_pos.x.0 - self.inner.drag_start_x.get();
        if let Some(mut g) = self.ghost.get_untracked() {
            g.x = page_pos.x.0;
            g.y = page_pos.y.0;
            g.nest = if !g.is_list_item || dx.abs() < DRAG_INDENT_THRESHOLD {
                0
            } else if dx > 0.0 {
                1
            } else {
                -1
            };
            self.ghost.set(Some(g));
        }
        self.inner.session.drag_to(page_pos);
    }

    /// Finishes dragging a block, applying horizontal list indent/outdent when dragged past
    /// [`DRAG_INDENT_THRESHOLD`].
    pub fn end_block_drag(&self, page_pos: Point<Points>) {
        let dx = page_pos.x.0 - self.inner.drag_start_x.get();
        self.inner.session.end_drag();
        self.nest_dropped_list_item(dx);
        self.dragging.set(false);
        self.ghost.set(None);
        self.sync_now();
    }

    /// Cancels an active block drag without indenting/outdenting.
    pub fn cancel_block_drag(&self) {
        self.inner.session.end_drag();
        self.dragging.set(false);
        self.ghost.set(None);
        self.sync_now();
    }

    fn nest_dropped_list_item(&self, dx: f32) {
        if dx.abs() < DRAG_INDENT_THRESHOLD {
            return;
        }
        let state = self.inner.session.state();
        let Some(node_sel) = state.selection().as_node() else {
            return;
        };
        let mut start = state.selection().anchor();
        let mut node = node_sel.node().clone();
        // A list's only item is carried as its list: operate on the single item inside it.
        if is_list_type(node.ty().name())
            && node.child_count() == 1
            && let Some(only) = node.first_child()
        {
            start += 1;
            node = only.clone();
        }
        if !is_list_item_type(node.ty().name()) {
            return;
        }
        let caret = caret_into(state.doc(), start);
        self.inner
            .session
            .run(&tiptap::set_text_selection(caret, caret));
        let item_ty = node.ty().clone();
        let cmd = if dx > 0.0 {
            sink_list_item(item_ty)
        } else {
            lift_list_item(item_ty)
        };
        self.inner.session.run(&cmd);
    }

    // --- ClickUp 12-column chrome --------------------------------------------

    /// Opens the per-column menu anchored to `target`.
    pub fn open_column_menu(&self, target: ColumnHandleTarget) {
        if let Some(page) = self.inner.session.page_node_rect(target.col_pos) {
            let mut anchored = target;
            anchored.x = page.origin.x.0;
            anchored.y = page.origin.y.0;
            anchored.width = page.size.width.0;
            anchored.height = page.size.height.0;
            self.column_menu.set(Some(anchored));
        } else {
            self.column_menu.set(Some(target));
        }
    }

    /// Closes the per-column menu.
    pub fn close_column_menu(&self) {
        self.column_menu.set(None);
    }

    /// Begins resizing the adjacent column pair described by `divider` starting at `page_x`.
    pub fn start_column_resize(&self, divider: ColumnDivider, page_x: f32) {
        self.column_menu.set(None);
        self.block_menu.set(None);
        self.column_resize.set(Some(ColumnResizeState {
            columns_pos: divider.columns_pos,
            left_index: divider.left_index,
            pair_total_pct: divider.left_width_pct + divider.right_width_pct,
            start_left_pct: divider.left_width_pct,
            current_left_pct: divider.left_width_pct,
            current_right_pct: divider.right_width_pct,
            start_page_x: page_x,
            row_width: divider.row_width.max(1.0),
            divider_x: divider.x,
            y: divider.y,
            height: divider.height,
        }));
    }

    /// Updates the live snapped split preview while dragging a column resize divider.
    pub fn move_column_resize(&self, page_x: f32) {
        let Some(mut resize) = self.column_resize.get_untracked() else {
            return;
        };
        let dx = page_x - resize.start_page_x;
        let delta_pct = (dx / resize.row_width) * 100.0;
        let raw_left = (resize.start_left_pct as f32 + delta_pct)
            .round()
            .clamp(0.0, 100.0) as u32;
        let (left_w, right_w) = snap_column_split(raw_left, resize.pair_total_pct);
        let snapped_delta_px =
            ((left_w as f32 - resize.start_left_pct as f32) / 100.0) * resize.row_width;
        resize.current_left_pct = left_w;
        resize.current_right_pct = right_w;
        resize.divider_x = self
            .column_dividers
            .get_untracked()
            .iter()
            .find(|d| d.columns_pos == resize.columns_pos && d.left_index == resize.left_index)
            .map_or(resize.divider_x, |d| d.x + snapped_delta_px);
        self.column_resize.set(Some(resize));
    }

    /// Commits the snapped column pair resize in a single undoable transaction.
    pub fn end_column_resize(&self) -> bool {
        let Some(resize) = self.column_resize.get_untracked() else {
            return false;
        };
        self.column_resize.set(None);
        let ok = crate::schema::positions::resize_column_pair(
            &self.inner.session,
            resize.columns_pos,
            resize.left_index,
            resize.current_left_pct,
            resize.current_right_pct,
        );
        if ok {
            self.sync_now();
            self.refresh_overlays();
        }
        ok
    }

    /// Cancels an active column resize without modifying the document.
    pub fn cancel_column_resize(&self) {
        self.column_resize.set(None);
    }

    /// Begins dragging a column horizontally to reorder it within its `columns` row.
    pub fn start_column_drag(&self, target: ColumnHandleTarget, page_pos: Point<Points>) {
        self.column_menu.set(None);
        self.block_menu.set(None);
        self.column_drag.set(Some(ColumnDragState {
            columns_pos: target.columns_pos,
            from_index: target.col_index,
            target_index: target.col_index,
            col_count: target.col_count,
            page_x: page_pos.x.0,
            page_y: page_pos.y.0,
            drop_x: target.x,
            y: target.y,
            height: target.height,
        }));
    }

    /// Updates the target column index and vertical drop indicator while dragging a column.
    pub fn move_column_drag(&self, page_pos: Point<Points>) {
        let Some(mut drag) = self.column_drag.get_untracked() else {
            return;
        };
        drag.page_x = page_pos.x.0;
        drag.page_y = page_pos.y.0;

        let state = self.inner.session.state();
        let cols = columns_info(state.doc(), drag.columns_pos);
        if !cols.is_empty() {
            let mut best_idx = drag.target_index.min(cols.len() - 1);
            let mut best_drop_x = drag.drop_x;
            for col in &cols {
                let Some(page_rect) = self.inner.session.page_node_rect(col.pos) else {
                    continue;
                };
                let mid = page_rect.origin.x.0 + page_rect.size.width.0 * 0.5;
                if page_pos.x.0 < mid {
                    best_idx = col.index;
                    if let Some(content_rect) = self.inner.session.node_rect(col.pos) {
                        best_drop_x = content_rect.origin.x.0;
                    }
                    break;
                }
                best_idx = col.index;
                if let Some(content_rect) = self.inner.session.node_rect(col.pos) {
                    best_drop_x = content_rect.origin.x.0 + content_rect.size.width.0;
                }
            }
            drag.target_index = best_idx;
            drag.drop_x = best_drop_x;
        }
        self.column_drag.set(Some(drag));
    }

    /// Commits a horizontal column reorder in a single undoable transaction.
    pub fn end_column_drag(&self) -> bool {
        let Some(drag) = self.column_drag.get_untracked() else {
            return false;
        };
        self.column_drag.set(None);
        if drag.from_index == drag.target_index {
            return false;
        }
        let ok = crate::schema::positions::move_column(
            &self.inner.session,
            drag.columns_pos,
            drag.from_index,
            drag.target_index,
        );
        if ok {
            self.sync_now();
            self.refresh_overlays();
        }
        ok
    }

    /// Cancels an active horizontal column drag.
    pub fn cancel_column_drag(&self) {
        self.column_drag.set(None);
    }

    /// Inserts a new column immediately to the left of `col_index`.
    pub fn add_column_left(&self, columns_pos: usize, col_index: usize) -> bool {
        self.column_menu.set(None);
        let ok =
            crate::schema::positions::add_column_at(&self.inner.session, columns_pos, col_index);
        if ok {
            self.sync_now();
            self.refresh_overlays();
        }
        ok
    }

    /// Inserts a new column immediately to the right of `col_index`.
    pub fn add_column_right(&self, columns_pos: usize, col_index: usize) -> bool {
        self.column_menu.set(None);
        let ok = crate::schema::positions::add_column_at(
            &self.inner.session,
            columns_pos,
            col_index + 1,
        );
        if ok {
            self.sync_now();
            self.refresh_overlays();
        }
        ok
    }

    /// Moves column `col_index` one slot to the left.
    pub fn move_column_left(&self, columns_pos: usize, col_index: usize) -> bool {
        self.column_menu.set(None);
        if col_index == 0 {
            return false;
        }
        let ok = crate::schema::positions::move_column(
            &self.inner.session,
            columns_pos,
            col_index,
            col_index - 1,
        );
        if ok {
            self.sync_now();
            self.refresh_overlays();
        }
        ok
    }

    /// Moves column `col_index` one slot to the right.
    pub fn move_column_right(&self, columns_pos: usize, col_index: usize) -> bool {
        self.column_menu.set(None);
        let ok = crate::schema::positions::move_column(
            &self.inner.session,
            columns_pos,
            col_index,
            col_index + 1,
        );
        if ok {
            self.sync_now();
            self.refresh_overlays();
        }
        ok
    }

    /// Redistributes all columns in `columns_pos` to equal widths summing to 100.
    pub fn distribute_columns(&self, columns_pos: usize) -> bool {
        self.column_menu.set(None);
        let ok = crate::schema::positions::distribute_columns(&self.inner.session, columns_pos);
        if ok {
            self.sync_now();
            self.refresh_overlays();
        }
        ok
    }

    /// Duplicates column `col_index` right after itself (up to `MAX_COLUMNS = 12`).
    pub fn duplicate_column(&self, columns_pos: usize, col_index: usize) -> bool {
        self.column_menu.set(None);
        let ok =
            crate::schema::positions::duplicate_column(&self.inner.session, columns_pos, col_index);
        if ok {
            self.sync_now();
            self.refresh_overlays();
        }
        ok
    }

    /// Deletes column `col_index` (automatically unwrapping blocks when reduced to 1 column).
    pub fn delete_column(&self, columns_pos: usize, col_index: usize) -> bool {
        self.column_menu.set(None);
        let ok =
            crate::schema::positions::delete_column_at(&self.inner.session, columns_pos, col_index);
        if ok {
            self.sync_now();
            self.refresh_overlays();
        }
        ok
    }

    // --- Floating format bar & inline marks ----------------------------------

    /// Whether the floating text format bar is currently open (reactive when read in a binding).
    pub fn selected(&self) -> bool {
        self.format_bar_open.get()
    }

    /// Toggles an inline formatting mark on the current selection.
    pub fn toggle_mark(&self, mark: MarkKind) -> bool {
        self.run_named(mark.toggle_command(), Value::Null)
    }

    /// Applies a block conversion from the floating format bar and keeps focus in the editor.
    pub fn toggle_bar_block(&self, kind: BlockKind) -> bool {
        let ok = self.convert_block(kind);
        self.inner.session.focus();
        ok
    }

    /// Applies a Tinto semantic text color (`textStyle[color=<semantic>]`) and closes the picker.
    pub fn set_text_color(&self, color: TextColorKind) -> bool {
        let ok = self.run_named("setTextStyle", json!({ "color": color.name() }));
        self.coloring.set(false);
        ok
    }

    /// Clears `textStyle` color back to the default surface text color and closes the picker.
    pub fn unset_text_color(&self) -> bool {
        let ok = self.run_named("unsetTextStyle", Value::Null);
        self.coloring.set(false);
        ok
    }

    /// Whether a node or mark type is active at the current selection (reactive on `revision`).
    pub fn is_active(&self, name: &str, attrs: Option<Attrs>) -> bool {
        self.revision.get();
        self.inner.session.is_active(Some(name), attrs)
    }

    /// Whether `mark` is active at the current selection (reactive on `revision`).
    pub fn is_mark_active(&self, mark: MarkKind) -> bool {
        self.is_active(mark.name(), None)
    }

    /// Whether `kind` is active at the current selection (reactive on `revision`).
    pub fn is_block_active(&self, kind: BlockKind) -> bool {
        let Some((node_name, level)) = block_descriptor(kind).node_match else {
            return false;
        };
        let attrs = level.map(|lvl| {
            let mut a = Attrs::new();
            a.insert("level".into(), Value::from(lvl));
            a
        });
        self.is_active(node_name, attrs)
    }

    // --- Link bubble ---------------------------------------------------------

    /// Current display mode of the floating link bubble (reactive on `revision` & `link.editing`).
    pub fn link_mode(&self) -> LinkMode {
        if self.link.editing.get() {
            LinkMode::Edit
        } else if self.is_active("link", None) {
            LinkMode::Link
        } else {
            LinkMode::Closed
        }
    }

    /// Current `href` of the link under the caret (reactive on `revision`).
    pub fn link_href(&self) -> String {
        self.revision.get();
        self.inner
            .session
            .get_attributes("link")
            .get("href")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    }

    /// Opens the link URL editor initialized with the active link's `href`.
    pub fn edit_link(&self) {
        let current = self
            .inner
            .session
            .get_attributes("link")
            .get("href")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        self.link.draft.set(current);
        self.link.editing.set(true);
    }

    /// Updates the link draft URL text.
    pub fn set_link_draft(&self, value: String) {
        self.link.draft.set(value);
    }

    /// Applies the draft URL to the active link or selection (or inserts linked text at a caret),
    /// unsetting the link when the draft is blank.
    pub fn apply_link(&self) -> bool {
        let url = self.link.draft.get_untracked().trim().to_owned();
        let state = self.inner.session.state();
        let Some(link_ty) = state.schema().mark_type("link") else {
            self.close_link();
            return false;
        };
        let in_link = self.inner.session.is_active(Some("link"), None);
        let sel_empty = state.selection().empty();

        let applied = if url.is_empty() {
            let cmd = chain(vec![
                tiptap::extend_mark_range(link_ty.clone(), None),
                link_ext::unset_link(link_ty),
            ]);
            self.inner.session.run(&cmd)
        } else if in_link || !sel_empty {
            let mut attrs = Attrs::new();
            attrs.insert("href".into(), Value::from(url));
            let cmd = chain(vec![
                tiptap::extend_mark_range(link_ty.clone(), None),
                link_ext::set_link(link_ty, attrs, Vec::new()),
            ]);
            self.inner.session.run(&cmd)
        } else {
            let mut attrs = Attrs::new();
            attrs.insert("href".into(), Value::from(url.clone()));
            match link_ty.create(Some(attrs)) {
                Ok(mark) => {
                    let text_node = state.schema().text(&url, vec![mark]);
                    let cmd = tiptap::insert_content(Fragment::from(text_node), Default::default());
                    self.inner.session.run(&cmd)
                }
                Err(_) => false,
            }
        };

        self.close_link();
        self.sync_now();
        applied
    }

    /// Removes the link mark around the caret/selection and refocuses the editor.
    pub fn remove_link(&self) -> bool {
        let state = self.inner.session.state();
        let Some(link_ty) = state.schema().mark_type("link") else {
            return false;
        };
        let cmd = chain(vec![
            tiptap::extend_mark_range(link_ty.clone(), None),
            link_ext::unset_link(link_ty),
        ]);
        let ok = self.inner.session.run(&cmd);
        self.link.editing.set(false);
        self.inner.session.focus();
        self.sync_now();
        ok
    }

    /// Closes the link URL editor and returns focus to the editor.
    pub fn close_link(&self) {
        self.link.editing.set(false);
        self.inner.session.focus();
    }

    // --- Toggles & Touch bar -------------------------------------------------

    /// Flips the `open` attribute on the `toggleBody` node at `body_pos`.
    pub fn flip_toggle(&self, body_pos: usize, currently_open: bool) -> bool {
        let state = self.inner.session.state();
        let mut tr = state.tr();
        if tr
            .set_node_attribute(body_pos, "open", Value::Bool(!currently_open))
            .is_err()
        {
            return false;
        }
        let ok = self.inner.session.dispatch(tr).is_ok();
        if ok {
            self.sync_now();
            self.refresh_overlays();
        }
        ok
    }

    /// Returns the block start position around the current caret (used by touch actions).
    pub fn caret_block(&self) -> Option<usize> {
        let state = self.inner.session.state();
        let head = state.selection().head();
        handle_target(state.doc(), head).map(|t| t.start)
    }

    /// Executes a touch action bar command against the caret's block or editor history.
    pub fn run_touch_action(&self, action: TouchActionKind) -> bool {
        match action {
            TouchActionKind::AddBelow => self.caret_block().is_some_and(|s| self.add_below(s)),
            TouchActionKind::Outdent => self.nest_list_item(false),
            TouchActionKind::Indent => self.nest_list_item(true),
            TouchActionKind::MoveUp => self.caret_block().is_some_and(|s| self.move_block(s, -1)),
            TouchActionKind::MoveDown => self.caret_block().is_some_and(|s| self.move_block(s, 1)),
            TouchActionKind::Duplicate => {
                self.caret_block().is_some_and(|s| self.duplicate_block(s))
            }
            TouchActionKind::Delete => self.caret_block().is_some_and(|s| self.delete_block(s)),
            TouchActionKind::Undo => self.undo(),
            TouchActionKind::Redo => self.redo(),
        }
    }

    fn nest_list_item(&self, deeper: bool) -> bool {
        let item_name = if self.inner.session.is_active(Some("taskItem"), None) {
            "taskItem"
        } else {
            "listItem"
        };
        let state = self.inner.session.state();
        let Some(item_ty) = state.schema().node_type(item_name) else {
            return false;
        };
        let cmd = if deeper {
            sink_list_item(item_ty)
        } else {
            lift_list_item(item_ty)
        };
        let ok = self.inner.session.run(&cmd);
        self.inner.session.focus();
        self.sync_now();
        ok
    }

    /// Current history undo stack depth (for testing and toolbar enabled states).
    pub fn undo_depth(&self) -> usize {
        undo_depth(&self.inner.session.state())
    }

    /// Current history redo stack depth (for testing and toolbar enabled states).
    pub fn redo_depth(&self) -> usize {
        history::redo_depth(&self.inner.session.state())
    }

    /// Moves the text selection caret to `pos` (clamped safely within the document).
    pub fn set_caret(&self, pos: usize) -> bool {
        let state = self.inner.session.state();
        let clamped = pos.min(state.doc().content().size());
        let mut tr = state.tr();
        if let Ok(rp) = state.doc().resolve(clamped) {
            tr.set_selection(Selection::near(&rp, 1));
        } else {
            tr.set_selection(TextSelection::create(state.doc(), clamped, None));
        }
        let ok = self.inner.session.dispatch(tr).is_ok();
        if ok {
            self.sync_now();
        }
        ok
    }
}
