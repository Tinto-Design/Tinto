//! Native Rust ProseMirror [`PluginSpec`] implementations for `BlockEditor`:
//! - [`CodePadsPlugin`]: inline code edge-padding widget decorations.
//! - [`BlockRangePlugin`]: Notion-style multi-block selection state, decorations, and key handling.
//! - [`BlockKeysPlugin`]: block keyboard shortcuts (`Escape`, `Mod-Shift-ArrowUp/Down`, `Mod-d`, `Mod-k`).

use std::collections::BTreeMap;
use std::sync::Arc;

use nsh_base::rich_editor::{
    model::{Fragment, Node},
    state::{
        Decoration, DecorationSet, EditorState, EditorStateConfig, KeyEvent, NodeSelection, Plugin,
        PluginKey, PluginSpec, PluginState, Selection, TextSelection, Transaction,
        TransactionOrigin,
    },
};
use serde_json::{Value, json};

use crate::schema::positions::{block_end, caret_into, handle_target, mark_runs, neighbors};
use crate::theme::{BLOCK_RANGE_NODE_CLASS, CODE_PAD_END_CLASS, CODE_PAD_START_CLASS};

/// Plugin key for [`CodePadsPlugin`].
pub const CODE_PADS_KEY: &str = "codePads";
/// Plugin key for [`BlockRangePlugin`].
pub const BLOCK_RANGE_KEY: &str = "blockRange";
/// Plugin key for [`BlockKeysPlugin`].
pub const BLOCK_KEYS_KEY: &str = "blockKeys";

// --- Shared block-mutation transactions --------------------------------------

/// Builds a transaction that moves the block starting at `start` one sibling up (`dir < 0`)
/// or down (`dir > 0`), keeping the caret at its relative offset inside the block.
pub fn move_block_tr(state: &EditorState, start: usize, dir: i32) -> Option<Transaction> {
    if dir == 0 {
        return None;
    }
    let doc = state.doc();
    let around = neighbors(doc, start)?;
    let node = doc.node_at(start)?;
    let target = if dir < 0 {
        around.before?
    } else {
        start + around.after?
    };

    let head = state.selection().head();
    let rel_offset = if head >= start && head <= start + around.size {
        head - start
    } else {
        1
    };

    let mut tr = state.tr();
    if tr.delete(start, start + around.size).is_err() {
        return None;
    }
    if tr.insert_node(target, node).is_err() {
        return None;
    }
    let new_pos = (target + rel_offset).min(tr.doc().content().size());
    let sel = tr
        .doc()
        .resolve(new_pos)
        .ok()
        .map(|rp| Selection::near(&rp, 1))
        .unwrap_or_else(|| TextSelection::create(tr.doc(), new_pos, None));
    tr.set_selection(sel);
    tr.scroll_into_view();
    Some(tr)
}

/// Builds a transaction that duplicates the block starting at `start` immediately below itself
/// and places the caret inside the duplicate.
pub fn duplicate_block_tr(state: &EditorState, start: usize) -> Option<Transaction> {
    let doc = state.doc();
    let node = doc.node_at(start)?;
    let end = block_end(doc, start);
    let mut tr = state.tr();
    if tr.insert_node(end, node).is_err() {
        return None;
    }
    let caret = caret_into(tr.doc(), end);
    tr.set_selection(TextSelection::create(tr.doc(), caret, None));
    tr.scroll_into_view();
    Some(tr)
}

/// Builds a transaction that deletes the block starting at `start`.
pub fn delete_block_tr(state: &EditorState, start: usize) -> Option<Transaction> {
    let doc = state.doc();
    let node = doc.node_at(start)?;
    let end = start + node.node_size();
    let mut tr = state.tr();
    if tr.delete(start, end).is_err() {
        return None;
    }
    let clamped = start.min(tr.doc().content().size());
    if let Ok(rp) = tr.doc().resolve(clamped) {
        tr.set_selection(Selection::near(&rp, 1));
    }
    tr.scroll_into_view();
    Some(tr)
}

// --- CodePadsPlugin ----------------------------------------------------------

/// Stateless ProseMirror plugin that places small Tinto-styled sliver widget decorations before
/// and after every inline `code` mark run so inline code has crisp horizontal padding.
pub struct CodePadsPlugin;

impl PluginSpec for CodePadsPlugin {
    fn key(&self) -> PluginKey {
        PluginKey::new(CODE_PADS_KEY)
    }

    fn decorations(&self, state: &EditorState) -> Option<DecorationSet> {
        let runs = mark_runs(state.doc(), "code");
        if runs.is_empty() {
            return None;
        }
        let mut decos = Vec::with_capacity(runs.len() * 2);
        for run in runs {
            let mut start_spec = BTreeMap::new();
            start_spec.insert("class".into(), Value::from(CODE_PAD_START_CLASS));
            decos.push(Decoration::widget(run.from, "code-pad-start", -1).with_spec(start_spec));

            let mut end_spec = BTreeMap::new();
            end_spec.insert("class".into(), Value::from(CODE_PAD_END_CLASS));
            decos.push(Decoration::widget(run.to, "code-pad-end", 1).with_spec(end_spec));
        }
        Some(DecorationSet::create(state.doc(), decos))
    }
}

/// Constructs [`CodePadsPlugin`].
pub fn code_pads_plugin() -> Plugin {
    Arc::new(CodePadsPlugin)
}

// --- BlockRangePlugin --------------------------------------------------------

/// Active multi-block range: `anchor` is where `Escape` started selection, `head` is the
/// block moved by `Shift-ArrowUp` / `Shift-ArrowDown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockRange {
    pub anchor: usize,
    pub head: usize,
}

impl BlockRange {
    /// Returns the document span `(from, to)` covering every sibling block from `min(anchor, head)`
    /// through the end of `max(anchor, head)`.
    pub fn span(self, doc: &Node) -> (usize, usize) {
        let from = self.anchor.min(self.head);
        let to = block_end(doc, self.anchor.max(self.head));
        (from, to)
    }

    /// Collects the ordered sibling [`Node`]s covered by this range.
    pub fn nodes(self, doc: &Node) -> Vec<Node> {
        let (from, to) = self.span(doc);
        let mut out = Vec::new();
        let mut pos = from;
        while pos < to {
            let Some(node) = doc.node_at(pos) else {
                break;
            };
            let size = node.node_size();
            if size == 0 {
                break;
            }
            out.push(node);
            pos += size;
        }
        out
    }
}

/// Plugin state stored by [`BlockRangePlugin`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BlockRangeState {
    pub range: Option<BlockRange>,
}

/// Reads the current [`BlockRangeState`] from `state`.
pub fn block_range_state(state: &EditorState) -> BlockRangeState {
    PluginKey::new(BLOCK_RANGE_KEY)
        .get_state::<BlockRangeState>(state)
        .map_or_default(|s| *s)
}

/// Builds a non-history transaction that sets or clears the active [`BlockRange`].
pub fn select_block_range_tr(state: &EditorState, range: Option<BlockRange>) -> Transaction {
    let key = PluginKey::new(BLOCK_RANGE_KEY);
    let mut tr = state.tr();
    match range {
        Some(r) => {
            if let Some(node) = state.doc().node_at(r.anchor)
                && NodeSelection::is_selectable(&node)
            {
                tr.set_selection(NodeSelection::create(state.doc(), r.anchor));
            }
            tr.set_plugin_meta(
                &key,
                json!({ "set": { "anchor": r.anchor, "head": r.head } }),
            );
        }
        None => {
            tr.set_plugin_meta(&key, json!({ "clear": true }));
        }
    }
    tr.set_add_to_history(false);
    tr.set_origin(TransactionOrigin::Plugin(BLOCK_RANGE_KEY.to_owned()));
    tr
}

/// Native plugin implementing Notion-style multi-block selection:
/// `Escape` starts a single-block range, `Shift-ArrowUp/Down` extends across siblings,
/// `Backspace`/`Delete` deletes the range, `Mod-d` duplicates it, and
/// `Mod-Shift-ArrowUp/Down` moves the whole range while keeping it selected.
pub struct BlockRangePlugin;

impl BlockRangePlugin {
    fn parse_meta_range(meta: &Value) -> Option<BlockRange> {
        let set = meta.get("set")?;
        let anchor = set.get("anchor")?.as_u64()? as usize;
        let head = set.get("head")?.as_u64()? as usize;
        Some(BlockRange { anchor, head })
    }
}

impl PluginSpec for BlockRangePlugin {
    fn key(&self) -> PluginKey {
        PluginKey::new(BLOCK_RANGE_KEY)
    }

    fn init_state(&self, _: &EditorStateConfig, _: &EditorState) -> Option<PluginState> {
        Some(Arc::new(BlockRangeState::default()))
    }

    fn apply_state(
        &self,
        tr: &Transaction,
        value: &PluginState,
        _: &EditorState,
        new: &EditorState,
    ) -> PluginState {
        let prev = value
            .downcast_ref::<BlockRangeState>()
            .copied()
            .unwrap_or_default();
        let key = self.key();
        let meta = tr.get_plugin_meta(&key);

        if meta.and_then(|m| m.get("clear")).and_then(Value::as_bool) == Some(true) {
            return Arc::new(BlockRangeState { range: None });
        }

        if let Some(set_range) = meta.and_then(Self::parse_meta_range) {
            return Arc::new(BlockRangeState {
                range: Some(set_range),
            });
        }

        let Some(prev_range) = prev.range else {
            return Arc::new(BlockRangeState { range: None });
        };

        let keep = meta.and_then(|m| m.get("keep")).and_then(Value::as_bool) == Some(true);

        if tr.doc_changed() && !keep {
            return Arc::new(BlockRangeState { range: None });
        }

        if new.selection().as_node().is_none() && !keep {
            return Arc::new(BlockRangeState { range: None });
        }

        let mapped = BlockRange {
            anchor: tr.mapping.map(prev_range.anchor, 1),
            head: tr.mapping.map(prev_range.head, 1),
        };
        if new.doc().node_at(mapped.anchor).is_none() || new.doc().node_at(mapped.head).is_none() {
            return Arc::new(BlockRangeState { range: None });
        }
        Arc::new(BlockRangeState {
            range: Some(mapped),
        })
    }

    fn decorations(&self, state: &EditorState) -> Option<DecorationSet> {
        let range = block_range_state(state).range?;
        let doc = state.doc();
        let (from, to) = range.span(doc);
        let mut decos = Vec::new();
        let mut pos = from;
        while pos < to {
            let Some(node) = doc.node_at(pos) else {
                break;
            };
            let size = node.node_size();
            if size == 0 {
                break;
            }
            let mut attrs = BTreeMap::new();
            attrs.insert("class".into(), Value::from(BLOCK_RANGE_NODE_CLASS));
            decos.push(Decoration::node(pos, pos + size, attrs));
            pos += size;
        }
        if decos.is_empty() {
            None
        } else {
            Some(DecorationSet::create(doc, decos))
        }
    }

    fn handle_key_down(
        &self,
        state: &EditorState,
        event: &KeyEvent,
        dispatch: &mut dyn FnMut(Transaction),
    ) -> bool {
        let Some(range) = block_range_state(state).range else {
            return false;
        };
        let doc = state.doc();
        let key = self.key();

        // Escape clears the block range and returns caret to head block.
        if event.key == "Escape" && !event.mod_key && !event.ctrl && !event.alt && !event.meta {
            let mut tr = state.tr();
            let caret = caret_into(doc, range.head);
            tr.set_selection(TextSelection::create(doc, caret, None));
            tr.set_plugin_meta(&key, json!({ "clear": true }));
            tr.set_add_to_history(false);
            dispatch(tr);
            return true;
        }

        // Shift-ArrowUp / Shift-ArrowDown extends or shrinks the sibling block range.
        if event.shift
            && !event.mod_key
            && !event.ctrl
            && !event.alt
            && !event.meta
            && (event.key == "ArrowUp" || event.key == "ArrowDown")
        {
            if let Some(around) = neighbors(doc, range.head) {
                let next_head = if event.key == "ArrowDown" {
                    around.after.map(|_| range.head + around.size)
                } else {
                    around.before
                };
                if let Some(head) = next_head {
                    let mut tr = state.tr();
                    tr.set_plugin_meta(
                        &key,
                        json!({ "set": { "anchor": range.anchor, "head": head } }),
                    );
                    tr.set_add_to_history(false);
                    dispatch(tr);
                }
            }
            return true;
        }

        // Backspace / Delete removes all blocks in the range in one undoable transaction.
        if (event.key == "Backspace" || event.key == "Delete")
            && !event.mod_key
            && !event.ctrl
            && !event.alt
            && !event.meta
        {
            let (from, to) = range.span(doc);
            let mut tr = state.tr();
            if tr.delete(from, to).is_ok() {
                let clamped = from.min(tr.doc().content().size());
                if let Ok(rp) = tr.doc().resolve(clamped) {
                    tr.set_selection(Selection::near(&rp, 1));
                }
                tr.set_plugin_meta(&key, json!({ "clear": true }));
                tr.scroll_into_view();
                dispatch(tr);
            }
            return true;
        }

        // Mod-d duplicates the entire selected block run below itself and keeps the copy selected.
        if event.mod_key && !event.alt && event.key.eq_ignore_ascii_case("d") {
            let (_from, to) = range.span(doc);
            let nodes = range.nodes(doc);
            if nodes.is_empty() {
                return true;
            }
            let last_offset: usize = nodes
                .iter()
                .take(nodes.len().saturating_sub(1))
                .map(Node::node_size)
                .sum();
            let mut tr = state.tr();
            if tr.insert(to, Fragment::from(nodes)).is_ok() {
                let new_first = to;
                let new_last = to + last_offset;
                let (new_anchor, new_head) = if range.anchor <= range.head {
                    (new_first, new_last)
                } else {
                    (new_last, new_first)
                };
                if let Some(first_node) = tr.doc().node_at(new_first)
                    && NodeSelection::is_selectable(&first_node)
                {
                    tr.set_selection(NodeSelection::create(tr.doc(), new_first));
                }
                tr.set_plugin_meta(
                    &key,
                    json!({
                        "set": { "anchor": new_anchor, "head": new_head },
                        "keep": true,
                    }),
                );
                tr.scroll_into_view();
                dispatch(tr);
            }
            return true;
        }

        // Mod-Shift-ArrowUp / Mod-Shift-ArrowDown moves the entire selected run up or down.
        if event.mod_key
            && event.shift
            && !event.alt
            && (event.key == "ArrowUp" || event.key == "ArrowDown")
        {
            let up = event.key == "ArrowUp";
            let (from, to) = range.span(doc);
            let nodes = range.nodes(doc);
            if nodes.is_empty() {
                return true;
            }
            let first = range.anchor.min(range.head);
            let last = range.anchor.max(range.head);
            let edge = neighbors(doc, if up { first } else { last });
            let target = edge.and_then(|e| {
                if up {
                    e.before
                } else {
                    e.after.map(|after_size| from + after_size)
                }
            });
            if let Some(at) = target {
                let last_offset: usize = nodes
                    .iter()
                    .take(nodes.len().saturating_sub(1))
                    .map(Node::node_size)
                    .sum();
                let mut tr = state.tr();
                if tr.delete(from, to).is_ok() && tr.insert(at, Fragment::from(nodes)).is_ok() {
                    let new_last = at + last_offset;
                    let (new_anchor, new_head) = if range.anchor <= range.head {
                        (at, new_last)
                    } else {
                        (new_last, at)
                    };
                    if let Some(first_node) = tr.doc().node_at(at)
                        && NodeSelection::is_selectable(&first_node)
                    {
                        tr.set_selection(NodeSelection::create(tr.doc(), at));
                    }
                    tr.set_plugin_meta(
                        &key,
                        json!({
                            "set": { "anchor": new_anchor, "head": new_head },
                            "keep": true,
                        }),
                    );
                    tr.scroll_into_view();
                    dispatch(tr);
                }
            }
            return true;
        }

        false
    }
}

/// Constructs [`BlockRangePlugin`].
pub fn block_range_plugin() -> Plugin {
    Arc::new(BlockRangePlugin)
}

// --- BlockKeysPlugin ---------------------------------------------------------

/// Callback invoked when the user presses `Mod-k` to open the link editor.
pub type LinkEditCallback = Arc<dyn Fn() + Send + Sync>;

/// Native plugin handling single-block keyboard shortcuts when no multi-block range is active:
/// - `Escape`: select the caret's block as a [`BlockRange`].
/// - `Mod-Shift-ArrowUp` / `Mod-Shift-ArrowDown`: move the caret's block among its siblings.
/// - `Mod-d`: duplicate the caret's block.
/// - `Mod-k`: trigger the link-editor callback.
pub struct BlockKeysPlugin {
    on_link_edit: Option<LinkEditCallback>,
}

impl PluginSpec for BlockKeysPlugin {
    fn key(&self) -> PluginKey {
        PluginKey::new(BLOCK_KEYS_KEY)
    }

    fn handle_key_down(
        &self,
        state: &EditorState,
        event: &KeyEvent,
        dispatch: &mut dyn FnMut(Transaction),
    ) -> bool {
        // Mod-k opens link editing.
        if event.mod_key && !event.shift && !event.alt && event.key.eq_ignore_ascii_case("k") {
            if let Some(cb) = &self.on_link_edit {
                cb();
            }
            return true;
        }

        // Escape starts a block range at the caret's block.
        if event.key == "Escape" && !event.mod_key && !event.ctrl && !event.alt && !event.meta {
            if state.selection().as_node().is_some() {
                return false;
            }
            let head = state.selection().head();
            if let Some(target) = handle_target(state.doc(), head) {
                let tr = select_block_range_tr(
                    state,
                    Some(BlockRange {
                        anchor: target.start,
                        head: target.start,
                    }),
                );
                dispatch(tr);
                return true;
            }
            return false;
        }

        // Mod-d duplicates the caret's block.
        if event.mod_key && !event.shift && !event.alt && event.key.eq_ignore_ascii_case("d") {
            let head = state.selection().head();
            if let Some(target) = handle_target(state.doc(), head)
                && let Some(tr) = duplicate_block_tr(state, target.start)
            {
                dispatch(tr);
                return true;
            }
            return false;
        }

        // Mod-Shift-ArrowUp / ArrowDown moves the caret's block.
        if event.mod_key
            && event.shift
            && !event.alt
            && (event.key == "ArrowUp" || event.key == "ArrowDown")
        {
            let head = state.selection().head();
            if let Some(target) = handle_target(state.doc(), head) {
                let dir = if event.key == "ArrowUp" { -1 } else { 1 };
                if let Some(tr) = move_block_tr(state, target.start, dir) {
                    dispatch(tr);
                }
                return true;
            }
        }

        false
    }
}

/// Constructs [`BlockKeysPlugin`].
pub fn block_keys_plugin(on_link_edit: Option<LinkEditCallback>) -> Plugin {
    Arc::new(BlockKeysPlugin { on_link_edit })
}
