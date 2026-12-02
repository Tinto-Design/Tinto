//! Tinto's `Icon` from TSX, headless: verifies `tinto_components::set().undocumented()` is empty,
//! checks the generated TypeScript declarations for `Icon`, `IconSize`, `IconProps`, and `IconSrc`,
//! and bundles + mounts `<Icon>` from TSX with both a const `data:image/svg+xml,...` URI and an
//! `asset:/@...` URI.

#![allow(unsafe_code, clippy::expect_used, clippy::unwrap_used)]

mod support;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crossbeam_channel::Receiver;
use nsh_core::element::declarations;
use nsh_core::{AccessibilityRole, ApproxTextEngine, MountBatch, MountItem, NodeId, ViewProps};
use nsh_engine::{App, Bundle, Engine, EngineConfig};
use support::{ChannelSink, described, ui_sets};

const TSX: &str = r#"import { mount, View } from "nsh";
import { Icon, type IconSrc } from "tinto/components";

const SEARCH_ICON: IconSrc = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 256 256' fill='currentColor'%3E%3Cpath d='M229.66,218.34l-50.07-50.06a88.11,88.11,0,1,0-11.31,11.31l50.06,50.07a8,8,0,0,0,11.32-11.32ZM40,112a72,72,0,1,1,72,72A72.08,72.08,0,0,1,40,112Z'/%3E%3C/svg%3E";
const STROKED_ICON: IconSrc = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2'%3E%3Ccircle cx='12' cy='12' r='8'/%3E%3C/svg%3E";
const ASSET_ICON: IconSrc = "asset:/@demo/icons/check.svg";

mount(() => (
  <View class="gap-gap2 items-start">
    <Icon icon={SEARCH_ICON} size="small" testID="small" />
    <Icon icon={SEARCH_ICON} testID="default" />
    <Icon icon={SEARCH_ICON} size="large" testID="large" />
    <Icon icon={SEARCH_ICON} size="custom" customSize={40} label="Search" testID="custom" />
    <Icon icon={STROKED_ICON} strokeWidth={1.5} testID="stroked" />
    <Icon icon={ASSET_ICON} testID="asset" />
  </View>
));
"#;

#[derive(Default)]
struct IconScreen {
    parents: HashMap<NodeId, NodeId>,
    frames: HashMap<NodeId, (f32, f32)>,
    props: HashMap<NodeId, ViewProps>,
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
                    self.frames.remove(id);
                    self.props.remove(id);
                }
                MountItem::Frame { id, frame } => {
                    self.frames
                        .insert(*id, (frame.size.width.0, frame.size.height.0));
                }
                MountItem::ViewProps { id, props } => {
                    self.props.insert(*id, (**props).clone());
                }
                MountItem::AccessibilityLabel { id, label } => {
                    self.props.entry(*id).or_default().accessibility.label = label.clone();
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
}

struct TsxApp {
    engine: Engine,
    rx: Receiver<MountBatch>,
    screen: IconScreen,
}

impl TsxApp {
    fn start() -> Self {
        let dir =
            std::env::temp_dir().join(format!("tinto-components-icon-tsx-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let entry = dir.join("App.tsx");
        std::fs::write(&entry, TSX).unwrap();
        let sets = ui_sets();
        let bundle = nsh_bundler::bundle(&nsh_bundler::BundleOptions {
            development: false,
            app: nsh_bundler::AppInfo::default(),
            asset_root_from: None,
            app_dir: None,
            entry,
            minify: false,
            split: false,
            ui_sets: described(),
            ..Default::default()
        })
        .unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let bytecode = nsh_js::compile_bytecode_with(&bundle.code, false, &described()).unwrap();
        let (tx, rx) = crossbeam_channel::unbounded();
        // SAFETY: compiled just now by this runtime.
        let app = App::Js(unsafe { Bundle::bytecode(bytecode) });
        let config = EngineConfig {
            ui_sets: sets,
            ..EngineConfig::new(app)
        };
        let engine = Engine::start(config, || ApproxTextEngine, ChannelSink(tx)).unwrap();
        Self {
            engine,
            rx,
            screen: IconScreen::default(),
        }
    }

    fn wait(&mut self, done: impl Fn(&IconScreen) -> bool) -> bool {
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

#[test]
fn the_library_set_declares_icon_and_has_no_undocumented_exports() {
    let set = tinto_components::set();
    assert_eq!(set.specifier(), Some("tinto/components"));
    assert_eq!(set.undocumented(), Vec::<String>::new());
    let ts = declarations(&set, &[]);
    for line in [
        "export type IconSrc = string;",
        r#"export type IconSize = "small" | "default" | "large" | "custom";"#,
        "export interface IconProps",
        "  icon: string;",
        "  size?: IconSize;",
        "  customSize?: number | null;",
        "  strokeWidth?: number | null;",
        "  label?: string | null;",
        "export declare const Icon: ((props: IconProps) => JSX.Element);",
    ] {
        assert!(ts.contains(line), "no `{line}` in:\n{ts}");
    }
}

#[test]
fn a_tsx_screen_mounts_icons_from_data_uri_and_asset_uri() {
    let mut app = TsxApp::start();
    assert!(app.wait(|s| {
        ["small", "default", "large", "custom", "stroked", "asset"]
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

    assert_eq!(frame(&app.screen, "small"), (16.0, 16.0));
    assert_eq!(frame(&app.screen, "default"), (24.0, 24.0));
    assert_eq!(frame(&app.screen, "large"), (32.0, 32.0));
    assert_eq!(frame(&app.screen, "custom"), (40.0, 40.0));
    assert_eq!(frame(&app.screen, "stroked"), (24.0, 24.0));
    assert_eq!(frame(&app.screen, "asset"), (24.0, 24.0));

    let custom_id = app.screen.by_test_id("custom").unwrap();
    let custom_a11y = &app.screen.props.get(&custom_id).unwrap().accessibility;
    assert_eq!(custom_a11y.accessible, Some(true));
    assert!(!custom_a11y.hidden);
    assert_eq!(custom_a11y.role, AccessibilityRole::Image);
    assert_eq!(custom_a11y.label.as_deref(), Some("Search"));

    let asset_id = app.screen.by_test_id("asset").unwrap();
    let asset_a11y = &app.screen.props.get(&asset_id).unwrap().accessibility;
    assert_eq!(asset_a11y.accessible, Some(false));
    assert!(asset_a11y.hidden);
    assert_eq!(asset_a11y.label, None);

    drop(app.engine);
}
