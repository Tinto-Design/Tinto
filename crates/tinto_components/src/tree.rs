//! `Tree`: Tinto's cross-platform virtualized tree view with chevron-only expand/collapse by
//! default, full WAI-ARIA keyboard navigation, typeahead, and Tinto theme role styling.
//!
//! - **The model**: `items` are flattened depth-first into [`Flat`] once per change, expanded
//!   folder indices are stored in [`Open`], and the currently visible rows are computed into
//!   [`Shown`], skipping collapsed subtrees whole.
//! - **Virtualization**: rows render inside a [`nsh_core::element::list`] with [`ListViewport::Parent`]
//!   inside a scroll view, so only rows near the viewport are mounted and children of collapsed
//!   folders are never created.
//! - **Interaction**: by default (`expandOnPress: false`), pressing a row's body selects it (and
//!   a double press fires `onAction`) without toggling expand/collapse; pressing the folder's
//!   dedicated chevron button (`testID="tree-toggle-<id>"`) toggles expand/collapse without
//!   changing selection. Full WAI-ARIA keyboard navigation (Up/Down/Left/Right/Home/End/Return/
//!   Space, respecting RTL) and letter/digit typeahead remain active while focused. Pressing empty
//!   space below the rows emits `onPressEmpty`.

use std::borrow::Cow;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::time::Duration;

pub use nsh_base::SelectValue;
use nsh_core::AccessibilityState;
use nsh_core::element::{LayoutTransition, Spring, Typography, layout_rtl};
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use nsh_core::time::{Instant, now};

use crate::theme::{ComponentSize, neutral, use_tinto_look};

/// How many signals a tracked node (selection, keyboard cursor) is spread across by `node % LIT`
/// so moving selection only notifies the rows sharing a bucket with the previous or next node.
const LIT: usize = 32;

/// A row counts as in view when at least this fraction of it is visible.
const IN_VIEW: Percentage = Percentage(0.995);

/// Sentinel parent index for top-level nodes.
const ROOT: u32 = u32::MAX;

/// How long typeahead keeps typed characters before starting a new prefix.
const TYPEAHEAD_RESET: Duration = Duration::from_millis(1000);

/// Keys bound for letter/digit typeahead while the tree is focused.
const TYPEAHEAD_KEYS: [&str; 36] = [
    "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s",
    "t", "u", "v", "w", "x", "y", "z", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
];

/// An item in a [`Tree`], optionally containing nested child items.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct TreeItem {
    /// Stable identifier used in `expanded`, `selected`, row/toggle test IDs, and events. Must be
    /// unique across the tree.
    pub id: SharedString,
    /// Label text displayed in the row (unless `renderItem` draws it), announced to screen
    /// readers, and matched by typeahead.
    pub label: SharedString,
    /// Nested child items under this item, in order. When non-empty, the item is a folder that can
    /// expand and collapse.
    #[prop(default)]
    pub children: Vec<TreeItem>,
    /// Disables this item so it cannot be selected, expanded, collapsed, or activated.
    #[prop(default)]
    pub disabled: bool,
}

impl TreeItem {
    /// Creates an enabled tree item with `id` and `label`.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            children: Vec::new(),
            disabled: false,
        }
    }

    /// Appends one child item under this item.
    pub fn child(mut self, child: TreeItem) -> Self {
        self.children.push(child);
        self
    }

    /// Appends multiple child items under this item.
    pub fn children(mut self, children: impl IntoIterator<Item = TreeItem>) -> Self {
        self.children.extend(children);
        self
    }

    /// Sets whether this item is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Row metadata passed to [`TreeProps::render_item`] for each visible item.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct TreeEntry {
    /// The item's unique `id`.
    pub id: SharedString,
    /// The item's display `label`.
    pub label: SharedString,
    /// Nesting depth of the item (`0` at the top level, `1` for its direct children, and so on).
    pub depth: u32,
    /// Whether the item has child items and renders a disclosure chevron.
    pub folder: bool,
    /// Whether this folder item is currently expanded (`false` for leaf items).
    pub expanded: bool,
    /// Whether this item is disabled.
    pub disabled: bool,
}

/// The props of [`Tree`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct TreeProps {
    /// Top-level tree items, each optionally containing nested `children`.
    #[prop(default)]
    pub items: Prop<Vec<TreeItem>>,
    /// Controlled list of expanded folder `id`s; omit to let the tree manage its own expansion.
    pub expanded: Prop<Option<Vec<SharedString>>>,
    /// Initial expanded folder `id`s when `expanded` is not controlled.
    #[prop(default)]
    pub default_expanded: Prop<Vec<SharedString>>,
    /// Controlled selected item `id` (`null` for none); omit to let the tree manage its own
    /// selection.
    #[prop(default)]
    pub selected: Prop<SelectValue>,
    /// Initial selected item `id` when `selected` is not controlled.
    pub default_selected: Prop<Option<SharedString>>,
    /// When `false` (default), pressing a row only selects it and only clicking the chevron
    /// toggles expand/collapse. Set `true` to also toggle folders on row press.
    #[prop(default)]
    pub expand_on_press: Prop<bool>,
    /// Row density and typography size: `small` for compact sidebars, `default` for standard
    /// lists, `large` for touch layouts.
    #[prop(default)]
    pub size: Prop<ComponentSize>,
    /// Disables the entire tree so no item takes presses, keyboard navigation, or focus.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Animates rows moving after an expand or collapse with a critically damped layout spring
    /// (off by default, and disabled when reduced motion is active).
    #[prop(default)]
    pub reveal: Prop<bool>,
    /// Accessible name read by screen readers for the tree region.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Optional custom renderer for row content beside the built-in disclosure chevron.
    pub render_item: Prop<Option<Renderer<TreeEntry>>>,
    /// Optional header element displayed above the rows inside the scroll container.
    pub header: Prop<Option<Slot>>,
    /// Optional empty-state element displayed when no items are present.
    pub empty: Prop<Option<Slot>>,
}

/// The events of [`Tree`].
#[derive(Debug, Clone, PartialEq, Event)]
pub enum TreeEvent {
    /// The set of expanded folder `id`s changed.
    #[args(expanded)]
    ExpandedChange(Vec<SharedString>),
    /// The selected item changed to `selected`.
    #[args(selected)]
    SelectedChange(SharedString),
    /// The folder item `id` was expanded.
    #[args(id)]
    Expand(SharedString),
    /// The folder item `id` was collapsed.
    #[args(id)]
    Collapse(SharedString),
    /// The user activated item `id` via double-press or pressing Return on a leaf item.
    #[args(id)]
    Action(SharedString),
    /// The user pressed empty space inside the tree's scroll viewport outside any row.
    PressEmpty,
}

/// Imperative methods exposed on a [`Tree`] ref.
pub struct TreeApi {
    focus: ElementRef,
    reveal: Rc<dyn Fn(&str) -> bool>,
}

#[methods]
impl TreeApi {
    /// Moves keyboard focus to the tree root.
    pub fn focus(&self) {
        self.focus.focus();
    }

    /// Expands any collapsed ancestors of `id` and scrolls its row into view.
    pub fn reveal_item(&self, id: String) {
        let _ = (self.reveal)(&id);
    }
}

/// A flattened tree node.
#[derive(Debug)]
struct Node {
    id: SharedString,
    label: SharedString,
    parent: u32,
    depth: u32,
    end: u32,
    disabled: bool,
    key: u64,
}

impl Node {
    fn folder(&self, at: usize) -> bool {
        self.end as usize > at + 1
    }
}

/// Depth-first flattened representation of `items`, built once per `items` change.
#[derive(Debug, Default)]
struct Flat {
    nodes: Vec<Node>,
    index: HashMap<SharedString, u32>,
}

impl Flat {
    fn new(items: &[TreeItem]) -> Self {
        let mut flat = Self::default();
        flat.push(items, ROOT, 0);
        flat
    }

    fn push(&mut self, items: &[TreeItem], parent: u32, depth: u32) {
        for item in items {
            let at = self.nodes.len() as u32;
            self.nodes.push(Node {
                id: item.id.clone(),
                label: item.label.clone(),
                parent,
                depth,
                end: at + 1,
                disabled: item.disabled,
                key: hash(&item.id),
            });
            self.index.entry(item.id.clone()).or_insert(at);
            self.push(&item.children, at, depth + 1);
            self.nodes[at as usize].end = self.nodes.len() as u32;
        }
    }

    fn find(&self, id: &str) -> Option<usize> {
        self.index.get(id).map(|&n| n as usize)
    }

    fn parent(&self, node: usize) -> Option<usize> {
        let parent = self.nodes.get(node)?.parent;
        (parent != ROOT).then_some(parent as usize)
    }

    fn folder(&self, node: usize) -> bool {
        self.nodes.get(node).is_some_and(|n| n.folder(node))
    }

    fn enabled(&self, node: usize) -> bool {
        self.nodes.get(node).is_some_and(|n| !n.disabled)
    }

    fn id(&self, node: usize) -> Option<SharedString> {
        self.nodes.get(node).map(|n| n.id.clone())
    }

    fn ancestors(&self, node: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.parent(node), move |&n| self.parent(n))
    }

    fn children(&self, node: usize) -> impl Iterator<Item = usize> + '_ {
        let end = self.nodes.get(node).map_or(0, |n| n.end as usize);
        std::iter::successors(Some(node + 1).filter(|&c| c < end), move |&c| {
            Some(self.nodes[c].end as usize).filter(|&n| n < end)
        })
    }

    fn open(&self, ids: &[SharedString]) -> Open {
        let mut open: Vec<u32> = ids
            .iter()
            .filter_map(|id| self.find(id))
            .filter(|&n| self.folder(n))
            .map(|n| n as u32)
            .collect();
        open.sort_unstable();
        open.dedup();
        Open(open)
    }

    fn entry(&self, node: usize, expanded: bool) -> Option<TreeEntry> {
        let n = self.nodes.get(node)?;
        let folder = n.folder(node);
        Some(TreeEntry {
            id: n.id.clone(),
            label: n.label.clone(),
            depth: n.depth,
            folder,
            expanded: folder && expanded,
            disabled: n.disabled,
        })
    }
}

#[derive(Clone)]
struct Flatted(Rc<Flat>);

impl PartialEq for Flatted {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

fn hash(value: &impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

/// Sorted indices of expanded folder nodes.
#[derive(Debug, Default, PartialEq)]
struct Open(Vec<u32>);

impl Open {
    fn contains(&self, node: usize) -> bool {
        self.0.binary_search(&(node as u32)).is_ok()
    }
}

/// Case-folded prefix check for typeahead.
fn starts_folded(label: &str, prefix: &str) -> bool {
    let mut label = label.chars().flat_map(char::to_lowercase);
    prefix.chars().all(|c| label.next() == Some(c))
}

/// Visible rows in display order, skipping collapsed subtrees.
#[derive(Debug, Default, PartialEq)]
struct Shown {
    rows: Vec<u32>,
    keys: Vec<u64>,
}

/// Selection movement direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Next,
    Previous,
    First,
    Last,
}

impl Shown {
    fn new(flat: &Flat, open: &Open) -> Self {
        let mut shown = Self::default();
        let mut expanded = open.0.iter().map(|&n| n as usize).peekable();
        let mut at = 0;
        while at < flat.nodes.len() {
            let node = &flat.nodes[at];
            shown.rows.push(at as u32);
            shown.keys.push(node.key);
            while expanded.next_if(|&n| n < at).is_some() {}
            at = if expanded.peek() == Some(&at) {
                at + 1
            } else {
                node.end as usize
            };
        }
        shown
    }

    fn row_of(&self, node: usize) -> Option<usize> {
        self.rows.binary_search(&(node as u32)).ok()
    }

    fn row_near(&self, flat: &Flat, node: usize) -> Option<usize> {
        self.row_of(node)
            .or_else(|| flat.ancestors(node).find_map(|n| self.row_of(n)))
    }

    fn step(&self, flat: &Flat, from: Option<usize>, by: Step) -> Option<usize> {
        let count = self.rows.len();
        let node_at = |r: usize| self.rows[r] as usize;
        let enabled = |r: &usize| flat.enabled(node_at(*r));
        let at = from.and_then(|f| self.row_near(flat, f));
        let row = match (by, at) {
            (Step::First, _) | (Step::Next, None) => (0..count).find(enabled),
            (Step::Last, _) | (Step::Previous, None) => (0..count).rev().find(enabled),
            (Step::Next, Some(r)) => (1..=count).map(|k| (r + k) % count).find(enabled),
            (Step::Previous, Some(r)) => (1..=count).map(|k| (r + count - k) % count).find(enabled),
        };
        row.map(node_at)
    }

    fn find_typed(&self, flat: &Flat, from: Option<usize>, typed: &str) -> Option<usize> {
        let mut chars = typed.chars();
        let first = chars.next()?;
        let repeated = chars.all(|c| c == first);
        let prefix = if repeated {
            &typed[..first.len_utf8()]
        } else {
            typed
        };
        let count = self.rows.len();
        let start = match from.and_then(|f| self.row_near(flat, f)) {
            Some(r) if repeated => r + 1,
            Some(r) => r,
            None => 0,
        };
        (0..count)
            .map(|k| self.rows[(start + k) % count] as usize)
            .find(|&n| flat.enabled(n) && starts_folded(&flat.nodes[n].label, prefix))
    }

    fn cursor(&self, flat: &Flat, selected: Option<usize>) -> Option<usize> {
        selected
            .and_then(|n| self.row_near(flat, n))
            .map(|r| self.rows[r] as usize)
            .or_else(|| self.step(flat, None, Step::First))
    }
}

/// Lightweight local typeahead character buffer that resets after a brief pause.
#[derive(Debug, Default)]
struct Typeahead {
    typed: String,
    at: Option<Instant>,
}

impl Typeahead {
    fn push(&mut self, c: char, at: Instant) -> &str {
        if self
            .at
            .is_none_or(|last| at.duration_since(last) > TYPEAHEAD_RESET)
        {
            self.typed.clear();
        }
        self.at = Some(at);
        self.typed.extend(c.to_lowercase());
        &self.typed
    }
}

/// Trades `left` and `right` in right-to-left layouts.
fn directed(keystroke: &str, rtl: bool) -> Cow<'_, str> {
    if !rtl {
        return Cow::Borrowed(keystroke);
    }
    match keystroke {
        "left" => Cow::Borrowed("right"),
        "right" => Cow::Borrowed("left"),
        _ => Cow::Borrowed(keystroke),
    }
}

/// Binds letter and digit typeahead keys while `active` holds.
fn bind_typeahead(active: impl Fn() -> bool + 'static, typed: Rc<dyn Fn(char)>) {
    let active = computed(active);
    effect(move || {
        if !active.get() {
            return;
        }
        for key in TYPEAHEAD_KEYS {
            let typed = typed.clone();
            on_key_with(
                key,
                KeyOptions {
                    when: When::NotEditing,
                    repeat: false,
                    ..Default::default()
                },
                move |key| {
                    if let Some(c) = key.chars().next() {
                        typed(c);
                    }
                },
            );
        }
    });
}

#[derive(Clone, Copy)]
struct Expanded {
    controlled: Prop<Option<Vec<SharedString>>>,
    own: Signal<Vec<SharedString>>,
}

impl Expanded {
    fn with<R>(self, f: impl FnOnce(&[SharedString]) -> R) -> R {
        match self.controlled.get() {
            Some(ids) => f(&ids),
            None => self.own.with(|ids| f(ids)),
        }
    }

    fn get_untracked(self) -> Vec<SharedString> {
        self.controlled
            .get_untracked()
            .unwrap_or_else(|| self.own.get_untracked())
    }

    fn change(self, ids: Vec<SharedString>) {
        if self.controlled.get_untracked().is_none() {
            self.own.set(ids);
        }
    }
}

#[derive(Clone, Copy)]
struct Selected {
    controlled: Prop<SelectValue>,
    own: Signal<Option<SharedString>>,
}

impl Selected {
    fn get(self) -> Option<SharedString> {
        match self.controlled.get() {
            SelectValue::Uncontrolled => self.own.get(),
            SelectValue::Controlled(id) => id,
        }
    }

    fn get_untracked(self) -> Option<SharedString> {
        match self.controlled.get_untracked() {
            SelectValue::Uncontrolled => self.own.get_untracked(),
            SelectValue::Controlled(id) => id,
        }
    }

    fn choose(self, id: SharedString) -> bool {
        if self.get_untracked().as_ref() == Some(&id) {
            return false;
        }
        if self.controlled.get_untracked() == SelectValue::Uncontrolled {
            self.own.set(Some(id));
        }
        true
    }
}

/// Spreads a single tracked node index across [`LIT`] signals to keep row notifications O(1).
#[derive(Clone, Copy)]
struct Lit(Stored<[Signal<Option<usize>>; LIT]>);

impl Lit {
    fn following(node: Memo<Option<usize>>) -> Self {
        let lit = Self(stored(std::array::from_fn::<_, LIT, _>(|_| signal(None))));
        let was = stored(None::<usize>);
        effect(move || {
            let now = node.get();
            untracked(|| {
                let before = was.replace(now);
                if before == now {
                    return;
                }
                batch(|| {
                    if let Some(n) = before {
                        lit.of(n).set(None);
                    }
                    if let Some(n) = now {
                        lit.of(n).set(Some(n));
                    }
                });
            });
        });
        lit
    }

    fn of(self, node: usize) -> Signal<Option<usize>> {
        self.0.with(|lit| lit[node % LIT])
    }

    fn is(self, node: usize) -> bool {
        self.of(node).get() == Some(node)
    }
}

#[derive(Clone)]
struct TreeModel {
    flat: Memo<Flatted>,
    open: Memo<Rc<Open>>,
    shown: Memo<Shown>,
    selected: Lit,
    cursor: Lit,
    focused: Signal<bool>,
    disabled: Prop<bool>,
    a11y: Signal<Option<usize>>,
    look: Memo<TreeLook>,
    render_item: Prop<Option<Renderer<TreeEntry>>>,
    press: Rc<dyn Fn(usize, u32)>,
    toggle: Rc<dyn Fn(usize)>,
}

/// A cross-platform virtualized tree view for hierarchical items.
///
/// Renders only visible rows inside a scroll viewport, supports controlled or uncontrolled
/// `expanded` and `selected` states, defaults to chevron-only expand/collapse
/// (`expandOnPress: false`), provides WAI-ARIA keyboard navigation and typeahead, and styles
/// exclusively from Tinto theme roles.
///
/// # Rust
///
/// ```no_run
/// use nsh_core::prelude::*;
/// use tinto_components::tree::{TreeItem, tree};
///
/// let _ = tree()
///     .items(vec![
///         TreeItem::new("src", "src").child(TreeItem::new("src/lib.rs", "lib.rs")),
///         TreeItem::new("README.md", "README.md"),
///     ])
///     .default_expanded(vec![SharedString::new_static("src")]);
/// ```
#[component(methods = TreeApi)]
pub fn Tree(props: TreeProps, cx: Scope<TreeEvent>) -> impl IntoElement {
    let look = computed(move || TreeLook::of(props.size.get()));
    let expanded = Expanded {
        controlled: props.expanded,
        own: signal(props.default_expanded.get_untracked()),
    };
    let selected = Selected {
        controlled: props.selected,
        own: signal(props.default_selected.get_untracked()),
    };
    let flat = computed(move || Flatted(Rc::new(props.items.with(|items| Flat::new(items)))));
    let open = computed(move || {
        let flat = flat.get().0;
        expanded.with(|ids| Rc::new(flat.open(ids)))
    });
    let shown = computed(move || {
        let flat = flat.get().0;
        open.with(|open| Shown::new(&flat, open))
    });
    let current = computed(move || {
        let id = selected.get()?;
        flat.with(|f| f.0.find(&id))
    });
    let cursor = computed(move || {
        let node = current.get();
        flat.with(|f| shown.with(|s| s.cursor(&f.0, node)))
    });
    let lit_selected = Lit::following(current);
    let lit_cursor = Lit::following(cursor);
    let root = element_ref();
    let list = element_ref();
    let focused = signal(false);
    let a11y = signal(None::<usize>);

    effect(move || {
        flat.with(|_| ());
        untracked(|| a11y.set(None));
    });

    let visible = stored(None::<(usize, usize)>);
    let pending_row = stored(None::<usize>);
    let pending = stored(None::<SharedString>);
    let typeahead = stored(Typeahead::default());

    let scroll_to = move |row: usize, (first, last): (usize, usize)| {
        if (first..=last).contains(&row) {
            return;
        }
        let at = if row < first { 0.0 } else { 1.0 };
        list.scroll_to_index(row as u32, Percentage(at), px(0.0), false);
    };
    let bring = move |row: usize| match visible.get() {
        Some(v) => scroll_to(row, v),
        None => {
            pending_row.replace(Some(row));
        }
    };

    effect(move || {
        shown.with(|_| ());
        untracked(|| {
            let Some(id) = pending.replace(None) else {
                return;
            };
            let row = flat.with(|f| f.0.find(&id).and_then(|n| shown.with(|s| s.row_of(n))));
            if let Some(row) = row {
                bring(row);
            }
        });
    });

    let last_flat = stored(None::<Flatted>);
    effect(move || {
        let now = flat.get();
        open.with(|_| ());
        untracked(|| {
            let same = last_flat.with(|l| l.as_ref() == Some(&now));
            last_flat.replace(Some(now));
            if same && props.reveal.get() && !reduce_motion() {
                list.animate_layout(LayoutTransition::spring(Spring::new(180.0)));
            }
        });
    });

    let set_open = move |node: usize, next: bool| {
        let (id, folder) = flat.with_untracked(|f| (f.0.id(node), f.0.folder(node)));
        let Some(id) = id.filter(|_| folder) else {
            return;
        };
        if open.with_untracked(|o| o.contains(node)) == next {
            return;
        }
        let mut ids = expanded.get_untracked();
        let before = ids.len();
        if next {
            if !ids.contains(&id) {
                ids.push(id.clone());
            }
        } else {
            ids.retain(|i| *i != id);
        }
        if ids.len() == before {
            return;
        }
        expanded.change(ids.clone());
        cx.emit(TreeEvent::ExpandedChange(ids));
        cx.emit(if next {
            TreeEvent::Expand(id)
        } else {
            TreeEvent::Collapse(id)
        });
    };

    let select_node = move |node: usize, by_key: bool| {
        let Some(id) = flat.with_untracked(|f| f.0.id(node)) else {
            return;
        };
        if selected.choose(id.clone()) {
            cx.emit(TreeEvent::SelectedChange(id));
        }
        if by_key && let Some(row) = shown.with_untracked(|s| s.row_of(node)) {
            bring(row);
            if untracked(screen_reader) {
                a11y.set(Some(node));
            }
        }
    };

    let step = move |by: Step| {
        let from = current.get_untracked();
        let next = flat.with_untracked(|f| shown.with_untracked(|s| s.step(&f.0, from, by)));
        if let Some(next) = next {
            select_node(next, true);
        }
    };

    let is_open = move |node: usize| open.with_untracked(|o| o.contains(node));
    let acted_on = move || cursor.get_untracked();
    let select_unselected = move |node: usize| {
        if current.get_untracked().is_none() {
            select_node(node, true);
        }
    };

    let right = move || {
        let Some(node) = acted_on() else { return };
        let (folder, enabled) = flat.with_untracked(|f| (f.0.folder(node), f.0.enabled(node)));
        if !folder || !enabled {
            return select_unselected(node);
        }
        if !is_open(node) {
            set_open(node, true);
        } else if let Some(child) =
            flat.with_untracked(|f| f.0.children(node).find(|&c| f.0.enabled(c)))
        {
            select_node(child, true);
        }
    };

    let left = move || {
        let Some(node) = acted_on() else { return };
        let (folder, enabled, parent) =
            flat.with_untracked(|f| (f.0.folder(node), f.0.enabled(node), f.0.parent(node)));
        if folder && enabled && is_open(node) {
            set_open(node, false);
        } else if let Some(parent) = parent.filter(|&p| flat.with_untracked(|f| f.0.enabled(p))) {
            select_node(parent, true);
        } else {
            select_unselected(node);
        }
    };

    let toggle_current = move || {
        let Some(node) = acted_on() else { return };
        if flat.with_untracked(|f| f.0.enabled(node)) {
            set_open(node, !is_open(node));
        }
    };

    let act = move |node: usize| {
        let id = flat.with_untracked(|f| f.0.id(node).filter(|_| f.0.enabled(node)));
        if let Some(id) = id {
            cx.emit(TreeEvent::Action(id));
        }
    };

    let activate = move || {
        let Some(node) = acted_on() else { return };
        if flat.with_untracked(|f| f.0.folder(node)) {
            toggle_current();
        } else {
            act(node);
        }
    };

    let active = computed(move || focused.get() && !props.disabled.get());
    effect(move || {
        if !active.get() {
            return;
        }
        let rtl = layout_rtl();
        let bind = |keys: &str, repeat: bool, f: Rc<dyn Fn()>| {
            on_key_with(
                keys,
                KeyOptions {
                    when: When::NotEditing,
                    repeat,
                    for_focus: true,
                    ..Default::default()
                },
                move |_| f(),
            );
        };
        bind("down", true, Rc::new(move || step(Step::Next)));
        bind("up", true, Rc::new(move || step(Step::Previous)));
        bind("home", false, Rc::new(move || step(Step::First)));
        bind("end", false, Rc::new(move || step(Step::Last)));
        bind(&directed("right", rtl), true, Rc::new(right));
        bind(&directed("left", rtl), true, Rc::new(left));
        bind("enter", false, Rc::new(activate));
        bind("space", false, Rc::new(toggle_current));
    });

    bind_typeahead(
        move || active.get(),
        Rc::new(move |c| {
            let at = now();
            let from = current.get_untracked();
            let next = typeahead.with(|t| {
                let typed = t.push(c, at);
                flat.with_untracked(|f| shown.with_untracked(|s| s.find_typed(&f.0, from, typed)))
            });
            if let Some(next) = next {
                select_node(next, true);
            }
        }),
    );

    let desktop = is_desktop();
    let press = Rc::new(move |node: usize, clicks: u32| {
        if props.disabled.get_untracked() || !flat.with_untracked(|f| f.0.enabled(node)) {
            return;
        }
        select_node(node, false);
        if props.expand_on_press.get_untracked() {
            set_open(node, !is_open(node));
        }
        if desktop && !focused.get_untracked() {
            root.focus();
        }
        if clicks == 2 {
            act(node);
        }
    });

    let toggle = Rc::new(move |node: usize| {
        if props.disabled.get_untracked() || !flat.with_untracked(|f| f.0.enabled(node)) {
            return;
        }
        set_open(node, !is_open(node));
    });

    cx.methods(TreeApi {
        focus: root,
        reveal: Rc::new(move |id| {
            let Some(node) = flat.with_untracked(|f| f.0.find(id)) else {
                return false;
            };
            let mut ids = expanded.get_untracked();
            let added: Vec<SharedString> = flat.with_untracked(|f| {
                let mut closed: Vec<usize> = f.0.ancestors(node).filter(|&a| !is_open(a)).collect();
                closed.reverse();
                closed.into_iter().filter_map(|a| f.0.id(a)).collect()
            });
            let added: Vec<SharedString> = added.into_iter().filter(|a| !ids.contains(a)).collect();
            let expanding = !added.is_empty();
            if expanding {
                pending.replace(Some(SharedString::from(id.to_owned())));
                ids.extend(added.iter().cloned());
                expanded.change(ids.clone());
                cx.emit(TreeEvent::ExpandedChange(ids));
                for id in added {
                    cx.emit(TreeEvent::Expand(id));
                }
            }
            let waiting = pending.with(|p| p.is_some());
            if (waiting || !expanding)
                && let Some(row) = shown.with_untracked(|s| s.row_of(node))
            {
                pending.replace(None);
                bring(row);
            }
            true
        }),
    });

    let model = TreeModel {
        flat,
        open,
        shown,
        selected: lit_selected,
        cursor: lit_cursor,
        focused,
        disabled: props.disabled,
        a11y,
        look,
        render_item: props.render_item,
        press,
        toggle,
    };

    let rows = nsh_core::element::list(
        move || shown.with(|s| s.rows.len()),
        move |at| row(model.clone(), at),
    )
    .keys(move || shown.with(|s| s.keys.clone()))
    .viewport(ListViewport::Parent)
    .viewability(Viewability {
        item_visible_threshold: Some(IN_VIEW),
        ..Viewability::default()
    })
    .on_viewable_items_change(move |v: &ViewableItems| {
        visible.replace(v.viewable);
        if let Some(v) = v.viewable
            && let Some(row) = pending_row.replace(None)
        {
            scroll_to(row, v);
        }
    })
    .element_ref(&list)
    .header(props.header.place(|header| header))
    .empty(props.empty.place(|empty| empty));

    view()
        .element_ref(&root)
        .role(AccessibilityRole::Tree)
        .optional_label(props.accessibility_label)
        .focusable(move || !props.disabled.get())
        .accessibility_state(move || AccessibilityState {
            disabled: props.disabled.get(),
            ..AccessibilityState::default()
        })
        .on_focus(move || {
            focused.set(true);
            untracked(|| {
                if screen_reader()
                    && let Some(node) = cursor.get()
                    && let Some(row) = shown.with(|s| s.row_of(node))
                {
                    bring(row);
                    a11y.set(Some(node));
                }
            });
        })
        .on_blur(move || focused.set(false))
        .child(
            scroll()
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .min_h(px(0.0))
                .focusable(false)
                .on_press(move || {
                    if !props.disabled.get_untracked() {
                        cx.emit(TreeEvent::PressEmpty);
                    }
                })
                .child(rows),
        )
}

fn row(m: TreeModel, at: Position) -> AnyElement {
    let shown = m.shown;
    let node = computed(move || shown.with(|s| s.rows.get(at.index()).map(|&n| n as usize)));
    let flat = m.flat;
    let open = m.open;
    let entry = computed(move || {
        let n = node.get()?;
        let is_expanded = open.with(|o| o.contains(n));
        flat.with(|f| f.0.entry(n, is_expanded))
    });
    let disabled = {
        let tree = m.disabled;
        computed(move || tree.get() || entry.with(|e| e.as_ref().is_some_and(|e| e.disabled)))
    };
    let selected = {
        let lit = m.selected;
        computed(move || node.get().is_some_and(|n| lit.is(n)))
    };
    let at_cursor = {
        let lit = m.cursor;
        computed(move || node.get().is_some_and(|n| lit.is(n)))
    };
    let is_folder = computed(move || entry.with(|e| e.as_ref().is_some_and(|e| e.folder)));
    let expanded = computed(move || {
        let e = entry.get()?;
        e.folder.then_some(e.expanded)
    });
    let focused = m.focused;
    let look = m.look;
    let me = element_ref();
    let a11y = m.a11y;

    effect(move || {
        let Some(n) = node.get() else { return };
        if a11y.get() == Some(n) {
            untracked(|| {
                me.set_accessibility_focus();
                a11y.set(None);
            });
        }
    });

    let initial_id = entry.with_untracked(|e| e.as_ref().map(|e| e.id.clone()).unwrap_or_default());
    let row_test_id = format!("tree-row-{initial_id}");

    let press = m.press.clone();
    let toggle = m.toggle.clone();
    let render_item = m.render_item;
    let custom = computed(move || render_item.with(Option::is_some));
    let label = move || entry.with(|e| e.as_ref().map(|e| e.label.clone()).unwrap_or_default());

    let chevron = when(
        move || is_folder.get(),
        move || {
            let toggle = toggle.clone();
            let toggle_test_id = entry.with_untracked(|e| {
                e.as_ref()
                    .map(|e| format!("tree-toggle-{}", e.id))
                    .unwrap_or_default()
            });
            view()
                .when(!toggle_test_id.is_empty(), |v| v.test_id(&toggle_test_id))
                .role(AccessibilityRole::Button)
                .focusable(false)
                .disabled(disabled)
                .accessibility_state(move || AccessibilityState {
                    expanded: expanded.get(),
                    disabled: disabled.get(),
                    ..AccessibilityState::default()
                })
                .w(move || px(look.with(|l| l.chevron_size)))
                .h(move || px(look.with(|l| l.chevron_size)))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .rounded(move || px(look.with(|l| l.radius)))
                .hover(|s| {
                    s.bg(move || {
                        if disabled.get() {
                            Hsla::default()
                        } else {
                            look.with(|l| l.bg_hover)
                        }
                    })
                })
                .on_press(move || {
                    if let Some(n) = node.get_untracked() {
                        toggle(n);
                    }
                })
                .child(
                    text(move || {
                        if expanded.get() == Some(true) {
                            "▾"
                        } else {
                            "▸"
                        }
                    })
                    .text_color(move || {
                        look.with(|l| {
                            if disabled.get() {
                                l.fg_disabled
                            } else {
                                l.fg_muted
                            }
                        })
                    })
                    .typography(move || look.with(|l| l.text.clone())),
                )
        },
    )
    .otherwise(move || {
        view()
            .w(move || px(look.with(|l| l.chevron_size)))
            .h(move || px(look.with(|l| l.chevron_size)))
            .flex_shrink_0()
    });

    view()
        .when(!initial_id.is_empty(), |v| v.test_id(&row_test_id))
        .role(AccessibilityRole::TreeItem)
        .focusable(false)
        .disabled(disabled)
        .label(label)
        .accessibility_level(move || entry.with(|e| e.as_ref().map_or(1, |e| e.depth + 1)))
        .accessibility_state(move || AccessibilityState {
            selected: selected.get(),
            disabled: disabled.get(),
            expanded: expanded.get(),
            ..AccessibilityState::default()
        })
        .project_focused(move || at_cursor.get() && focused.get())
        .app_class("group")
        .flex_row()
        .items_center()
        .min_h(move || px(look.with(|l| l.row_height)))
        .pr(move || px(look.with(|l| l.inset_x)))
        .pl(move || {
            let depth = entry.with(|e| e.as_ref().map_or(0, |e| e.depth));
            px(look.with(|l| l.inset_x + depth as f32 * l.indent))
        })
        .gap(move || px(look.with(|l| l.gap)))
        .rounded(move || px(look.with(|l| l.radius)))
        .bg(move || {
            if selected.get() {
                look.with(|l| l.bg_selected)
            } else {
                Hsla::default()
            }
        })
        .hover(|s| {
            s.bg(move || {
                if disabled.get() {
                    if selected.get() {
                        look.with(|l| l.bg_selected)
                    } else {
                        Hsla::default()
                    }
                } else if selected.get() {
                    look.with(|l| l.bg_selected_hover)
                } else {
                    look.with(|l| l.bg_hover)
                }
            })
        })
        .focus_visible(|s| {
            s.outline(move || px(look.with(|l| l.ring_width)))
                .outline_color(move || look.with(|l| l.ring))
        })
        .text_color(move || look.with(|l| if disabled.get() { l.fg_disabled } else { l.fg }))
        .typography(move || look.with(|l| l.text.clone()))
        .element_ref(&me)
        .on_press(move |e: &PressEvent| {
            if let Some(n) = node.get_untracked() {
                press(n, e.clicks);
            }
        })
        .child(chevron)
        .child(view().flex_1().min_w(px(0.0)).child(dynamic(move || {
            if custom.get() {
                return dynamic(move || {
                    let render = render_item.get()?;
                    let entry = entry.get()?;
                    Some(render.render(entry.id.clone(), entry))
                });
            }
            text(label)
                .flex_1()
                .min_w(px(0.0))
                .number_of_lines(1u32)
                .into_element()
        })))
        .into_element()
}

/// Style query passed to [`TintoLookProvider::tree`](crate::theme::TintoLookProvider::tree).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct TreeQuery {
    pub size: ComponentSize,
}

impl TreeQuery {
    /// Total number of finite combinations (`3 sizes`).
    pub const COUNT: usize = 3;

    /// Flat `O(1)` lookup table index (`0..3`).
    pub const fn index(self) -> usize {
        self.size.index()
    }

    /// Reconstructs a query from its table index (`0..3`).
    pub const fn from_index(index: usize) -> Self {
        Self {
            size: ComponentSize::from_index(index),
        }
    }
}

/// Concrete visual values for a [`Tree`].
#[derive(Debug, Clone, PartialEq)]
pub struct TreeLook {
    pub fg: Hsla,
    pub fg_muted: Hsla,
    pub fg_disabled: Hsla,
    pub bg_hover: Hsla,
    pub bg_selected: Hsla,
    pub bg_selected_hover: Hsla,
    pub ring: Hsla,
    pub ring_width: f32,
    pub row_height: f32,
    pub inset_x: f32,
    pub gap: f32,
    pub indent: f32,
    pub chevron_size: f32,
    pub radius: f32,
    pub text: Typography,
}

impl Default for TreeLook {
    fn default() -> Self {
        Self::neutral_default(TreeQuery::default())
    }
}

impl TreeLook {
    /// Sensible neutral default look for `query` when no workspace look provider is installed.
    pub fn neutral_default(query: TreeQuery) -> Self {
        let (row_height, inset_x, gap, indent, chevron_size, radius, text) = match query.size {
            ComponentSize::Small => (
                26.0,
                6.0,
                4.0,
                14.0,
                18.0,
                4.0,
                neutral::typo(12.0, 16.0, 400.0),
            ),
            ComponentSize::Default => (
                30.0,
                8.0,
                6.0,
                16.0,
                20.0,
                5.0,
                neutral::typo(13.0, 18.0, 400.0),
            ),
            ComponentSize::Large => (
                36.0,
                8.0,
                6.0,
                20.0,
                24.0,
                6.0,
                neutral::typo(14.0, 20.0, 400.0),
            ),
        };
        Self {
            fg: neutral::text(),
            fg_muted: neutral::text_muted(),
            fg_disabled: neutral::disabled_fg(),
            bg_hover: neutral::neutral_bg_hover(),
            bg_selected: neutral::primary_selected(),
            bg_selected_hover: neutral::primary_selected_hover(),
            ring: neutral::focus_ring(),
            ring_width: 2.0,
            row_height,
            inset_x,
            gap,
            indent,
            chevron_size,
            radius,
            text,
        }
    }

    /// Reads the active [`TintoLookProvider`](crate::theme::TintoLookProvider) for `size`.
    pub fn of(size: ComponentSize) -> Self {
        use_tinto_look().tree(TreeQuery { size })
    }
}
