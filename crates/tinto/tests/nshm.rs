//! `tinto` as a Rust `nshm` (`#[nsh_core::element::native_module("tinto")]`) alongside a separate
//! `#[nsh_core::element::native_module("app-native")]` crate registering a custom
//! `#[tinto::app_extension]` and a custom `#[tinto::contract]` trait.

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

/// A service registered by the separate `app-native` module's `#[tinto::app_extension]`.
#[derive(AppService)]
struct WeatherRegion(&'static str);

/// Registers the weather region from the separate `app-native` module.
#[tinto::app_extension]
pub fn add_weather(builder: TintoAppBuilder) -> TintoAppBuilder {
    builder.add_singleton(WeatherRegion("adriatic"))
}

/// A contract declared in the separate `app-native` module, implemented in TS and resolved in Rust
/// as `Arc<dyn WeatherSource>`.
#[tinto::contract]
pub trait WeatherSource {
    /// Returns the forecast for `city`.
    async fn forecast(&self, city: String) -> Result<String, String>;

    /// The station name published as a constant by the TS implementation.
    #[constant]
    fn station(&self) -> String;
}

/// Rust probe in `app-native` verifying both the extension's Rust service and the TS contract.
#[module]
pub struct WeatherProbe;

#[module]
impl WeatherProbe {
    /// Reads the region registered by `addWeather()` and calls the TS `WeatherSource` contract.
    pub async fn summary(
        services: Instance<ServiceProvider>,
        city: String,
    ) -> Result<String, String> {
        let (region, source) = services.with(|provider| -> Result<_, String> {
            let region = provider
                .services()
                .required_service::<WeatherRegion>()
                .map_err(|error| error.to_string())?;
            let source = provider
                .services()
                .required_service::<dyn WeatherSource>()
                .map_err(|error| error.to_string())?;
            Ok((region.0, source))
        })?;
        let station = source.station();
        let report = source.forecast(city).await?;
        Ok(format!("{region}:{station}:{report}"))
    }
}

/// A separate app native module using plain `#[nsh_core::element::native_module]` without calling
/// `tinto::__private::register`: it relies on `tinto` being registered in its own `"tinto"` UI set.
#[nsh_core::element::native_module("app-native")]
fn app_native(registry: &mut Registry) {
    registry
        .module::<WeatherProbe>()
        .class_extension::<add_weather>()
        .class_extension::<headless::HostFakes>()
        .contract::<dyn WeatherSource>();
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
        "tinto-nshm-multi-{}-{}",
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

/// NSH's `specifier_of` line scan (`nsh-cli/src/rust_app.rs`).
fn nsh_specifier_of(code: &str) -> Option<String> {
    code.lines().find_map(|line| {
        const ATTR: &str = "native_module";
        let attr = line.trim().strip_prefix("#[")?;
        let rest = attr[attr.find(ATTR)? + ATTR.len()..].trim_start();
        let rest = rest.strip_prefix('(')?.trim_start().strip_prefix('"')?;
        Some(rest[..rest.find('"')?].to_owned())
    })
}

#[test]
fn tinto_crate_is_a_valid_rust_nshm() {
    let manifest = include_str!("../Cargo.toml");
    assert!(
        manifest.contains("keywords = [\"nshm\"]"),
        "crates/tinto/Cargo.toml must declare keywords = [\"nshm\"]"
    );
    assert!(
        manifest.contains("nsh-core.workspace = true") || manifest.contains("nsh-core ="),
        "crates/tinto/Cargo.toml must depend on nsh-core in [dependencies]"
    );
    let lib_source = include_str!("../src/lib.rs");
    assert_eq!(nsh_specifier_of(lib_source).as_deref(), Some("tinto"));

    let set = tinto::registry();
    assert_eq!(set.specifier(), Some("tinto"));
    assert_eq!(set.undocumented(), Vec::<String>::new());

    let sets: Vec<Option<&str>> = set.sets().iter().map(|s| s.specifier()).collect();
    assert_eq!(sets, [Some("tinto"), Some("tinto/components")]);

    let ts = nsh_core::element::declarations(&set, &[]);
    for expected in [
        "export declare class TintoAppBuilder",
        "export declare class ServiceProvider",
        "export declare class ServiceToken",
        "export declare class OptionsToken",
        "export declare class OptionsBuilder",
    ] {
        assert!(ts.contains(expected), "missing `{expected}` in\n{ts}");
    }
}

#[test]
fn cross_module_declarations_merge_extensions_and_import_service_token() {
    let sets = [tinto::registry(), registry()];
    let description = Description::of(&sets);
    let specifiers: Vec<&str> = description
        .sets
        .iter()
        .map(|s| s.specifier.as_str())
        .collect();
    assert_eq!(specifiers, ["tinto", "tinto/components", "app-native"]);

    let defs = nsh_js::type_definitions(&description.sets);
    let tinto_dts = defs
        .iter()
        .find(|(path, _)| path == "tinto.d.ts")
        .map(|(_, body)| body.as_str())
        .expect("tinto.d.ts");
    let app_dts = defs
        .iter()
        .find(|(path, _)| path == "app-native.d.ts")
        .map(|(_, body)| body.as_str())
        .expect("app-native.d.ts");

    assert!(
        tinto_dts.contains("addWeather(): TintoAppBuilder;"),
        "cross-module app_extension missing from tinto.d.ts:\n{tinto_dts}"
    );
    assert!(
        app_dts.contains("export interface WeatherSource"),
        "contract interface missing from app-native.d.ts:\n{app_dts}"
    );
    assert!(
        app_dts
            .contains("export declare function weatherSourceToken(): ServiceToken<WeatherSource>;"),
        "contract token function missing from app-native.d.ts:\n{app_dts}"
    );
    assert!(
        app_dts.contains("ServiceToken") && app_dts.contains("\"./tinto\""),
        "app-native.d.ts must import ServiceToken from ./tinto:\n{app_dts}"
    );
}

const CROSS_MODULE_TSX: &str = r#"import { mount, signal, Text, View } from "nsh";
import { TintoAppBuilder } from "tinto";
import { Button } from "tinto/components";
import { WeatherProbe, weatherSourceToken } from "app-native";

const shown = signal("waiting");
new TintoAppBuilder()
  .addHostFakes()
  .addWeather()
  .addSingletonAs(weatherSourceToken(), () => ({
    station: "split-1",
    async forecast(city: string) {
      return `sunny in ${city}`;
    },
  }))
  .start()
  .then(async (services) => {
    const summary = await WeatherProbe.summary(services, "Split");
    shown.set(`done ${summary}`);
  })
  .catch((error) => shown.set(`done error:${error.message ?? error}`));

mount(() => (
  <View>
    <Button text="check" variant="primary" />
    <Text>{shown()}</Text>
  </View>
));
"#;

#[test]
fn cross_module_app_extension_and_contract_work_with_separate_tinto_set() {
    let sets = vec![tinto::registry(), registry()];
    // Also check `Registry::merged` directly.
    let _merged = Registry::merged(&sets);
    let shown = run_multi_set(sets, CROSS_MODULE_TSX);
    assert_eq!(shown, "done adriatic:split-1:sunny in Split");
}
