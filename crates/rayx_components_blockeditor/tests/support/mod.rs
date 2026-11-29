//! Headless engine and screen helpers for `rayx_components_blockeditor` integration tests.

#![allow(dead_code, clippy::expect_used, clippy::unwrap_used)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender};
use nsh_core::color::{Hsla, Rgba};
use nsh_core::element::Registry;
use nsh_core::element::description::SetDescription;
use nsh_core::{
    ApproxTextEngine, EventKind, EventMask, EventPayload, MountBatch, MountItem, NodeId, ViewProps,
    ViewStyle,
};
use nsh_engine::{App, Bundle, Engine, EngineConfig, LocalEngine, MountSink};

pub struct ChannelSink(pub Sender<MountBatch>);

impl MountSink for ChannelSink {
    fn submit(&self, batch: MountBatch) {
        let _ = self.0.send(batch);
    }
}

/// UI sets serving `nsh/base`, `rayx/components`, and `rayx/components/blockeditor`.
pub fn ui_sets() -> Vec<Registry> {
    let mut host = Registry::ui_set("test/native");
    host.serve(rayx_components::set());
    vec![
        nsh_base::registry(),
        host,
        rayx_components_blockeditor::set(),
    ]
}

/// Described UI sets for `nsh_bundler` and `nsh_js`.
pub fn described_of(sets: &[Registry]) -> Vec<SetDescription> {
    Registry::served_sets(sets)
        .into_iter()
        .map(SetDescription::from)
        .collect()
}

/// What the headless engine has mounted so far.
#[derive(Default)]
pub struct Screen {
    pub parents: HashMap<NodeId, NodeId>,
    pub texts: HashMap<NodeId, String>,
    pub frames: HashMap<NodeId, (f32, f32)>,
    pub events: HashMap<NodeId, EventMask>,
    pub props: HashMap<NodeId, ViewProps>,
    pub styles: HashMap<NodeId, ViewStyle>,
}

impl Screen {
    pub fn apply(&mut self, batch: &MountBatch) {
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
                    self.styles.remove(id);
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
                MountItem::ViewStyle { id, style } => {
                    self.styles.insert(*id, (**style).clone());
                }
                MountItem::AccessibilityLabel { id, label } => {
                    self.props.entry(*id).or_default().accessibility.label = label.clone();
                }
                _ => {}
            }
        }
    }

    pub fn shown(&self) -> Vec<String> {
        let mut texts: Vec<String> = self
            .texts
            .iter()
            .filter(|(id, _)| self.parents.contains_key(id))
            .map(|(_, t)| t.clone())
            .collect();
        texts.sort();
        texts
    }

    pub fn has_text_containing(&self, needle: &str) -> bool {
        self.texts
            .iter()
            .any(|(id, t)| self.parents.contains_key(id) && t.contains(needle))
    }

    pub fn text_node(&self, exact: &str) -> Option<NodeId> {
        self.texts
            .iter()
            .find(|(id, t)| t.as_str() == exact && self.parents.contains_key(id))
            .map(|(id, _)| *id)
    }

    pub fn by_test_id(&self, test_id: &str) -> Option<NodeId> {
        self.props
            .iter()
            .find(|(id, p)| p.test_id.as_deref() == Some(test_id) && self.parents.contains_key(id))
            .map(|(id, _)| *id)
    }

    pub fn pressable(&self, label: &str) -> Option<NodeId> {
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
}

/// A Rust root mounted on a headless `LocalEngine`.
pub struct Running {
    pub engine: LocalEngine<ApproxTextEngine>,
    pub rx: Receiver<MountBatch>,
    pub screen: Screen,
}

impl Running {
    pub fn start(app: App) -> Self {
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
            screen: Screen::default(),
        }
    }

    pub fn wait(&mut self, done: impl Fn(&Screen) -> bool) -> bool {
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

    pub fn press(&mut self, label: &str) {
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

    /// Dispatches a `ChangeText` input event to the mounted rich editor's native input sink.
    pub fn type_into_editor(&mut self, text: &str) {
        let targets: Vec<NodeId> = self
            .screen
            .events
            .iter()
            .filter(|(id, mask)| {
                self.screen.parents.contains_key(id) && mask.contains(EventKind::ChangeText)
            })
            .map(|(id, _)| *id)
            .collect();
        assert!(
            !targets.is_empty(),
            "no ChangeText input sink mounted in editor"
        );
        for id in targets {
            self.engine.control().dispatch_event(
                id,
                EventKind::ChangeText,
                EventPayload::Text {
                    text: text.to_owned(),
                    count: 0,
                },
            );
        }
    }
}

/// A TSX app bundled and mounted on a headless `Engine`.
pub struct Tsx {
    pub engine: Engine,
    pub rx: Receiver<MountBatch>,
    pub screen: Screen,
}

impl Tsx {
    pub fn start_with(source: &str, sets: Vec<Registry>) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "rayx-blockeditor-tsx-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let entry = dir.join("App.tsx");
        std::fs::write(&entry, source).unwrap();
        let described = described_of(&sets);
        let bundle = nsh_bundler::bundle(&nsh_bundler::BundleOptions {
            entry,
            ui_sets: described,
            ..Default::default()
        })
        .unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let (tx, rx) = crossbeam_channel::unbounded();
        let config = EngineConfig {
            ui_sets: sets,
            ..EngineConfig::new(App::Js(Bundle::source(bundle.code)))
        };
        let engine = Engine::start(config, || ApproxTextEngine, ChannelSink(tx)).unwrap();
        Self {
            engine,
            rx,
            screen: Screen::default(),
        }
    }

    pub fn wait(&mut self, done: impl Fn(&Screen) -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done(&self.screen) {
            match self.rx.recv_deadline(deadline) {
                Ok(batch) => self.screen.apply(&batch),
                Err(_) => return false,
            }
        }
        while let Ok(batch) = self.rx.recv_timeout(Duration::from_millis(50)) {
            self.screen.apply(&batch);
        }
        true
    }
}

pub fn rgba(color: Hsla) -> u32 {
    u32::from(Rgba::from(color))
}
