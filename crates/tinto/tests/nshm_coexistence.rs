//! Duplicate-registration safety for mixed-Rust apps: an existing app crate using
//! `#[tinto::native_module("legacy/native")]` linked alongside `tinto`'s own
//! `#[nsh_core::element::native_module("tinto")]` (as NSH's `cargo_nshm` automatically links both)
//! builds, describes, generates declarations, and runs with zero duplicate-symbol or
//! duplicate-class panics.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "../../tinto_app_nsh/tests/headless/mod.rs"]
mod headless;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crossbeam_channel::Sender;
use nsh_core::element::Registry;
use nsh_core::element::description::Description;
use nsh_core::prelude::*;
use nsh_core::{ApproxTextEngine, MountBatch, MountItem};
use nsh_engine::{App, Bundle, Engine, EngineConfig, MountSink};
use tinto::app_nsh::ts::ServiceProvider;
use tinto::prelude::*;

#[derive(AppService)]
struct LegacyTag(&'static str);

/// Registers a legacy tag on the builder.
#[tinto::app_extension]
pub fn add_legacy_tag(builder: TintoAppBuilder) -> TintoAppBuilder {
    builder.add_singleton(LegacyTag("coexists"))
}

/// Reads the legacy tag from Rust.
#[module]
pub struct LegacyProbe;

#[module]
impl LegacyProbe {
    /// Returns the registered legacy tag.
    pub fn tag(services: Instance<ServiceProvider>) -> Result<String, String> {
        services
            .with(|provider| provider.services().required_service::<LegacyTag>())
            .map(|tag| tag.0.to_owned())
            .map_err(|error| error.to_string())
    }
}

/// Existing mixed-Rust app pattern (like `examples/gallery` and `Tinto.Studio`).
#[tinto::native_module("legacy/native")]
fn native(registry: &mut Registry) {
    registry
        .module::<LegacyProbe>()
        .class_extension::<add_legacy_tag>()
        .class_extension::<headless::HostFakes>();
}

struct ChannelSink(Sender<MountBatch>);

impl MountSink for ChannelSink {
    fn submit(&self, batch: MountBatch) {
        let _ = self.0.send(batch);
    }
}

fn run_multi_set(ui_sets: Vec<Registry>, tsx: &str) -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "tinto-nshm-coexist-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let entry = dir.join("App.tsx");
    std::fs::write(&entry, tsx).unwrap();
    let bundle = nsh_bundler::bundle(&nsh_bundler::BundleOptions {
        entry,
        ui_sets: Registry::served_sets(&ui_sets)
            .into_iter()
            .map(Into::into)
            .collect(),
        ..Default::default()
    })
    .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let (tx, rx) = crossbeam_channel::unbounded();
    let config = EngineConfig {
        ui_sets,
        ..EngineConfig::new(App::Js(Bundle::source(bundle.code)))
    };
    let _engine = Engine::start(config, || ApproxTextEngine, ChannelSink(tx)).unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let mut last = String::new();
    while let Ok(batch) = rx.recv_deadline(deadline) {
        for item in &batch.items {
            if let MountItem::Text { text, .. } = item {
                last = text.text.clone();
            }
        }
        if last.starts_with("done ") {
            break;
        }
    }
    last
}

const COEXIST_TSX: &str = r#"import { mount, signal, Text, View } from "nsh";
import { LegacyProbe, TintoAppBuilder as LegacyBuilder } from "legacy/native";
import { TintoAppBuilder as TintoBuilder } from "tinto";
import { Button } from "tinto/components";

const shown = signal("waiting");
const sameCtor = LegacyBuilder === TintoBuilder;
new LegacyBuilder()
  .addHostFakes()
  .addLegacyTag()
  .start()
  .then((services) => {
    shown.set(`done ${sameCtor}:${LegacyProbe.tag(services)}`);
  })
  .catch((error) => shown.set(`done error:${error.message ?? error}`));

mount(() => (
  <View>
    <Button text="coexist" variant="primary" />
    <Text>{shown()}</Text>
  </View>
));
"#;

#[test]
fn legacy_tinto_native_module_coexists_with_tinto_nshm_without_conflicts() {
    // Matches NSH's `cargo_nshm` order: app's crate first, `tinto` nshm second.
    let sets = vec![registry(), tinto::registry()];

    // 1. Description deduplicates `tinto/components` and accepts both sets.
    let description = Description::of(&sets);
    let specifiers: Vec<&str> = description
        .sets
        .iter()
        .map(|s| s.specifier.as_str())
        .collect();
    assert_eq!(specifiers, ["legacy/native", "tinto/components", "tinto"]);

    // 2. Registry::merged and class_extensions_in succeed without panicking.
    let _merged = Registry::merged(&sets);

    // 3. TypeScript definitions generate cleanly for all three sets.
    let defs = nsh_js::type_definitions(&description.sets);
    assert!(defs.iter().any(|(p, _)| p == "legacy/native.d.ts"));
    assert!(defs.iter().any(|(p, _)| p == "tinto.d.ts"));
    assert!(defs.iter().any(|(p, _)| p == "tinto/components.d.ts"));

    // 4. Headless engine runs with both sets and shares the same JS constructor identity.
    let shown = run_multi_set(sets, COEXIST_TSX);
    assert_eq!(shown, "done true:coexists");
}
