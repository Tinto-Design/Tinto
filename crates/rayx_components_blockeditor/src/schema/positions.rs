//! Pure ProseMirror tree, position, toggle, list-joining, and ClickUp 12-column helpers.

use nsh_base::rich_editor::{
    extensions::history::close_history,
    model::{Attrs, Fragment, Node},
    state::TextSelection,
    view::EditorSession,
};
use serde_json::Value;

/// Maximum number of columns permitted in a single `columns` row (ClickUp 12-column grid).
pub const MAX_COLUMNS: usize = 12;
/// Minimum flex weight (percentage) a single column may shrink to while resizing.
pub const MIN_COLUMN_WIDTH: u32 = 8;
/// 12-column grid snap stops (percentage points) when dragging a column resize divider.
pub const COLUMN_SNAP_STOPS: &[u32] = &[8, 17, 25, 33, 42, 50, 58, 67, 75, 83, 92];
/// Snap distance (± percentage points) around grid stops and equal splits.
pub const COLUMN_SNAP_THRESHOLD: u32 = 2;

/// Whether `node_type` is an individual list item that receives its own block handle.
pub fn is_list_item_type(node_type: &str) -> bool {
    matches!(node_type, "listItem" | "taskItem")
}

/// Whether `node_type` is a list container eligible for adjacent auto-joining.
pub fn is_list_type(node_type: &str) -> bool {
    matches!(node_type, "bulletList" | "orderedList" | "taskList")
}

/// Whether `node_type` is a leaf block without child content.
pub fn is_leaf_block_type(node_type: &str) -> bool {
    matches!(node_type, "horizontalRule" | "image")
}

/// One ancestor block enclosing a document position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockAncestor {
    pub node_type: String,
    pub start: usize,
    pub depth: usize,
}

/// The blocks enclosing `pos`, innermost first.
pub fn blocks_around(doc: &Node, pos: usize) -> Vec<BlockAncestor> {
    let clamped = pos.min(doc.content().size());
    let Ok(rp) = doc.resolve(clamped) else {
        return Vec::new();
    };
    if rp.depth == 0 {
        return rp
            .node_after()
            .map(|node| {
                vec![BlockAncestor {
                    node_type: node.ty().name().to_owned(),
                    start: clamped,
                    depth: 1,
                }]
            })
            .unwrap_or_default();
    }
    let mut out = Vec::with_capacity(rp.depth);
    for depth in (1..=rp.depth).rev() {
        out.push(BlockAncestor {
            node_type: rp.node(depth).ty().name().to_owned(),
            start: rp.before(depth),
            depth,
        });
    }
    out
}

/// Resolved target of the hover block handle at a document position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandlePos {
    /// Start position of the block acted upon (a list item, a block inside a column, or a top-level block).
    pub start: usize,
    /// Start position of the outer margin anchor block (the block inside a column, or top-level block).
    pub top: usize,
    /// Enclosing `column` start position when the block lives inside a `columns` layout.
    pub column: Option<usize>,
}

/// Computes the block handle target for `pos`, respecting blocks nested inside a `column`,
/// individual list items (`listItem` / `taskItem`), and top-level blocks.
pub fn handle_target(doc: &Node, pos: usize) -> Option<HandlePos> {
    let around = blocks_around(doc, pos);
    let top = around.last()?;

    if let Some(col_idx) = around.iter().position(|b| b.node_type == "column") {
        let column_start = around[col_idx].start;
        if col_idx > 0 {
            let direct_in_col = &around[col_idx - 1];
            let list_item = around[..col_idx]
                .iter()
                .find(|b| is_list_item_type(&b.node_type));
            let start = list_item.map_or(direct_in_col.start, |b| b.start);
            return Some(HandlePos {
                start,
                top: direct_in_col.start,
                column: Some(column_start),
            });
        }
        return Some(HandlePos {
            start: top.start,
            top: top.start,
            column: Some(column_start),
        });
    }

    let list_item = around.iter().find(|b| is_list_item_type(&b.node_type));
    Some(HandlePos {
        start: list_item.map_or(top.start, |b| b.start),
        top: top.start,
        column: None,
    })
}

/// Position immediately after the block starting at `start`.
pub fn block_end(doc: &Node, start: usize) -> usize {
    doc.node_at(start)
        .map_or(start + 1, |node| start + node.node_size())
}

/// Sibling positions around a block starting at `start`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SiblingInfo {
    /// Start position of the immediately preceding sibling, if any.
    pub before: Option<usize>,
    /// Size (`node_size()`) of the immediately following sibling, if any.
    pub after: Option<usize>,
    /// Size (`node_size()`) of the block itself.
    pub size: usize,
    /// Content start position of the parent node.
    pub parent_start: usize,
    /// Content end position of the parent node.
    pub parent_end: usize,
    /// Zero-based child index inside the parent node.
    pub index: usize,
}

/// Computes sibling information for the block starting at `start`.
pub fn neighbors(doc: &Node, start: usize) -> Option<SiblingInfo> {
    if start > doc.content().size() {
        return None;
    }
    let rp = doc.resolve(start).ok()?;
    let node = rp.node_after()?;
    let parent = rp.parent();
    let index = rp.index(rp.depth);
    let parent_start = rp.start(rp.depth);
    let parent_end = rp.end(rp.depth);

    let before = if index > 0 {
        let mut pos = parent_start;
        for i in 0..(index - 1) {
            pos += parent.maybe_child(i)?.node_size();
        }
        Some(pos)
    } else {
        None
    };

    let size = node.node_size();
    let after = parent.maybe_child(index + 1).map(Node::node_size);

    Some(SiblingInfo {
        before,
        after,
        size,
        parent_start,
        parent_end,
        index,
    })
}

/// Position of the caret inside the first textblock of the block starting at `start`.
pub fn caret_into(doc: &Node, start: usize) -> usize {
    let Some(mut node) = doc.node_at(start) else {
        return start.min(doc.content().size());
    };
    if node.is_leaf() || node.is_text() {
        return start.min(doc.content().size());
    }
    let mut inside = start + 1;
    while !node.is_textblock() {
        let Some(first) = node.first_child().cloned() else {
            break;
        };
        if first.is_text() {
            break;
        }
        if first.is_leaf() {
            break;
        }
        inside += 1;
        node = first;
    }
    inside.min(doc.content().size())
}

/// Contiguous document range covered by a specific mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkRun {
    pub from: usize,
    pub to: usize,
}

/// Collects every contiguous run of text carrying `mark_name` (merging runs split by other marks).
pub fn mark_runs(doc: &Node, mark_name: &str) -> Vec<MarkRun> {
    fn walk(node: &Node, base_pos: usize, mark_name: &str, runs: &mut Vec<MarkRun>) {
        let mut pos = base_pos;
        for child in node.content().iter() {
            if let Some(text) = child.text() {
                let len = child.utf16_len();
                let _ = text;
                if child.marks().iter().any(|m| m.ty().name() == mark_name) {
                    if let Some(last) = runs.last_mut()
                        && last.to == pos
                    {
                        last.to = pos + len;
                    } else {
                        runs.push(MarkRun {
                            from: pos,
                            to: pos + len,
                        });
                    }
                }
            } else if !child.is_leaf() {
                walk(child, pos + 1, mark_name, runs);
            }
            pos += child.node_size();
        }
    }

    let mut runs = Vec::new();
    walk(doc, 0, mark_name, &mut runs);
    runs
}

/// Finds the first pair of adjacent sibling lists of the same kind anywhere in `doc` and returns
/// the boundary position between them (`first_end == second_start`).
fn find_adjacent_list_boundary(node: &Node, content_start: usize) -> Option<usize> {
    let mut pos = content_start;
    let count = node.child_count();
    for i in 0..count {
        let child = node.maybe_child(i)?;
        let child_size = child.node_size();
        if i + 1 < count
            && let Some(next) = node.maybe_child(i + 1)
            && is_list_type(child.ty().name())
            && child.ty().name() == next.ty().name()
        {
            return Some(pos + child_size);
        }
        if !child.is_text()
            && !child.is_leaf()
            && !child.is_textblock()
            && let Some(found) = find_adjacent_list_boundary(child, pos + 1)
        {
            return Some(found);
        }
        pos += child_size;
    }
    None
}

/// Merges any adjacent sibling lists of the same kind (`bulletList`, `orderedList`, `taskList`)
/// throughout the document (top-level and nested inside columns/callouts/toggles).
///
/// Returns `true` if at least one pair of lists was joined.
pub fn join_adjacent_lists(session: &EditorSession) -> bool {
    let mut joined_any = false;
    for _ in 0..8 {
        let state = session.state();
        let Some(boundary) = find_adjacent_list_boundary(state.doc(), 0) else {
            break;
        };
        if boundary == 0 || boundary >= state.doc().content().size() {
            break;
        }
        let mut tr = state.tr();
        let ok = tr.join(boundary, 1).is_ok() || tr.delete(boundary - 1, boundary + 1).is_ok();
        if !ok || !tr.doc_changed() {
            break;
        }
        if session.dispatch(tr).is_err() {
            break;
        }
        joined_any = true;
    }
    joined_any
}

/// Plain text representation of `node` (used for drag-ghost previews).
pub fn plain_text(node: &Node) -> String {
    if let Some(t) = node.text() {
        return t.to_owned();
    }
    let mut parts = Vec::new();
    for child in node.content().iter() {
        let s = plain_text(child);
        if !s.is_empty() {
            parts.push(s);
        }
    }
    parts.join(" ")
}

/// Structural info for a `toggle` block in the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToggleInfo {
    /// Start position of the `toggle` node.
    pub pos: usize,
    /// Start position of its `toggleBody` child node.
    pub body_pos: usize,
    /// Whether `toggleBody`'s `open` attribute is currently `true`.
    pub open: bool,
}

/// Collects every `toggle` block in `doc` (including nested toggles inside columns, callouts,
/// or other toggles).
pub fn collect_toggles(doc: &Node) -> Vec<ToggleInfo> {
    fn walk(node: &Node, content_start: usize, out: &mut Vec<ToggleInfo>) {
        let mut pos = content_start;
        for child in node.content().iter() {
            if child.ty().name() == "toggle"
                && let (Some(title), Some(body)) = (child.maybe_child(0), child.maybe_child(1))
            {
                let body_pos = pos + 1 + title.node_size();
                let open = body.attrs().get("open").and_then(Value::as_bool) != Some(false);
                out.push(ToggleInfo {
                    pos,
                    body_pos,
                    open,
                });
            }
            if !child.is_text() && !child.is_leaf() {
                walk(child, pos + 1, out);
            }
            pos += child.node_size();
        }
    }

    let mut out = Vec::new();
    walk(doc, 0, &mut out);
    out
}

// --- ClickUp 12-column layout helpers ----------------------------------------

/// Structural info for a single `column` inside a `columns` row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnInfo {
    /// Start position of the `column` node.
    pub pos: usize,
    /// `node_size()` of the `column` node.
    pub size: usize,
    /// Quantized width weight (`8..=100`).
    pub width: u32,
    /// Zero-based index inside its parent `columns` node.
    pub index: usize,
}

/// Structural info for a `columns` row and all of its child columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnsRowInfo {
    /// Start position of the `columns` node.
    pub pos: usize,
    /// `node_size()` of the `columns` node.
    pub size: usize,
    /// Ordered child columns.
    pub columns: Vec<ColumnInfo>,
}

fn read_column_width(col: &Node, fallback: u32) -> u32 {
    col.attrs()
        .get("width")
        .and_then(Value::as_u64)
        .map_or(fallback, |w| (w as u32).clamp(MIN_COLUMN_WIDTH, 100))
}

/// Returns metadata for every `column` child of the `columns` node starting at `columns_pos`.
pub fn columns_info(doc: &Node, columns_pos: usize) -> Vec<ColumnInfo> {
    let Some(row) = doc.node_at(columns_pos) else {
        return Vec::new();
    };
    if row.ty().name() != "columns" {
        return Vec::new();
    }
    let count = row.child_count();
    let fallback = if count > 0 {
        (100 / count as u32).max(MIN_COLUMN_WIDTH)
    } else {
        50
    };
    let mut out = Vec::with_capacity(count);
    let mut pos = columns_pos + 1;
    for (index, child) in row.content().iter().enumerate() {
        let size = child.node_size();
        if child.ty().name() == "column" {
            out.push(ColumnInfo {
                pos,
                size,
                width: read_column_width(child, fallback),
                index,
            });
        }
        pos += size;
    }
    out
}

/// Collects every `columns` row in `doc` (including nested rows).
pub fn collect_columns_rows(doc: &Node) -> Vec<ColumnsRowInfo> {
    fn walk(doc: &Node, node: &Node, content_start: usize, out: &mut Vec<ColumnsRowInfo>) {
        let mut pos = content_start;
        for child in node.content().iter() {
            if child.ty().name() == "columns" {
                let columns = columns_info(doc, pos);
                out.push(ColumnsRowInfo {
                    pos,
                    size: child.node_size(),
                    columns,
                });
            }
            if !child.is_text() && !child.is_leaf() {
                walk(doc, child, pos + 1, out);
            }
            pos += child.node_size();
        }
    }

    let mut out = Vec::new();
    walk(doc, doc, 0, &mut out);
    out
}

/// Finds the innermost `(columns_pos, column_index)` enclosing `pos`, if any.
pub fn find_columns_around(doc: &Node, pos: usize) -> Option<(usize, usize)> {
    let around = blocks_around(doc, pos);
    let col = around.iter().find(|b| b.node_type == "column")?;
    let row = around
        .iter()
        .find(|b| b.node_type == "columns" && b.depth < col.depth)?;
    let cols = columns_info(doc, row.start);
    let col_idx = cols.iter().find(|c| c.pos == col.start)?.index;
    Some((row.start, col_idx))
}

/// Computes `count` integer column widths that sum strictly to `100` (clamping `count` to
/// `1..=MAX_COLUMNS`; returns empty for `0`).
pub fn redistribute_columns_evenly(count: usize) -> Vec<u32> {
    if count == 0 {
        return Vec::new();
    }
    let n = count.min(MAX_COLUMNS);
    let base = (100 / n) as u32;
    let rem = 100 % n;
    (0..n)
        .map(|i| if i < rem { base + 1 } else { base })
        .collect()
}

/// Snaps a dragged split between two adjacent columns whose combined width is `pair_total_pct`.
///
/// Snaps within `±2%` to any 12-column grid boundary (`8, 17, 25, 33, 42, 50, 58, 67, 75, 83, 92`)
/// or the equal split (`pair_total_pct / 2`), clamped to
/// `[MIN_COLUMN_WIDTH, pair_total_pct - MIN_COLUMN_WIDTH]`.
pub fn snap_column_split(raw_left_pct: u32, pair_total_pct: u32) -> (u32, u32) {
    if pair_total_pct <= MIN_COLUMN_WIDTH * 2 {
        let half = pair_total_pct / 2;
        return (half.max(1), pair_total_pct.saturating_sub(half.max(1)));
    }
    let min_left = MIN_COLUMN_WIDTH;
    let max_left = pair_total_pct.saturating_sub(MIN_COLUMN_WIDTH);
    let clamped = raw_left_pct.clamp(min_left, max_left);

    let equal_low = pair_total_pct / 2;
    let equal_high = pair_total_pct.div_ceil(2);

    let mut best = clamped;
    let mut best_dist = COLUMN_SNAP_THRESHOLD + 1;

    for &stop in COLUMN_SNAP_STOPS
        .iter()
        .chain([equal_low, equal_high].iter())
    {
        if stop < min_left || stop > max_left {
            continue;
        }
        let dist = clamped.abs_diff(stop);
        if dist <= COLUMN_SNAP_THRESHOLD && dist < best_dist {
            best_dist = dist;
            best = stop;
        }
    }

    (best, pair_total_pct.saturating_sub(best))
}

fn make_empty_column(schema: &nsh_base::rich_editor::model::Schema, width: u32) -> Option<Node> {
    let para = schema
        .node("paragraph", None, Fragment::empty(), Vec::new())
        .ok()?;
    let mut attrs = Attrs::new();
    attrs.insert("width".into(), Value::from(width));
    schema
        .node("column", Some(attrs), Fragment::from(para), Vec::new())
        .ok()
}

/// Inserts a new empty column at `insert_idx` (`0..=current_count`) in the `columns` row at
/// `columns_pos`, enforcing `<= MAX_COLUMNS` and redistributing widths evenly in one undoable
/// transaction.
pub fn add_column_at(session: &EditorSession, columns_pos: usize, insert_idx: usize) -> bool {
    let state = session.state();
    let doc = state.doc();
    let Some(row) = doc.node_at(columns_pos) else {
        return false;
    };
    if row.ty().name() != "columns" {
        return false;
    }
    let cols = columns_info(doc, columns_pos);
    let count = cols.len();
    if count == 0 || count >= MAX_COLUMNS {
        return false;
    }
    let insert_idx = insert_idx.min(count);
    let new_widths = redistribute_columns_evenly(count + 1);
    let Some(&new_col_width) = new_widths.get(insert_idx) else {
        return false;
    };
    let Some(new_col) = make_empty_column(state.schema(), new_col_width) else {
        return false;
    };

    let insert_pos = if insert_idx < count {
        cols[insert_idx].pos
    } else {
        cols[count - 1].pos + cols[count - 1].size
    };

    let mut tr = state.tr();
    close_history(&mut tr);
    // Update existing columns' widths first (set_node_attribute does not shift positions).
    for (old_idx, col) in cols.iter().enumerate() {
        let target_idx = if old_idx >= insert_idx {
            old_idx + 1
        } else {
            old_idx
        };
        if let Some(&w) = new_widths.get(target_idx)
            && tr
                .set_node_attribute(col.pos, "width", Value::from(w))
                .is_err()
        {
            return false;
        }
    }
    if tr.insert_node(insert_pos, new_col).is_err() {
        return false;
    }
    let caret = caret_into(tr.doc(), insert_pos);
    tr.set_selection(TextSelection::create(tr.doc(), caret, None));
    tr.scroll_into_view();
    session.dispatch(tr).is_ok()
}

/// Deletes column `col_idx` from the `columns` row at `columns_pos`.
///
/// When deleting reduces a 2-column row to 1 column, the surviving column's blocks are **unwrapped**
/// directly into the parent in a single undoable transaction (undo restores the 2-column row).
pub fn delete_column_at(session: &EditorSession, columns_pos: usize, col_idx: usize) -> bool {
    let state = session.state();
    let doc = state.doc();
    let Some(row) = doc.node_at(columns_pos) else {
        return false;
    };
    if row.ty().name() != "columns" {
        return false;
    }
    let cols = columns_info(doc, columns_pos);
    let count = cols.len();
    if col_idx >= count {
        return false;
    }

    let mut tr = state.tr();
    close_history(&mut tr);
    if count <= 2 {
        let row_end = columns_pos + row.node_size();
        if count == 2 {
            let survivor_idx = if col_idx == 0 { 1 } else { 0 };
            let Some(survivor) = row.maybe_child(survivor_idx) else {
                return false;
            };
            let blocks = survivor.content().clone();
            if tr.replace_with(columns_pos, row_end, blocks).is_err() {
                return false;
            }
            let caret = caret_into(tr.doc(), columns_pos);
            tr.set_selection(TextSelection::create(tr.doc(), caret, None));
        } else if tr.delete(columns_pos, row_end).is_err() {
            return false;
        }
        tr.scroll_into_view();
        return session.dispatch(tr).is_ok();
    }

    let new_widths = redistribute_columns_evenly(count - 1);
    let mut new_i = 0usize;
    for (idx, col) in cols.iter().enumerate() {
        if idx == col_idx {
            continue;
        }
        if let Some(&w) = new_widths.get(new_i)
            && tr
                .set_node_attribute(col.pos, "width", Value::from(w))
                .is_err()
        {
            return false;
        }
        new_i += 1;
    }

    let target = cols[col_idx];
    if tr.delete(target.pos, target.pos + target.size).is_err() {
        return false;
    }
    let focus_pos = target.pos.min(tr.doc().content().size());
    let caret = caret_into(tr.doc(), focus_pos.saturating_sub(1).max(columns_pos + 1));
    tr.set_selection(TextSelection::create(tr.doc(), caret, None));
    tr.scroll_into_view();
    session.dispatch(tr).is_ok()
}

/// Moves column `from_idx` to `to_idx` inside the `columns` row at `columns_pos`, preserving each
/// column's width and child blocks in one undoable transaction.
pub fn move_column(
    session: &EditorSession,
    columns_pos: usize,
    from_idx: usize,
    to_idx: usize,
) -> bool {
    let state = session.state();
    let doc = state.doc();
    let Some(row) = doc.node_at(columns_pos) else {
        return false;
    };
    if row.ty().name() != "columns" {
        return false;
    }
    let count = row.child_count();
    if from_idx >= count || to_idx >= count || from_idx == to_idx {
        return false;
    }

    let mut children: Vec<Node> = row.content().iter().cloned().collect();
    let moved = children.remove(from_idx);
    children.insert(to_idx, moved);

    let mut tr = state.tr();
    close_history(&mut tr);
    let inner_from = columns_pos + 1;
    let inner_to = columns_pos + row.node_size() - 1;
    if tr
        .replace_with(inner_from, inner_to, Fragment::from(children))
        .is_err()
    {
        return false;
    }

    // Place caret inside the moved column at its new index.
    let new_cols = columns_info(tr.doc(), columns_pos);
    if let Some(moved_col) = new_cols.get(to_idx) {
        let caret = caret_into(tr.doc(), moved_col.pos);
        tr.set_selection(TextSelection::create(tr.doc(), caret, None));
    }
    tr.scroll_into_view();
    session.dispatch(tr).is_ok()
}

/// Duplicates column `col_idx` right after itself inside the `columns` row at `columns_pos`,
/// enforcing `<= MAX_COLUMNS` and redistributing widths evenly in one undoable transaction.
pub fn duplicate_column(session: &EditorSession, columns_pos: usize, col_idx: usize) -> bool {
    let state = session.state();
    let doc = state.doc();
    let Some(row) = doc.node_at(columns_pos) else {
        return false;
    };
    if row.ty().name() != "columns" {
        return false;
    }
    let cols = columns_info(doc, columns_pos);
    let count = cols.len();
    if col_idx >= count || count >= MAX_COLUMNS {
        return false;
    }
    let Some(source_node) = row.maybe_child(col_idx) else {
        return false;
    };
    let insert_idx = col_idx + 1;
    let new_widths = redistribute_columns_evenly(count + 1);
    let Some(&dup_width) = new_widths.get(insert_idx) else {
        return false;
    };

    let mut dup_attrs = source_node.attrs().clone();
    dup_attrs.insert("width".into(), Value::from(dup_width));
    let Ok(dup_node) = state.schema().node(
        "column",
        Some(dup_attrs),
        source_node.content().clone(),
        Vec::new(),
    ) else {
        return false;
    };

    let insert_pos = cols[col_idx].pos + cols[col_idx].size;
    let mut tr = state.tr();
    close_history(&mut tr);
    for (old_idx, col) in cols.iter().enumerate() {
        let target_idx = if old_idx >= insert_idx {
            old_idx + 1
        } else {
            old_idx
        };
        if let Some(&w) = new_widths.get(target_idx)
            && tr
                .set_node_attribute(col.pos, "width", Value::from(w))
                .is_err()
        {
            return false;
        }
    }
    if tr.insert_node(insert_pos, dup_node).is_err() {
        return false;
    }
    let caret = caret_into(tr.doc(), insert_pos);
    tr.set_selection(TextSelection::create(tr.doc(), caret, None));
    tr.scroll_into_view();
    session.dispatch(tr).is_ok()
}

/// Redistributes all columns in the `columns` row at `columns_pos` to equal widths summing to 100
/// in one undoable transaction.
pub fn distribute_columns(session: &EditorSession, columns_pos: usize) -> bool {
    let state = session.state();
    let cols = columns_info(state.doc(), columns_pos);
    if cols.is_empty() {
        return false;
    }
    let widths = redistribute_columns_evenly(cols.len());
    let mut tr = state.tr();
    close_history(&mut tr);
    let mut changed = false;
    for (col, &w) in cols.iter().zip(widths.iter()) {
        if col.width != w {
            if tr
                .set_node_attribute(col.pos, "width", Value::from(w))
                .is_err()
            {
                return false;
            }
            changed = true;
        }
    }
    if !changed {
        return true;
    }
    session.dispatch(tr).is_ok()
}

/// Resizes an adjacent pair of columns `(left_idx, left_idx + 1)` in the `columns` row at
/// `columns_pos` in one undoable transaction.
pub fn resize_column_pair(
    session: &EditorSession,
    columns_pos: usize,
    left_idx: usize,
    new_left_w: u32,
    new_right_w: u32,
) -> bool {
    if new_left_w < MIN_COLUMN_WIDTH
        || new_right_w < MIN_COLUMN_WIDTH
        || new_left_w > 100
        || new_right_w > 100
    {
        return false;
    }
    let state = session.state();
    let cols = columns_info(state.doc(), columns_pos);
    let (Some(left), Some(right)) = (cols.get(left_idx), cols.get(left_idx + 1)) else {
        return false;
    };
    if left.width == new_left_w && right.width == new_right_w {
        return true;
    }
    let mut tr = state.tr();
    close_history(&mut tr);
    if tr
        .set_node_attribute(left.pos, "width", Value::from(new_left_w))
        .is_err()
    {
        return false;
    }
    if tr
        .set_node_attribute(right.pos, "width", Value::from(new_right_w))
        .is_err()
    {
        return false;
    }
    session.dispatch(tr).is_ok()
}
