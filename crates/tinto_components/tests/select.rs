//! Tinto's `Select`: Rust headless rendering, non-editable trigger (zero `<Input>`), popup open and
//! option selection, TypeScript declarations, and TSX mounting & interaction.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender};
use nsh_core::element::{Root, declarations};
use nsh_core::prelude::*;
use nsh_core::{
    ApproxTextEngine, EventKind, EventMask, EventPayload, MountBatch, MountItem, NodeId, ViewKind,
};
use nsh_engine::{App, EngineConfig, LocalEngine, MountSink};
use support::Tsx;
use tinto_components::select::{SelectOption, SelectValue, select};
use tinto_components::theme::ComponentSize;

struct ChannelSink(Sender<MountBatch>);

impl MountSink for ChannelSink {
    fn submit(&self, batch: MountBatch) {
        let _ = self.0.send(batch);
    }
}

#[derive(Default)]
struct InspectorScreen {
    parents: HashMap<NodeId, NodeId>,
    kinds: HashMap<NodeId, ViewKind>,
    texts: HashMap<NodeId, String>,
    events: HashMap<NodeId, EventMask>,
}

impl InspectorScreen {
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
                }
                MountItem::Text { id, text, .. } => {
                    self.texts.insert(*id, text.text.to_string());
                }
                MountItem::Events { id, events } => {
                    self.events.insert(*id, *events);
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

    fn pressable(&self, label: &str) -> Option<NodeId> {
        let mut at = self.text_node(label)?;
        loop {
            if self
                .events
                .get(&at)
                .is_some_and(|e| e.contains(EventKind::Press))
            {
                return Some(at);
            }
            at = *self.parents.get(&at)?;
        }
    }

    fn input_count(&self) -> usize {
        self.kinds
            .iter()
            .filter(|(id, kind)| **kind == ViewKind::Input && self.parents.contains_key(id))
            .count()
    }
}

struct SelectRunner {
    engine: LocalEngine<ApproxTextEngine>,
    rx: Receiver<MountBatch>,
    screen: InspectorScreen,
}

impl SelectRunner {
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
            screen: InspectorScreen::default(),
        }
    }

    fn wait(&mut self, done: impl Fn(&InspectorScreen) -> bool) -> bool {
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

    fn press(&mut self, label: &str) {
        let id = self
            .screen
            .pressable(label)
            .unwrap_or_else(|| panic!("no pressable `{label}`: {:?}", self.screen.shown()));
        for kind in [EventKind::PressDown, EventKind::PressUp, EventKind::Press] {
            self.engine
                .control()
                .dispatch_event(id, kind, EventPayload::None);
        }
    }
}

#[component]
fn SelectHarness() -> impl IntoElement {
    let selected = signal(Some(SharedString::new_static("128")));
    let changes = signal(0_u32);
    let open_events = signal(0_u32);

    view()
        .items_start()
        .gap_2()
        .p_4()
        .child(
            select()
                .test_id("size-select")
                .accessibility_label(Some(SharedString::new_static("Item size")))
                .size(ComponentSize::Small)
                .items(vec![
                    SelectOption::new("128", "128 px"),
                    SelectOption::new("192", "192 px"),
                    SelectOption::new("256", "256 px"),
                    SelectOption::new("512", "512 px").disabled(true),
                ])
                .value(move || SelectValue::Controlled(selected.get()))
                .on_change(move |next: &Option<SharedString>| {
                    selected.set(next.clone());
                    changes.update(|n| *n += 1);
                })
                .on_open_change(move |_: &bool| {
                    open_events.update(|n| *n += 1);
                })
                .w(px(140.0)),
        )
        .child(text(move || {
            let current = selected.get().unwrap_or_else(|| SharedString::from("none"));
            format!(
                "selected={current} changes={} opens={}",
                changes.get(),
                open_events.get()
            )
        }))
}

#[test]
fn select_opens_selects_option_and_renders_zero_inputs() {
    let mut app = SelectRunner::start(App::Rust(Root::of::<SelectHarness>()));
    assert!(
        app.wait(|s| {
            s.text_node("selected=128 changes=0 opens=0").is_some()
                && s.text_node("128 px").is_some()
                && s.text_node("▾").is_some()
        }),
        "{:?}",
        app.screen.shown()
    );

    // Non-editable trigger: zero Input nodes exist while closed.
    assert_eq!(
        app.screen.input_count(),
        0,
        "Select trigger must be non-editable with zero Input nodes"
    );

    // Pressing the trigger opens the popup list.
    app.press("128 px");
    assert!(
        app.wait(|s| s.text_node("256 px").is_some()),
        "{:?}",
        app.screen.shown()
    );

    // Still zero Input nodes because searchable defaults to false.
    assert_eq!(
        app.screen.input_count(),
        0,
        "Non-searchable Select popup must render zero Input nodes"
    );

    // Choosing an option updates the value, emits onChange, and updates the trigger label.
    app.press("256 px");
    assert!(
        app.wait(|s| {
            s.text_node("selected=256 changes=1 opens=2").is_some()
                && s.text_node("256 px").is_some()
        }),
        "{:?}",
        app.screen.shown()
    );
}

#[test]
fn the_library_set_declares_select() {
    let set = tinto_components::set();
    assert_eq!(set.undocumented(), Vec::<String>::new());
    let ts = declarations(&set, &[]);
    for line in [
        "export interface SelectOption {",
        "export interface SelectProps extends Omit<ComponentHostProps, \"accessibilityLabel\"> {",
        "  searchable?: boolean;",
        "  cleanable?: boolean;",
        "  onChange?: (event: { value: string | null }) => void;",
        "  onOpenChange?: (event: { open: boolean }) => void;",
        "export declare const Select: ((props: SelectProps) => JSX.Element);",
    ] {
        assert!(ts.contains(line), "no `{line}` in:\n{ts}");
    }
}

#[test]
fn select_mounts_and_changes_selection_from_tsx() {
    let mut app = Tsx::start(
        r#"import { mount, signal, Text, View } from "nsh";
import { Select, type SelectOption } from "tinto/components";

const value = signal<string | null>("128");
const items: SelectOption[] = [
  { value: "128", label: "128 px" },
  { value: "256", label: "256 px" },
  { value: "512", label: "512 px" },
];

mount(() => (
  <View class="flex-1 p-4 gap-2">
    <Select
      testID="size-select"
      size="small"
      items={items}
      value={value()}
      onChange={({ value: next }) => value.set(next)}
      class="w-[120px]"
    />
    <Text>{`size:${value() ?? "none"}`}</Text>
  </View>
));
"#,
    );

    assert!(
        app.wait(|s| {
            s.text_node("size:128").is_some()
                && s.text_node("128 px").is_some()
                && s.pressable("▾").is_some()
        }),
        "{:?}",
        app.screen.shown()
    );

    let trigger = app.screen.pressable("▾").unwrap();
    app.press_node(trigger);
    assert!(
        app.wait(|s| s.pressable("512 px").is_some()),
        "{:?}",
        app.screen.shown()
    );

    let option = app.screen.pressable("512 px").unwrap();
    app.press_node(option);
    assert!(
        app.wait(|s| s.text_node("size:512").is_some() && s.text_node("512 px").is_some()),
        "{:?}",
        app.screen.shown()
    );
}
