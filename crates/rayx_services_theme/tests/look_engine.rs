//! End-to-end tests for the `O(1)` `*.look.json` engine, validation diagnostics, starter theme &
//! look templates, live `set_look_json` hot-reload, `ThemeScope` lazy caching, `look_asset`
//! loading, and custom `LookTableCompiler` hooks.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender};
use futures::executor::block_on;
use nsh_core::color::{Hsla, Rgba, rgb};
use nsh_core::element::look::{ComponentLookSchema, core_look_schemas, set_look_provider, use_look_provider};
use nsh_core::element::{Root, ScopeModifiers, Signal, Tokens};
use nsh_core::platform::ColorScheme;
use nsh_core::{ApproxTextEngine, MountBatch, MountItem, NodeId, prelude::*};
use nsh_engine::{App, Engine, EngineConfig, Environment, MountSink};
use rayx_app::services::assets::{AssetCatalog, AssetService};
use rayx_app::services::theme::{ColorModeChoice, ThemeError, ThemeService};
use rayx_app::testing::{FakeAssets, add_host_fakes};
use rayx_app_nsh::{AppState, RayXAppBuilder, ServiceProvider, StartAppBuilderExt as _, app_services, app_state};
use rayx_components::button::{ButtonLook, ButtonQuery, ButtonVariant, button};
use rayx_components::theme::ComponentSize;
use rayx_services_platform::PlatformAppBuilderExt as _;
use rayx_services_theme::look_json::{LookDocument, parse_look_json, validate_look_json};
use rayx_services_theme::provider::{CompiledLooks, LookTableCompiler};
use rayx_services_theme::starter::{STARTER_LOOK_JSON, STARTER_THEME_JSON};
use rayx_services_theme::ThemeAppBuilderExt as _;

fn all_schemas() -> Vec<ComponentLookSchema> {
    let mut schemas = Vec::new();
    schemas.extend(core_look_schemas());
    schemas.extend(nsh_base::theme::look_schemas());
    schemas.extend(rayx_components::theme::look_schemas());
    schemas.extend(rayx_components_blockeditor::theme::look_schemas());
    schemas.extend(rayx_components_nodeeditor::look_schemas());
    schemas
}

fn rgba_u32(color: Hsla) -> u32 {
    u32::from(Rgba::from(color))
}

#[test]
fn starter_theme_has_zero_roles_and_resolves_cleanly_across_modifiers() {
    let raw: serde_json::Value =
        serde_json::from_str(STARTER_THEME_JSON).expect("starter theme JSON parses");
    assert!(
        raw.get("roles").is_none(),
        "starter theme must have zero roles"
    );

    let read = nsh_theme::read(STARTER_THEME_JSON);
    assert_eq!(read.diagnostics, Vec::new(), "starter theme diagnostics");

    let doc = Arc::new(read.document);
    for picks in [
        vec![],
        vec![("colorMode", "dark")],
        vec![("colorMode", "light"), ("accent", "blue"), ("density", "touch")],
        vec![("colorMode", "dark"), ("accent", "sky"), ("os", "macos")],
    ] {
        let mut selection = nsh_theme::Selection::new();
        for (modifier, context) in &picks {
            selection = selection.with(*modifier, *context);
        }
        let (_, diagnostics) = Tokens::resolve(Arc::clone(&doc), selection, Vec::new());
        let errors: Vec<_> = diagnostics
            .into_iter()
            .filter(|d| d.severity == nsh_theme::Severity::Error)
            .collect();
        assert_eq!(errors, Vec::new(), "picks {picks:?} had errors");
    }
}

#[test]
fn starter_look_validates_cleanly_against_all_schemas_and_starter_theme() {
    let read = nsh_theme::read(STARTER_THEME_JSON);
    assert_eq!(read.diagnostics, Vec::new());
    let schemas = all_schemas();
    let diagnostics = validate_look_json(STARTER_LOOK_JSON, &schemas, Some(&read.document));
    assert_eq!(
        diagnostics,
        Vec::new(),
        "starter rayx.look.json must validate with zero diagnostics"
    );
}

#[test]
fn validate_look_json_reports_all_six_contract_diagnostics() {
    let read = nsh_theme::read(STARTER_THEME_JSON);
    let schemas = all_schemas();

    // 1. look-invalid-json
    let invalid = validate_look_json("{ not json", &schemas, Some(&read.document));
    assert!(
        invalid.iter().any(|d| d.code == "look-invalid-json"),
        "{invalid:?}"
    );

    // 2. look-unknown-component
    let unknown_comp = validate_look_json(
        r#"{ "components": { "rayx/components::GhostWidget": [] } }"#,
        &schemas,
        Some(&read.document),
    );
    assert!(
        unknown_comp
            .iter()
            .any(|d| d.code == "look-unknown-component"),
        "{unknown_comp:?}"
    );

    // 3. look-unknown-axis (both unknown axis key and unknown axis value)
    let unknown_axis = validate_look_json(
        r#"{ "components": { "Button": [{ "when": { "flavor": "spicy", "variant": "neon" }, "set": {} }] } }"#,
        &schemas,
        Some(&read.document),
    );
    assert_eq!(
        unknown_axis
            .iter()
            .filter(|d| d.code == "look-unknown-axis")
            .count(),
        2,
        "{unknown_axis:?}"
    );

    // 4. look-unknown-field
    let unknown_field = validate_look_json(
        r##"{ "components": { "Button": [{ "set": { "sparkle": "#ffffff" } }] } }"##,
        &schemas,
        Some(&read.document),
    );
    assert!(
        unknown_field.iter().any(|d| d.code == "look-unknown-field"),
        "{unknown_field:?}"
    );

    // 5. look-missing-token
    let missing_token = validate_look_json(
        r#"{ "components": { "Button": [{ "set": { "bg": "{nonexistent-token}" } }] } }"#,
        &schemas,
        Some(&read.document),
    );
    assert!(
        missing_token.iter().any(|d| d.code == "look-missing-token"),
        "{missing_token:?}"
    );

    // 6. look-type-mismatch (passing a number token into a color field, and literal mismatch)
    let type_mismatch = validate_look_json(
        r##"{ "components": { "Button": [{ "set": { "bg": "{radius-default}", "height": "#ff0000" } }] } }"##,
        &schemas,
        Some(&read.document),
    );
    assert_eq!(
        type_mismatch
            .iter()
            .filter(|d| d.code == "look-type-mismatch")
            .count(),
        2,
        "{type_mismatch:?}"
    );
}

#[test]
fn compiled_looks_builds_flat_72_button_table_from_starter_theme() {
    let theme_doc = Arc::new(nsh_theme::read(STARTER_THEME_JSON).document);
    let look_doc = parse_look_json(STARTER_LOOK_JSON).expect("starter look parses");

    let (light_tokens, _) = Tokens::resolve(
        Arc::clone(&theme_doc),
        nsh_theme::Selection::new().with("colorMode", "light"),
        Vec::new(),
    );
    let (dark_tokens, _) = Tokens::resolve(
        Arc::clone(&theme_doc),
        nsh_theme::Selection::new().with("colorMode", "dark"),
        Vec::new(),
    );

    let light = CompiledLooks::compile(&look_doc, &light_tokens);
    let dark = CompiledLooks::compile(&look_doc, &dark_tokens);

    let neutral_default = ButtonQuery::default();
    let primary_default = ButtonQuery {
        variant: ButtonVariant::Primary,
        ..ButtonQuery::default()
    };
    let danger_default = ButtonQuery {
        variant: ButtonVariant::Danger,
        ..ButtonQuery::default()
    };
    let small_primary = ButtonQuery {
        size: ComponentSize::Small,
        ..ButtonQuery::default()
    };
    let large_primary = ButtonQuery {
        size: ComponentSize::Large,
        ..ButtonQuery::default()
    };

    let light_neutral = &light.button[neutral_default.index()];
    let dark_neutral = &dark.button[neutral_default.index()];
    let light_primary = &light.button[primary_default.index()];
    let light_danger = &light.button[danger_default.index()];

    assert_eq!(
        rgba_u32(light_neutral.bg),
        rgba_u32(light_tokens.color("intent-neutral-bg").unwrap())
    );
    assert_eq!(
        rgba_u32(dark_neutral.bg),
        rgba_u32(dark_tokens.color("intent-neutral-bg").unwrap())
    );
    assert_ne!(rgba_u32(light_neutral.bg), rgba_u32(dark_neutral.bg));
    assert_eq!(
        rgba_u32(light_primary.bg),
        rgba_u32(light_tokens.color("intent-primary-bg").unwrap())
    );
    assert_ne!(rgba_u32(light_primary.bg), rgba_u32(light_danger.bg));
    assert!(
        light.button[small_primary.index()].height < light.button[large_primary.index()].height
    );
}

// ---------------------------------------------------------------------------------------------
// Live headless engine tests

struct ChannelSink(Sender<MountBatch>);

impl MountSink for ChannelSink {
    fn submit(&self, batch: MountBatch) {
        let _ = self.0.send(batch);
    }
}

#[derive(Default)]
struct Screen {
    parents: HashMap<NodeId, NodeId>,
    texts: HashMap<NodeId, String>,
    ids: HashMap<String, NodeId>,
    backgrounds: HashMap<NodeId, u32>,
}

impl Screen {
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
                    self.backgrounds.remove(id);
                    self.ids.retain(|_, node| node != id);
                }
                MountItem::Text { id, text, .. } => {
                    self.texts.insert(*id, text.text.to_string());
                }
                MountItem::ViewProps { id, props } => {
                    if let Some(test_id) = &props.test_id {
                        self.ids.insert(test_id.to_string(), *id);
                    }
                }
                MountItem::ViewStyle { id, style } => {
                    self.backgrounds.insert(*id, style.background_color.0);
                }
                _ => {}
            }
        }
    }

    fn text_shown(&self, needle: &str) -> bool {
        self.texts.values().any(|t| t == needle)
    }

    fn background_of(&self, test_id: &str) -> Option<u32> {
        let id = self.ids.get(test_id)?;
        self.backgrounds.get(id).copied()
    }
}

struct LiveSurface {
    _engine: Engine,
    rx: Receiver<MountBatch>,
    screen: Screen,
}

impl LiveSurface {
    fn start(root: Root, scheme: ColorScheme) -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        let engine = Engine::start(
            EngineConfig {
                ui_sets: vec![nsh_base::registry(), rayx_components::set()],
                environment: Environment {
                    color_scheme: scheme,
                    ..Environment::default()
                },
                ..EngineConfig::new(App::Rust(root.theme(STARTER_THEME_JSON)))
            },
            || ApproxTextEngine,
            ChannelSink(tx),
        )
        .unwrap();
        Self {
            _engine: engine,
            rx,
            screen: Screen::default(),
        }
    }

    fn wait(&mut self, until: impl Fn(&Screen) -> bool) -> bool {
        if until(&self.screen) {
            return true;
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        while let Ok(batch) = self.rx.recv_deadline(deadline) {
            self.screen.apply(&batch);
            if until(&self.screen) {
                return true;
            }
        }
        false
    }
}

/// Custom look provider trait + compiler to verify extensibility (e.g. third-party / host controls).
trait CustomControlLookProvider: Send + Sync + 'static {
    fn accent_color(&self) -> Hsla;
}

struct CompiledCustomControlProvider {
    color: Arc<Mutex<Hsla>>,
    revision: Option<Signal<u64>>,
}

impl CustomControlLookProvider for CompiledCustomControlProvider {
    fn accent_color(&self) -> Hsla {
        if let Some(rev) = self.revision {
            let _ = rev.get();
        }
        *self.color.lock().unwrap()
    }
}

struct CustomControlCompiler {
    compiles: Arc<AtomicUsize>,
    color: Arc<Mutex<Hsla>>,
}

impl LookTableCompiler for CustomControlCompiler {
    fn compile_and_provide(
        &self,
        _doc: &Arc<LookDocument>,
        active_tokens: &Arc<Tokens>,
        revision: Option<Signal<u64>>,
    ) {
        self.compiles.fetch_add(1, Ordering::SeqCst);
        let color = active_tokens
            .color("intent-neutral-bg")
            .unwrap_or_else(|| Hsla::from(rgb(0x223344)));
        *self.color.lock().unwrap() = color;
        set_look_provider::<dyn CustomControlLookProvider>(Arc::new(
            CompiledCustomControlProvider {
                color: Arc::clone(&self.color),
                revision,
            },
        ));
    }
}

static ENGINE_SERVICES: Mutex<Option<ServiceProvider>> = Mutex::new(None);
static COMPILER_CALLS: Mutex<Option<Arc<AtomicUsize>>> = Mutex::new(None);
static SCOPED_LOOK: Mutex<Option<ButtonLook>> = Mutex::new(None);

#[component]
fn ScopedButtonProbe() -> impl IntoElement {
    effect(move || {
        let look = ButtonLook::of(ButtonVariant::Neutral, ComponentSize::Default, false, false);
        *SCOPED_LOOK.lock().unwrap() = Some(look);
    });
    text("scoped-ready")
}

#[component]
fn CustomControlProbe() -> impl IntoElement {
    let custom_bg = computed(move || {
        use_look_provider::<dyn CustomControlLookProvider>()
            .map(|p| p.accent_color())
            .unwrap_or_else(|| Hsla::from(rgb(0x000000)))
    });
    view()
        .test_id("custom-control")
        .bg(move || custom_bg.get())
        .w(px(20.0))
        .h(px(20.0))
}

#[component]
fn LookEngineHarness() -> impl IntoElement {
    let compiles = Arc::new(AtomicUsize::new(0));
    *COMPILER_CALLS.lock().unwrap() = Some(Arc::clone(&compiles));
    let compiler: Arc<dyn LookTableCompiler> = Arc::new(CustomControlCompiler {
        compiles,
        color: Arc::new(Mutex::new(Hsla::from(rgb(0x000000)))),
    });

    let builder = RayXAppBuilder::new().add_platform().add_theme(move |options| {
        options
            .look_json(STARTER_LOOK_JSON)
            .look_compiler(Arc::clone(&compiler));
    });
    add_host_fakes(builder).start();

    let dark_modifiers = ScopeModifiers(Arc::from([(Box::from("colorMode"), Box::from("dark"))]));

    dynamic(move || match app_state() {
        AppState::Ready => {
            *ENGINE_SERVICES.lock().unwrap() = Some(app_services().unwrap());
            view()
                .child(
                    button()
                        .test_id("primary-btn")
                        .variant(ButtonVariant::Neutral)
                        .text("Save"),
                )
                .child(custom_control_probe())
                .child(
                    nsh_core::element::theme_scope()
                        .modifiers(Some(dark_modifiers.clone()))
                        .child(scoped_button_probe()),
                )
                .child(text("engine-ready"))
                .into_element()
        }
        AppState::Failed(message) => text(format!("failed: {message}")).into_element(),
        _ => text("starting").into_element(),
    })
}

#[test]
fn live_engine_hot_reloads_looks_switches_color_mode_scopes_and_runs_custom_compiler() {
    *ENGINE_SERVICES.lock().unwrap() = None;
    *SCOPED_LOOK.lock().unwrap() = None;

    let theme_doc = Arc::new(nsh_theme::read(STARTER_THEME_JSON).document);
    let (light_tokens, _) = Tokens::resolve(
        Arc::clone(&theme_doc),
        nsh_theme::Selection::new().with("colorMode", "light"),
        Vec::new(),
    );
    let (dark_tokens, _) = Tokens::resolve(
        Arc::clone(&theme_doc),
        nsh_theme::Selection::new().with("colorMode", "dark"),
        Vec::new(),
    );
    let light_primary = rgba_u32(light_tokens.color("intent-neutral-bg").unwrap());
    let dark_primary = rgba_u32(dark_tokens.color("intent-neutral-bg").unwrap());
    assert_ne!(light_primary, dark_primary);

    let mut surface = LiveSurface::start(Root::of::<LookEngineHarness>(), ColorScheme::Light);
    assert!(
        surface.wait(|s| {
            s.text_shown("engine-ready")
                && s.text_shown("scoped-ready")
                && s.background_of("primary-btn") == Some(light_primary)
                && s.background_of("custom-control") == Some(light_primary)
        }),
        "initial light look did not match starter theme: primary={:?} custom={:?}",
        surface.screen.background_of("primary-btn"),
        surface.screen.background_of("custom-control")
    );

    // ThemeScope subtree lazily compiled dark tokens even though root is light.
    let scoped = SCOPED_LOOK
        .lock()
        .unwrap()
        .clone()
        .expect("scoped look measured");
    assert_eq!(rgba_u32(scoped.bg), dark_primary);

    let services = ENGINE_SERVICES.lock().unwrap().clone().unwrap();
    let theme = services.required_service::<dyn ThemeService>().unwrap();
    let compiles = COMPILER_CALLS.lock().unwrap().clone().unwrap();
    let before_dark = compiles.load(Ordering::SeqCst);
    assert!(before_dark >= 1);

    // Switch colorMode -> Dark: O(1) reactive update on both Button and CustomControl.
    assert!(block_on(theme.set_color_mode(ColorModeChoice::Dark)).unwrap());
    assert!(
        surface.wait(|s| {
            s.background_of("primary-btn") == Some(dark_primary)
                && s.background_of("custom-control") == Some(dark_primary)
        }),
        "dark look did not apply: primary={:?} custom={:?}",
        surface.screen.background_of("primary-btn"),
        surface.screen.background_of("custom-control")
    );
    assert!(compiles.load(Ordering::SeqCst) > before_dark);

    // Live hot-reload via set_look_json: overrides primary button bg to #ff00aa in O(1).
    let hot_color = rgba_u32(Hsla::from(rgb(0xff00aa)));
    let before_hot = compiles.load(Ordering::SeqCst);
    block_on(theme.set_look_json(
        r##"{ "components": { "Button": [{ "set": { "bg": "#ff00aa" } }] } }"##.into(),
    ))
    .unwrap();
    assert!(
        surface.wait(|s| s.background_of("primary-btn") == Some(hot_color)),
        "hot-reloaded look did not apply: {:?}",
        surface.screen.background_of("primary-btn")
    );
    assert!(compiles.load(Ordering::SeqCst) > before_hot);

    // Invalid JSON is rejected with ThemeError::InvalidLook and preserves active look.
    let err = block_on(theme.set_look_json("{ broken".into())).unwrap_err();
    assert!(matches!(err, ThemeError::InvalidLook { .. }), "{err:?}");
    assert_eq!(surface.screen.background_of("primary-btn"), Some(hot_color));
}

#[component]
fn LookAssetHarness() -> impl IntoElement {
    let mut catalog = AssetCatalog::builder();
    catalog
        .add_manifest_text("app", r#"files = ["themes/custom.look.json"]"#)
        .unwrap();
    let fake_assets = FakeAssets::new(catalog.build()).file(
        "@app/themes/custom.look.json",
        r##"{ "components": { "Button": [{ "set": { "bg": "#12ab34" } }] } }"##,
    );

    let mut builder = RayXAppBuilder::new()
        .add_platform()
        .add_theme(|options| {
            options.look_asset("themes/custom.look.json");
        });
    builder = add_host_fakes(builder);
    builder
        .services
        .add_singleton_as::<dyn AssetService>(fake_assets as Arc<dyn AssetService>);
    builder.start();

    dynamic(move || match app_state() {
        AppState::Ready => view()
            .child(button().test_id("asset-btn").text("Asset"))
            .child(text("asset-ready"))
            .into_element(),
        AppState::Failed(message) => text(format!("failed: {message}")).into_element(),
        _ => text("starting").into_element(),
    })
}

#[test]
fn look_asset_loads_look_document_via_asset_service_on_startup() {
    let expected = rgba_u32(Hsla::from(rgb(0x12ab34)));
    let mut surface = LiveSurface::start(Root::of::<LookAssetHarness>(), ColorScheme::Light);
    assert!(
        surface.wait(|s| {
            s.text_shown("asset-ready") && s.background_of("asset-btn") == Some(expected)
        }),
        "look_asset did not apply: {:?} (texts: {:?})",
        surface.screen.background_of("asset-btn"),
        surface.screen.texts
    );
}
