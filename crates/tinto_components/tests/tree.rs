//! Tinto's `Tree`: virtualized rendering, chevron-only expand/collapse by default, row selection,
//! keyboard navigation, empty-space press (`onPressEmpty`), TypeScript declarations, and TSX
//! mounting & interaction.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender};
use nsh_core::element::{Root, declarations};
use nsh_core::keymap::{KeyMatch, Keymap, Keystroke};
use nsh_core::prelude::*;
use nsh_core::{
    ApproxTextEngine, EventKind, EventMask, EventPayload, MountBatch, MountItem, NodeId,
    PayloadValue, ROOT_ID, ViewKind,
};
use nsh_engine::{App, EngineConfig, LocalEngine, MountSink};
use support::Tsx;
use tinto_components::theme::ComponentSize;
use tinto_components::tree::{TreeItem, tree};

struct ChannelSink(Sender<MountBatch>);

impl MountSink for ChannelSink {
    fn submit(&self, batch: MountBatch) {
        let _ = self.0.send(batch);
    }
}

#[derive(Default)]
struct TreeScreen {
    parents: HashMap<NodeId, NodeId>,
    kinds: HashMap<NodeId, ViewKind>,
    texts: HashMap<NodeId, String>,
    events: HashMap<NodeId, EventMask>,
    test_ids: HashMap<NodeId, String>,
    keymap: Option<Arc<Keymap>>,
}

impl TreeScreen {
    fn apply(&mut self, batch: &MountBatch) {
        for item in &batch.items {
            match item {
                MountItem::Create { id, kind } => {
                    self.kinds.insert(*id, *kind);
                }
                MountItem::Insert { parent, child, .. } => {
                    self.parents.insert(*child, *parent);
                }
                MountItem::Remove { id } => {
                    self.parents.remove(id);
                }
                MountItem::Delete { id } => {
                    self.parents.remove(id);
                    self.kinds.remove(id);
                    self.texts.remove(id);
                    self.events.remove(id);
                    self.test_ids.remove(id);
                }
                MountItem::Text { id, text, .. } => {
                    self.texts.insert(*id, text.text.to_string());
                }
                MountItem::Events { id, events } => {
                    self.events.insert(*id, *events);
                }
                MountItem::ViewProps { id, props } => {
                    if let Some(tid) = &props.test_id {
                        self.test_ids.insert(*id, tid.to_string());
                    } else {
                        self.test_ids.remove(id);
                    }
                }
                MountItem::Keymap(keymap) => {
                    self.keymap = Some(keymap.clone());
                }
                _ => {}
            }
        }
    }

    fn shown(&self) -> Vec<String> {
        let mut texts: Vec<String> = self
            .texts
            .iter()
            .filter(|(id, _)| self.parents.contains_key(id))
            .map(|(_, t)| t.clone())
            .collect();
        texts.sort();
        texts
    }

    fn text_node(&self, label: &str) -> Option<NodeId> {
        self.texts
            .iter()
            .find(|(id, t)| t.as_str() == label && self.parents.contains_key(id))
            .map(|(id, _)| *id)
    }

    fn by_test_id(&self, test_id: &str) -> Option<NodeId> {
        self.test_ids
            .iter()
            .find(|(id, tid)| tid.as_str() == test_id && self.parents.contains_key(id))
            .map(|(id, _)| *id)
    }

    fn scroll_backdrop(&self) -> Option<NodeId> {
        self.kinds
            .iter()
            .find(|(id, kind)| {
                **kind == ViewKind::Scroll
                    && self.parents.contains_key(id)
                    && self
                        .events
                        .get(id)
                        .is_some_and(|e| e.contains(EventKind::Press))
            })
            .map(|(id, _)| *id)
    }
}

struct TreeRunner {
    engine: LocalEngine<ApproxTextEngine>,
    rx: Receiver<MountBatch>,
    screen: TreeScreen,
}

impl TreeRunner {
    fn start(app: App) -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        let engine = LocalEngine::start(
            EngineConfig {
                ui_sets: support::ui_sets(),
                ..EngineConfig::new(app)
            },
            ApproxTextEngine,
            ChannelSink(tx),
        )
        .unwrap();
        Self {
            engine,
            rx,
            screen: TreeScreen::default(),
        }
    }

    fn wait(&mut self, done: impl Fn(&TreeScreen) -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            self.engine.pump();
            while let Ok(batch) = self.rx.recv_timeout(Duration::from_millis(5)) {
                self.screen.apply(&batch);
            }
            if done(&self.screen) {
                return true;
            }
            if Instant::now() > deadline {
                return false;
            }
        }
    }

    fn press_node(&mut self, id: NodeId) {
        for kind in [EventKind::PressDown, EventKind::PressUp, EventKind::Press] {
            self.engine
                .control()
                .dispatch_event(id, kind, EventPayload::None);
        }
    }

    fn focus_node(&mut self, id: NodeId) {
        self.engine
            .control()
            .dispatch_event(id, EventKind::Focus, EventPayload::None);
        assert!(
            self.wait(|s| s.keymap.as_ref().is_some_and(|km| !km.is_empty())),
            "tree keymap did not activate after focus"
        );
    }

    fn send_key(&mut self, key: &str) {
        let stroke =
            Keystroke::parse(key, nsh_core::platform::Os::Windows).expect("valid keystroke");
        let km = self.screen.keymap.as_ref().expect("active keymap");
        let binding = match km.find(stroke, false, false) {
            KeyMatch::Fire(id) | KeyMatch::Notify(id) => id,
            other => panic!("no keymap binding for `{key}`: {other:?}"),
        };
        self.engine.control().dispatch_event(
            ROOT_ID,
            EventKind::KeyCommand,
            EventPayload::Value(PayloadValue::Number(f64::from(binding))),
        );
    }
}

#[component]
fn TreeHarness() -> impl IntoElement {
    let selected = signal(SharedString::new_static("none"));
    let expanded = signal(Vec::<SharedString>::new());
    let expand_count = signal(0_u32);
    let collapse_count = signal(0_u32);
    let empty_count = signal(0_u32);

    view()
        .flex_1()
        .h(px(300.0))
        .w(px(260.0))
        .child(
            tree()
                .test_id("demo-tree")
                .size(ComponentSize::Small)
                .items(vec![
                    TreeItem::new("src", "src")
                        .child(TreeItem::new("src/lib.rs", "lib.rs"))
                        .child(TreeItem::new("src/main.rs", "main.rs")),
                    TreeItem::new("docs", "docs").child(TreeItem::new("docs/guide.md", "guide.md")),
                    TreeItem::new("README.md", "README.md"),
                ])
                .on_selected_change(move |id: &SharedString| {
                    selected.set(id.clone());
                })
                .on_expanded_change(move |ids: &Vec<SharedString>| {
                    expanded.set(ids.clone());
                })
                .on_expand(move |_: &SharedString| {
                    expand_count.update(|n| *n += 1);
                })
                .on_collapse(move |_: &SharedString| {
                    collapse_count.update(|n| *n += 1);
                })
                .on_press_empty(move || {
                    empty_count.update(|n| *n += 1);
                })
                .flex_1(),
        )
        .child(text(move || {
            let exp = expanded.get().join(",");
            format!(
                "sel={} exp=[{exp}] +{} -{} empty={}",
                selected.get(),
                expand_count.get(),
                collapse_count.get(),
                empty_count.get()
            )
        }))
}

#[test]
fn tree_separates_row_selection_from_chevron_toggle_and_handles_keys_and_empty_press() {
    let mut app = TreeRunner::start(App::Rust(Root::of::<TreeHarness>()));
    assert!(
        app.wait(|s| {
            s.text_node("sel=none exp=[] +0 -0 empty=0").is_some()
                && s.by_test_id("tree-row-src").is_some()
                && s.by_test_id("tree-toggle-src").is_some()
                && s.by_test_id("tree-row-README.md").is_some()
        }),
        "{:?}",
        app.screen.shown()
    );

    // Leaf items render no toggle button.
    assert!(app.screen.by_test_id("tree-toggle-README.md").is_none());
    // Collapsed folder children are not mounted.
    assert!(app.screen.text_node("lib.rs").is_none());

    // 1. Clicking a folder's row selects it WITHOUT expanding (`expandOnPress` defaults to false).
    let src_row = app.screen.by_test_id("tree-row-src").unwrap();
    app.press_node(src_row);
    assert!(
        app.wait(|s| s.text_node("sel=src exp=[] +0 -0 empty=0").is_some()),
        "{:?}",
        app.screen.shown()
    );
    assert!(app.screen.text_node("lib.rs").is_none());

    // 2. Clicking a folder's chevron expands it WITHOUT changing selection.
    let docs_toggle = app.screen.by_test_id("tree-toggle-docs").unwrap();
    app.press_node(docs_toggle);
    assert!(
        app.wait(|s| {
            s.text_node("sel=src exp=[docs] +1 -0 empty=0").is_some()
                && s.text_node("guide.md").is_some()
        }),
        "{:?}",
        app.screen.shown()
    );

    // Clicking the chevron again collapses it without changing selection.
    let docs_toggle = app.screen.by_test_id("tree-toggle-docs").unwrap();
    app.press_node(docs_toggle);
    assert!(
        app.wait(|s| {
            s.text_node("sel=src exp=[] +1 -1 empty=0").is_some()
                && s.text_node("guide.md").is_none()
        }),
        "{:?}",
        app.screen.shown()
    );

    // 3. Keyboard navigation: focus tree, Right expands `src`, Down moves to `src/lib.rs`, Left
    //    moves back to `src`, Left again collapses `src`.
    let tree_root = app.screen.by_test_id("demo-tree").unwrap();
    app.focus_node(tree_root);
    app.send_key("right");
    assert!(
        app.wait(|s| {
            s.text_node("sel=src exp=[src] +2 -1 empty=0").is_some()
                && s.text_node("lib.rs").is_some()
        }),
        "{:?}",
        app.screen.shown()
    );

    app.send_key("down");
    assert!(
        app.wait(|s| s
            .text_node("sel=src/lib.rs exp=[src] +2 -1 empty=0")
            .is_some()),
        "{:?}",
        app.screen.shown()
    );

    app.send_key("up");
    assert!(
        app.wait(|s| s.text_node("sel=src exp=[src] +2 -1 empty=0").is_some()),
        "{:?}",
        app.screen.shown()
    );

    app.send_key("left");
    assert!(
        app.wait(|s| {
            s.text_node("sel=src exp=[] +2 -2 empty=0").is_some() && s.text_node("lib.rs").is_none()
        }),
        "{:?}",
        app.screen.shown()
    );

    // 4. Pressing empty scroll backdrop emits onPressEmpty without affecting row/chevron counts.
    let backdrop = app.screen.scroll_backdrop().expect("scroll backdrop");
    app.press_node(backdrop);
    assert!(
        app.wait(|s| s.text_node("sel=src exp=[] +2 -2 empty=1").is_some()),
        "{:?}",
        app.screen.shown()
    );
}

#[test]
fn the_library_set_declares_tree() {
    let set = tinto_components::set();
    assert_eq!(set.undocumented(), Vec::<String>::new());
    let ts = declarations(&set, &[]);
    for line in [
        "export interface TreeItem {",
        "export interface TreeEntry {",
        "  expanded: boolean;",
        "export interface TreeProps extends Omit<ComponentHostProps, \"ref\" | \"accessibilityLabel\"> {",
        "  expandOnPress?: boolean;",
        "  onExpandedChange?: (event: { expanded: (string)[] }) => void;",
        "  onSelectedChange?: (event: { selected: string }) => void;",
        "  onExpand?: (event: { id: string }) => void;",
        "  onCollapse?: (event: { id: string }) => void;",
        "  onAction?: (event: { id: string }) => void;",
        "  onPressEmpty?: () => void;",
        "export interface TreeRef {",
        "  focus(): void;",
        "  revealItem(id: string): void;",
        "export declare const Tree: ((props: TreeProps) => JSX.Element);",
    ] {
        assert!(ts.contains(line), "no `{line}` in:\n{ts}");
    }
}

#[test]
fn tree_mounts_with_render_item_and_interacts_from_tsx() {
    let mut app = Tsx::start(
        r#"import { mount, signal, Text, View } from "nsh";
import { Tree, type TreeEntry, type TreeItem } from "tinto/components";

const selected = signal<string | null>("src");
const expanded = signal<string[]>([]);
const items: TreeItem[] = [
  {
    id: "src",
    label: "src",
    children: [{ id: "src/lib.rs", label: "lib.rs" }],
  },
  { id: "README.md", label: "README.md" },
];

mount(() => (
  <View class="flex-1 h-[240px] w-[240px]">
    <Tree
      class="flex-1"
      size="small"
      items={items}
      selected={selected()}
      expanded={expanded()}
      onSelectedChange={({ selected: next }) => selected.set(next)}
      onExpandedChange={({ expanded: next }) => expanded.set(next)}
      renderItem={(entry: TreeEntry) => (
        <Text>{`${entry.label}${entry.expanded ? " (open)" : ""}`}</Text>
      )}
    />
    <Text>{`sel:${selected() ?? "none"} exp:${expanded().join(",")}`}</Text>
  </View>
));
"#,
    );

    assert!(
        app.wait(|s| {
            s.text_node("sel:src exp:").is_some()
                && s.text_node("src").is_some()
                && s.pressable("▸").is_some()
                && s.pressable("README.md").is_some()
        }),
        "{:?}",
        app.screen.shown()
    );

    // Pressing README.md selects it.
    let readme = app.screen.pressable("README.md").unwrap();
    app.press_node(readme);
    assert!(
        app.wait(|s| s.text_node("sel:README.md exp:").is_some()),
        "{:?}",
        app.screen.shown()
    );

    // Pressing the chevron expands `src` without changing selection from README.md.
    let toggle = app.screen.pressable("▸").unwrap();
    app.press_node(toggle);
    assert!(
        app.wait(|s| {
            s.text_node("sel:README.md exp:src").is_some()
                && s.text_node("src (open)").is_some()
                && s.text_node("lib.rs").is_some()
        }),
        "{:?}",
        app.screen.shown()
    );
}
