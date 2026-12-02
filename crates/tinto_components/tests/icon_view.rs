//! Tinto's `Icon` in a Rust view, headless: verifies `Small`/`Default`/`Large`/`Custom` sizes,
//! `label` accessibility vs decorative hidden state, `stroke_width` rewrite behavior, and reactive
//! `icon` signal updates across both `data:image/svg+xml,...` and `asset:/@...` URIs.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crossbeam_channel::Receiver;
use nsh_core::element::Root;
use nsh_core::prelude::*;
use nsh_core::{
    AccessibilityRole, ApproxTextEngine, EventKind, EventMask, EventPayload, MountBatch, MountItem,
    NodeId, ViewProps,
};
use nsh_engine::{App, EngineConfig, LocalEngine};
use tinto_components::icon::{IconSize, icon};
use support::{ChannelSink, ui_sets};

const PHOSPHOR_SEARCH: &str = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 256 256' fill='currentColor'%3E%3Cpath d='M229.66,218.34l-50.07-50.06a88.11,88.11,0,1,0-11.31,11.31l50.06,50.07a8,8,0,0,0,11.32-11.32ZM40,112a72,72,0,1,1,72,72A72.08,72.08,0,0,1,40,112Z'/%3E%3C/svg%3E";
const PHOSPHOR_DOT: &str = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='currentColor'%3E%3Ccircle cx='12' cy='12' r='4'/%3E%3C/svg%3E";
const STROKED_CIRCLE: &str = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2'%3E%3Ccircle cx='12' cy='12' r='8'/%3E%3C/svg%3E";
const ASSET_ICON: &str = "asset:/@demo/icons/check.svg";

#[derive(Default)]
struct IconScreen {
    parents: HashMap<NodeId, NodeId>,
    texts: HashMap<NodeId, String>,
    frames: HashMap<NodeId, (f32, f32)>,
    events: HashMap<NodeId, EventMask>,
    props: HashMap<NodeId, ViewProps>,
    images: HashMap<NodeId, Option<String>>,
    canvas_updates: HashMap<NodeId, usize>,
}

impl IconScreen {
    fn apply(&mut self, batch: &MountBatch) {
        for item in &batch.items {
            match item {
                MountItem::Insert { parent, child, .. } => {
                    self.parents.insert(*child, *parent);
                }
                MountItem::Remove { id } => {
                    self.parents.remove(id);
                }
                MountItem::Delete { id } => {
                    self.parents.remove(id);
                    self.texts.remove(id);
                    self.frames.remove(id);
                    self.events.remove(id);
                    self.props.remove(id);
                    self.images.remove(id);
                    self.canvas_updates.remove(id);
                }
                MountItem::Text { id, text, .. } => {
                    self.texts.insert(*id, text.text.to_string());
                }
                MountItem::Frame { id, frame } => {
                    self.frames
                        .insert(*id, (frame.size.width.0, frame.size.height.0));
                }
                MountItem::Events { id, events } => {
                    self.events.insert(*id, *events);
                }
                MountItem::ViewProps { id, props } => {
                    self.props.insert(*id, (**props).clone());
                }
                MountItem::AccessibilityLabel { id, label } => {
                    self.props.entry(*id).or_default().accessibility.label = label.clone();
                }
                MountItem::Image { id, source, .. } => {
                    self.images
                        .insert(*id, source.as_ref().map(|s| s.uri.to_string()));
                }
                MountItem::Canvas { id, .. } => {
                    *self.canvas_updates.entry(*id).or_default() += 1;
                }
                _ => {}
            }
        }
    }

    fn by_test_id(&self, test_id: &str) -> Option<NodeId> {
        self.props
            .iter()
            .find(|(id, p)| p.test_id.as_deref() == Some(test_id) && self.parents.contains_key(id))
            .map(|(id, _)| *id)
    }

    fn pressable(&self, label: &str) -> Option<NodeId> {
        let mut at = self
            .texts
            .iter()
            .find(|(id, text)| text.as_str() == label && self.parents.contains_key(id))
            .map(|(id, _)| *id)?;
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
}

struct Harness {
    engine: LocalEngine<ApproxTextEngine>,
    rx: Receiver<MountBatch>,
    screen: IconScreen,
}

impl Harness {
    fn start(app: App) -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        let engine = LocalEngine::start(
            EngineConfig {
                ui_sets: ui_sets(),
                ..EngineConfig::new(app)
            },
            ApproxTextEngine,
            ChannelSink(tx),
        )
        .unwrap();
        Self {
            engine,
            rx,
            screen: IconScreen::default(),
        }
    }

    fn wait(&mut self, done: impl Fn(&IconScreen) -> bool) -> bool {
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
            .unwrap_or_else(|| panic!("no pressable `{label}`"));
        for kind in [EventKind::PressDown, EventKind::PressUp, EventKind::Press] {
            self.engine
                .control()
                .dispatch_event(id, kind, EventPayload::None);
        }
    }
}

#[component]
fn Icons() -> impl IntoElement {
    let dynamic_src = signal(SharedString::new_static(PHOSPHOR_SEARCH));
    let dynamic_stroke = signal(Some(2.0_f32));
    let dynamic_label = signal(None::<SharedString>);
    let dynamic_size = signal(IconSize::Default);
    let dynamic_custom = signal(Some(28.0_f32));

    view()
        .items_start()
        .gap_2()
        .child(
            icon()
                .icon(PHOSPHOR_SEARCH)
                .size(IconSize::Small)
                .test_id("small"),
        )
        .child(icon().icon(PHOSPHOR_SEARCH).test_id("default"))
        .child(
            icon()
                .icon(PHOSPHOR_SEARCH)
                .size(IconSize::Large)
                .test_id("large"),
        )
        .child(
            icon()
                .icon(PHOSPHOR_SEARCH)
                .size(IconSize::Custom)
                .custom_size(Some(40.0))
                .test_id("custom-40"),
        )
        .child(
            icon()
                .icon(PHOSPHOR_SEARCH)
                .size(IconSize::Custom)
                .test_id("custom-default"),
        )
        .child(
            icon()
                .icon(PHOSPHOR_SEARCH)
                .label(Some(SharedString::new_static("Search")))
                .test_id("labeled"),
        )
        .child(
            icon()
                .icon(STROKED_CIRCLE)
                .stroke_width(move || dynamic_stroke.get())
                .test_id("stroked"),
        )
        .child(
            icon()
                .icon(move || dynamic_src.get())
                .size(move || dynamic_size.get())
                .custom_size(move || dynamic_custom.get())
                .label(move || dynamic_label.get())
                .test_id("reactive"),
        )
        .child(
            icon()
                .icon(ASSET_ICON)
                .stroke_width(Some(1.5))
                .test_id("asset"),
        )
        .child(
            view()
                .on_press(move || {
                    dynamic_src.set(SharedString::new_static(PHOSPHOR_DOT));
                    dynamic_size.set(IconSize::Custom);
                    dynamic_custom.set(Some(20.0));
                    dynamic_label.set(Some(SharedString::new_static("Status dot")));
                })
                .child(text("switch-svg")),
        )
        .child(
            view()
                .on_press(move || {
                    dynamic_src.set(SharedString::new_static(ASSET_ICON));
                    dynamic_label.set(None);
                })
                .child(text("switch-asset")),
        )
        .child(
            view()
                .on_press(move || {
                    dynamic_stroke.set(Some(1.25));
                })
                .child(text("thinner-stroke")),
        )
}

#[test]
fn icon_sizes_accessibility_stroke_width_and_reactivity() {
    let mut app = Harness::start(App::Rust(Root::of::<Icons>()));
    assert!(app.wait(|s| {
        [
            "small",
            "default",
            "large",
            "custom-40",
            "custom-default",
            "labeled",
            "stroked",
            "reactive",
            "asset",
        ]
        .iter()
        .all(|id| {
            s.by_test_id(id)
                .is_some_and(|node| s.frames.contains_key(&node))
        })
    }));

    let frame = |s: &IconScreen, id: &str| {
        let node = s.by_test_id(id).expect(id);
        *s.frames.get(&node).expect("frame")
    };

    // Figma primitives/Icon size presets: small 16, default 24, large 32, custom explicit / fallback 24.
    assert_eq!(frame(&app.screen, "small"), (16.0, 16.0));
    assert_eq!(frame(&app.screen, "default"), (24.0, 24.0));
    assert_eq!(frame(&app.screen, "large"), (32.0, 32.0));
    assert_eq!(frame(&app.screen, "custom-40"), (40.0, 40.0));
    assert_eq!(frame(&app.screen, "custom-default"), (24.0, 24.0));

    // Decorative icon: hidden from assistive technologies with no label.
    let default_id = app.screen.by_test_id("default").unwrap();
    let default_a11y = &app.screen.props.get(&default_id).unwrap().accessibility;
    assert_eq!(default_a11y.accessible, Some(false));
    assert!(default_a11y.hidden);
    assert_eq!(default_a11y.role, AccessibilityRole::Image);
    assert_eq!(default_a11y.label, None);

    // Labeled icon: exposed as an accessible image with its label.
    let labeled_id = app.screen.by_test_id("labeled").unwrap();
    let labeled_a11y = &app.screen.props.get(&labeled_id).unwrap().accessibility;
    assert_eq!(labeled_a11y.accessible, Some(true));
    assert!(!labeled_a11y.hidden);
    assert_eq!(labeled_a11y.role, AccessibilityRole::Image);
    assert_eq!(labeled_a11y.label.as_deref(), Some("Search"));

    // Reactive updates: switching SVG data URI, size to custom 20, and adding an accessible label.
    let reactive_id = app.screen.by_test_id("reactive").unwrap();
    let initial_canvas_count = app
        .screen
        .canvas_updates
        .get(&reactive_id)
        .copied()
        .unwrap_or(0);
    app.press("switch-svg");
    assert!(app.wait(|s| {
        s.frames.get(&reactive_id) == Some(&(20.0, 20.0))
            && s.props
                .get(&reactive_id)
                .is_some_and(|p| p.accessibility.label.as_deref() == Some("Status dot"))
    }));
    let reactive_a11y = &app.screen.props.get(&reactive_id).unwrap().accessibility;
    assert_eq!(reactive_a11y.accessible, Some(true));
    assert!(!reactive_a11y.hidden);
    if initial_canvas_count > 0 {
        assert!(
            app.screen
                .canvas_updates
                .get(&reactive_id)
                .copied()
                .unwrap_or(0)
                > initial_canvas_count,
            "switching data:image/svg+xml URI re-renders the SVG canvas"
        );
    } else {
        assert_eq!(
            app.screen
                .images
                .get(&reactive_id)
                .and_then(|u| u.as_deref()),
            Some(PHOSPHOR_DOT)
        );
    }

    // Switching to an asset:/ URI and clearing the label returns to decorative mode.
    app.press("switch-asset");
    assert!(app.wait(|s| {
        s.props.get(&reactive_id).is_some_and(|p| {
            p.accessibility.hidden
                && p.accessibility.accessible == Some(false)
                && p.accessibility.label.is_none()
        })
    }));
    if initial_canvas_count == 0 {
        assert_eq!(
            app.screen
                .images
                .get(&reactive_id)
                .and_then(|u| u.as_deref()),
            Some(ASSET_ICON)
        );
    }

    // Asset URI ignores stroke_width override.
    let asset_id = app.screen.by_test_id("asset").unwrap();
    assert_eq!(frame(&app.screen, "asset"), (24.0, 24.0));
    if let Some(uri) = app.screen.images.get(&asset_id).and_then(|u| u.as_deref()) {
        assert_eq!(uri, ASSET_ICON);
    }

    // Stroked SVG data URI reacts to stroke_width changes.
    let stroked_id = app.screen.by_test_id("stroked").unwrap();
    let initial_stroked_updates = app
        .screen
        .canvas_updates
        .get(&stroked_id)
        .copied()
        .unwrap_or(0);
    app.press("thinner-stroke");
    if initial_stroked_updates > 0 {
        assert!(
            app.wait(|s| {
                s.canvas_updates.get(&stroked_id).copied().unwrap_or(0) > initial_stroked_updates
            }),
            "updating stroke_width re-renders the stroked SVG drawing"
        );
    } else {
        assert!(
            app.wait(|s| {
                s.images
                    .get(&stroked_id)
                    .and_then(|u| u.as_deref())
                    .is_some_and(|u| u.contains("stroke-width='1.25'"))
            }),
            "updating stroke_width rewrites stroke-width on image URI"
        );
    }
}
