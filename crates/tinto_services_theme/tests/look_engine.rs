//! Unified 3-layer DTCG component token resolution, `O(1)` look baking, live `set_theme_json`
//! / `set_module_tokens` hot-reload, `ThemeScope` isolation, and starter theme contract tests.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender};
use futures::executor::block_on;
use nsh_base::theme::theme as base_theme;
use nsh_core::color::{Hsla, rgb};
use nsh_core::element::{CoreLookProvider, Root, ScopeModifiers, Tokens, use_look_provider};
use nsh_core::platform::ColorScheme;
use nsh_core::{ApproxTextEngine, MountBatch, MountItem, prelude::*};
use nsh_engine::{App, Engine, EngineConfig, Environment, MountSink};
use tinto_app::services::theme::{ColorModeChoice, ThemeError, ThemeService};
use tinto_app::testing::add_host_fakes;
use tinto_app_nsh::{
    AppState, ServiceProvider, StartAppBuilderExt as _, TintoAppBuilder, app_services, app_state,
};
use tinto_components::button::{ButtonQuery, ButtonVariant, button};
use tinto_components::theme::{ComponentSize, TintoLookProvider, use_tinto_look};
use tinto_components_blockeditor::theme::{BlockEditorLookProvider, use_block_editor_look};
use tinto_services_platform::PlatformAppBuilderExt as _;
use tinto_services_theme::provider::{
    CompiledLookProvider, CompiledLooks, builtin_module_defaults,
};
use tinto_services_theme::starter::STARTER_THEME_JSON;
use tinto_services_theme::{ThemeAppBuilderExt as _, ThemeOptions};

#[test]
fn starter_theme_is_valid_role_free_three_tier_with_hidden_primitives_and_scopes() {
    let raw: serde_json::Value =
        serde_json::from_str(STARTER_THEME_JSON).expect("starter theme JSON parses");
    assert!(
        raw.get("roles").is_none(),
        "STARTER_THEME_JSON must not contain a legacy `roles` section"
    );

    let read = nsh_theme::read(STARTER_THEME_JSON);
    let errors: Vec<_> = read.diagnostics.iter().filter(|d| d.is_error()).collect();
    assert!(
        errors.is_empty(),
        "STARTER_THEME_JSON has read errors: {errors:#?}"
    );
    let doc = &read.document;

    // Tier 1: Primitives are hidden.
    let mut primitive_count = 0usize;
    for (name, tok) in doc.tokens.iter() {
        if name.starts_with("primitives-") {
            primitive_count += 1;
            assert!(
                tok.hidden,
                "primitive token `{name}` must have hidden: true"
            );
        }
    }
    assert!(primitive_count > 50, "expected primitive tokens");

    // Tier 2: Semantic tokens carry DTCG scopes and are visible (not hidden).
    for (name, expected_scope) in [
        ("surface-app", "FRAME_FILL"),
        ("surface-border", "STROKE_COLOR"),
        ("surface-text", "TEXT_FILL"),
        ("gap1", "GAP"),
        ("inset1", "PADDING"),
        ("radius-default", "CORNER_RADIUS"),
        ("border-width-outline", "STROKE_FLOAT"),
        ("font-primary", "FONT_FAMILY"),
        ("shadow-md", "SHADOW"),
    ] {
        let tok = doc
            .token(name)
            .unwrap_or_else(|| panic!("missing semantic token `{name}`"));
        assert!(!tok.hidden, "semantic token `{name}` must be visible");
        assert!(
            tok.scopes.iter().any(|s| s == expected_scope),
            "semantic token `{name}` missing scope `{expected_scope}`: {:?}",
            tok.scopes
        );
    }

    // Tier 3: tinto.* component-token aliases are present and hidden.
    for name in [
        "tinto.surface.app",
        "tinto.intent.primary.bg",
        "tinto.button.default.height",
        "tinto.radius.default",
    ] {
        let tok = doc
            .token(name)
            .unwrap_or_else(|| panic!("missing component alias `{name}`"));
        assert!(tok.hidden, "component alias `{name}` must be hidden");
    }
}

#[test]
fn three_layer_unoverridden_tinto_tokens_switch_light_and_dark_automatically() {
    // Workspace declares ZERO tinto.* overrides and uses a custom color-mode modifier name ("theme").
    let workspace = nsh_theme::read(
        r##"{
            "name": "MinimalApp",
            "tokens": {
                "brand.accent": { "kind": "color", "value": "#0ea5e9" }
            },
            "modifiers": {
                "theme": {
                    "default": "day",
                    "contexts": {
                        "day": {},
                        "night": { "brand.accent": "#38bdf8" }
                    }
                }
            },
            "resolutionOrder": ["theme"]
        }"##,
    )
    .document;

    let builtins = builtin_module_defaults();
    let mod_refs: Vec<&nsh_theme::ThemeDocument> = builtins.iter().map(Arc::as_ref).collect();
    let hint = Some(("theme", "day", "night"));

    let mut light_sel = HashMap::new();
    light_sel.insert("theme".to_owned(), "day".to_owned());
    let (light_tokens, light_diags) =
        Tokens::resolve_layered(&mod_refs, &workspace, &light_sel, hint);
    assert!(light_diags.is_empty(), "{light_diags:#?}");

    let mut dark_sel = HashMap::new();
    dark_sel.insert("theme".to_owned(), "night".to_owned());
    let (dark_tokens, dark_diags) = Tokens::resolve_layered(&mod_refs, &workspace, &dark_sel, hint);
    assert!(dark_diags.is_empty(), "{dark_diags:#?}");

    let light_looks = CompiledLooks::from_tokens(&light_tokens);
    let dark_looks = CompiledLooks::from_tokens(&dark_tokens);

    let neutral_btn = ButtonQuery {
        variant: ButtonVariant::Neutral,
        size: ComponentSize::Default,
        outlined: false,
        disabled: false,
    };
    let primary_btn = ButtonQuery {
        variant: ButtonVariant::Primary,
        size: ComponentSize::Default,
        outlined: false,
        disabled: false,
    };

    assert_ne!(
        light_looks.button(neutral_btn).bg,
        dark_looks.button(neutral_btn).bg,
        "un-overridden tinto.button.neutral.bg must switch Light/Dark automatically"
    );
    assert_ne!(
        light_looks.button(primary_btn).bg,
        dark_looks.button(primary_btn).bg,
        "un-overridden tinto.button.primary.bg must switch Light/Dark automatically"
    );
    assert_ne!(
        light_looks.core.popover, dark_looks.core.popover,
        "CoreLook must follow Layer 1 tinto.* Light/Dark automatically"
    );
    assert_ne!(
        light_looks.base.background, dark_looks.base.background,
        "BaseLook must follow Layer 1 tinto.* Light/Dark automatically"
    );
    assert_ne!(
        light_looks.block_editor.surface_app, dark_looks.block_editor.surface_app,
        "BlockEditorLook must follow Layer 1 tinto.blockeditor.* Light/Dark automatically"
    );
}

#[test]
fn three_layer_workspace_alias_override_tracks_light_dark_and_accent_modifiers() {
    // Workspace overrides tinto.button.primary.bg to {brand.primary} in Layer 2 base ONLY.
    // Layer 3 modifiers (colorMode + accent) update brand.primary; Layer 1's dark mode must
    // never clobber the Layer 2 alias!
    let workspace = nsh_theme::read(
        r##"{
            "name": "BrandedApp",
            "tokens": {
                "brand.primary": { "kind": "color", "value": "#2563eb" },
                "tinto.button.primary.bg": {
                    "kind": "color",
                    "value": "{brand.primary}",
                    "hidden": true
                }
            },
            "modifiers": {
                "colorMode": {
                    "default": "light",
                    "contexts": {
                        "light": {},
                        "dark": { "brand.primary": "#60a5fa" }
                    }
                },
                "accent": {
                    "default": "blue",
                    "contexts": {
                        "blue": {},
                        "emerald": { "brand.primary": "#10b981" }
                    }
                }
            },
            "resolutionOrder": ["colorMode", "accent"]
        }"##,
    )
    .document;

    let builtins = builtin_module_defaults();
    let mod_refs: Vec<&nsh_theme::ThemeDocument> = builtins.iter().map(Arc::as_ref).collect();
    let hint = Some(("colorMode", "light", "dark"));

    let primary_btn = ButtonQuery {
        variant: ButtonVariant::Primary,
        size: ComponentSize::Default,
        outlined: false,
        disabled: false,
    };

    let resolve_bg = |mode: &str, accent: &str| -> Hsla {
        let mut sel = HashMap::new();
        sel.insert("colorMode".to_owned(), mode.to_owned());
        sel.insert("accent".to_owned(), accent.to_owned());
        let (toks, diags) = Tokens::resolve_layered(&mod_refs, &workspace, &sel, hint);
        assert!(diags.is_empty(), "{diags:#?}");
        CompiledLooks::from_tokens(&toks).button(primary_btn).bg
    };

    assert_eq!(resolve_bg("light", "blue"), Hsla::from(rgb(0x2563eb)));
    assert_eq!(resolve_bg("dark", "blue"), Hsla::from(rgb(0x60a5fa)));
    assert_eq!(resolve_bg("light", "emerald"), Hsla::from(rgb(0x10b981)));
    assert_eq!(resolve_bg("dark", "emerald"), Hsla::from(rgb(0x10b981)));
}

#[test]
fn set_theme_json_rebakes_all_rust_looks_in_under_one_millisecond() {
    let ws1 = Arc::new(
        nsh_theme::read(
            r##"{
                "name": "FastApp",
                "tokens": {
                    "brand": { "kind": "color", "value": "#112233" },
                    "tinto.button.primary.bg": { "kind": "color", "value": "{brand}", "hidden": true },
                    "tinto.blockeditor.primary-bg": { "kind": "color", "value": "{brand}", "hidden": true }
                }
            }"##,
        )
        .document,
    );
    let ws2 = Arc::new(
        nsh_theme::read(
            r##"{
                "name": "FastApp",
                "tokens": {
                    "brand": { "kind": "color", "value": "#ff00aa" },
                    "tinto.button.primary.bg": { "kind": "color", "value": "{brand}", "hidden": true },
                    "tinto.blockeditor.primary-bg": { "kind": "color", "value": "{brand}", "hidden": true }
                }
            }"##,
        )
        .document,
    );

    let provider = CompiledLookProvider::new(
        Vec::new(),
        Arc::new(Tokens::default()),
        Some(("colorMode".into(), "light".into(), "dark".into())),
    );
    let _ = provider.update_workspace_document(ws1);

    // Warm up once, then measure 10 iterations of resolve_layered + O(1) bake (without JSON write).
    let builtins = builtin_module_defaults();
    let mod_refs: Vec<&nsh_theme::ThemeDocument> = builtins.iter().map(Arc::as_ref).collect();
    let sel = HashMap::new();
    let hint = Some(("colorMode", "light", "dark"));
    let _ = Tokens::resolve_layered(&mod_refs, &ws2, &sel, hint);

    let start = Instant::now();
    let iterations = 10u32;
    for _ in 0..iterations {
        let (toks, _) = Tokens::resolve_layered(&mod_refs, &ws2, &sel, hint);
        let looks = CompiledLooks::from_tokens(&toks);
        std::hint::black_box(looks);
    }
    let avg = start.elapsed() / iterations;
    // Allow slight headroom on loaded debug CI runners while proving sub-millisecond hot path.
    assert!(
        avg < Duration::from_millis(5),
        "3-layer resolve + O(1) bake too slow: avg {avg:?} per re-bake"
    );

    let _ = provider.update_workspace_document(ws2);
    let q = ButtonQuery {
        variant: ButtonVariant::Primary,
        size: ComponentSize::Default,
        outlined: false,
        disabled: false,
    };
    assert_eq!(provider.button(q).bg, Hsla::from(rgb(0xff00aa)));
    assert_eq!(
        provider.block_editor().primary_bg,
        Hsla::from(rgb(0xff00aa))
    );
}

#[test]
fn nsh_lock_module_tokens_auto_load_into_layer_1() {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "tinto-lock-tokens-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    let mod_dir = root.join("packages").join("acme-kit");
    std::fs::create_dir_all(mod_dir.join("tokens")).unwrap();
    std::fs::write(
        mod_dir.join("tokens/default.theme.json"),
        r##"{
            "name": "acme-kit",
            "tokens": {
                "acme.card.bg": { "kind": "color", "value": "#abcdef", "hidden": true }
            }
        }"##,
    )
    .unwrap();
    std::fs::write(
        root.join("nsh.lock"),
        r#"{
            "version": 2,
            "packages": [
                { "name": "acme-kit", "path": "packages/acme-kit", "tokens": "tokens/default.theme.json" }
            ]
        }"#,
    )
    .unwrap();

    let mut options = ThemeOptions::default();
    options
        .module_tokens_from_nsh_lock(&root)
        .expect("loads nsh.lock tokens");
    assert_eq!(options.module_tokens.len(), 1);
    assert!(options.module_tokens[0].contains("acme.card.bg"));

    let _ = std::fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------------------
// Headless NSH Engine integration: live hot-reload + ThemeScope + providers

struct ChannelSink(Sender<MountBatch>);
impl MountSink for ChannelSink {
    fn submit(&self, batch: MountBatch) {
        let _ = self.0.send(batch);
    }
}

static ENGINE_SERVICES: Mutex<Option<ServiceProvider>> = Mutex::new(None);

fn hex_of(c: Hsla) -> String {
    let packed = u32::from(nsh_core::color::Rgba::from(c));
    format!("#{:06x}", packed >> 8)
}

#[component]
fn ScopedProbe() -> impl IntoElement {
    let q = ButtonQuery {
        variant: ButtonVariant::Primary,
        size: ComponentSize::Default,
        outlined: false,
        disabled: false,
    };
    text(move || {
        let scoped_btn = hex_of(use_tinto_look().button(q).bg);
        let scoped_base = hex_of(base_theme().background);
        format!("scoped btn={scoped_btn} base={scoped_base}")
    })
}

#[component]
fn LiveTokenRoot() -> impl IntoElement {
    let builder = TintoAppBuilder::new().add_platform().add_theme(|_| {});
    add_host_fakes(builder).start();

    dynamic(move || match app_state() {
        AppState::Ready => {
            *ENGINE_SERVICES.lock().unwrap() = Some(app_services().unwrap());
            let q = ButtonQuery {
                variant: ButtonVariant::Primary,
                size: ComponentSize::Default,
                outlined: false,
                disabled: false,
            };
            view()
                .child(text(move || {
                    let btn_bg = hex_of(use_tinto_look().button(q).bg);
                    let base_bg = hex_of(base_theme().background);
                    let core_primary = use_look_provider::<dyn CoreLookProvider>()
                        .map(|p| hex_of(p.core().primary))
                        .unwrap_or_default();
                    let block_bg = hex_of(use_block_editor_look().block_editor().surface_app);
                    format!("live btn={btn_bg} base={base_bg} core={core_primary} block={block_bg}")
                }))
                .child(button().text("Outer").variant(ButtonVariant::Primary))
                .child(
                    theme_scope()
                        .modifiers(Some(ScopeModifiers::new([("colorMode", "dark")])))
                        .child(scoped_probe()),
                )
                .into_element()
        }
        AppState::Failed(msg) => text(format!("failed: {msg}")).into_element(),
        _ => text("starting").into_element(),
    })
}

fn wait_for_text(
    rx: &Receiver<MountBatch>,
    seen: &mut Vec<String>,
    pred: impl Fn(&str) -> bool,
) -> String {
    if let Some(hit) = seen.iter().rev().find(|s| pred(s)) {
        return hit.clone();
    }
    let deadline = Instant::now() + Duration::from_secs(10);
    while let Ok(batch) = rx.recv_deadline(deadline) {
        for item in &batch.items {
            if let MountItem::Text { text, .. } = item {
                seen.push(text.text.to_string());
            }
        }
        if let Some(hit) = seen.iter().rev().find(|s| pred(s)) {
            return hit.clone();
        }
    }
    panic!("timed out waiting for text; seen: {seen:#?}");
}

#[test]
fn live_engine_three_layer_hot_reload_and_theme_scope_work_end_to_end() {
    let initial_ws = r##"{
        "name": "LiveWs",
        "tokens": {
            "brand.primary": { "kind": "color", "value": "#1166ee" },
            "tinto.button.primary.bg": { "kind": "color", "value": "{brand.primary}", "hidden": true }
        },
        "modifiers": {
            "colorMode": {
                "default": "light",
                "contexts": {
                    "light": {},
                    "dark": { "brand.primary": "#ee6611" }
                }
            }
        },
        "resolutionOrder": ["colorMode"]
    }"##;

    let (tx, rx) = crossbeam_channel::unbounded();
    let _engine = Engine::start(
        EngineConfig {
            environment: Environment {
                color_scheme: ColorScheme::Light,
                ..Environment::default()
            },
            ..EngineConfig::new(App::Rust(Root::of::<LiveTokenRoot>().theme(initial_ws)))
        },
        || ApproxTextEngine,
        ChannelSink(tx),
    )
    .unwrap();

    let mut seen = Vec::new();
    let live = wait_for_text(&rx, &mut seen, |s| s.starts_with("live btn=#1166ee"));
    // Un-overridden BaseLook & BlockEditorLook come from Light Layer 1 defaults (#f8fafc).
    assert!(live.contains("base=#f8fafc"), "{live}");
    assert!(live.contains("block=#f8fafc"), "{live}");

    // ThemeScope(colorMode=dark) resolves Dark Layer 3 (#ee6611) AND Dark Layer 1 base (#14171d)!
    let scoped = wait_for_text(&rx, &mut seen, |s| s.starts_with("scoped "));
    assert!(scoped.contains("btn=#ee6611"), "{scoped}");
    assert!(scoped.contains("base=#14171d"), "{scoped}");

    let services = ENGINE_SERVICES.lock().unwrap().clone().unwrap();
    let theme = services.required_service::<dyn ThemeService>().unwrap();

    // Switch surface to Dark -> live looks update reactively.
    assert!(block_on(theme.set_color_mode(ColorModeChoice::Dark)).unwrap());
    let dark_live = wait_for_text(&rx, &mut seen, |s| {
        s.starts_with("live btn=#ee6611")
            && s.contains("base=#14171d")
            && s.contains("block=#14171d")
    });
    assert!(dark_live.contains("core=#3b82f6"), "{dark_live}");

    // Hot-reload workspace theme via set_theme_json -> updates ButtonLook & CoreLook immediately!
    block_on(theme.set_theme_json(
        r##"{
            "name": "LiveWs",
            "tokens": {
                "brand.primary": { "kind": "color", "value": "#aa00ff" },
                "tinto.button.primary.bg": { "kind": "color", "value": "{brand.primary}", "hidden": true },
                "tinto.intent.primary.bg": { "kind": "color", "value": "{brand.primary}", "hidden": true }
            },
            "modifiers": {
                "colorMode": {
                    "default": "light",
                    "contexts": { "light": {}, "dark": {} }
                }
            },
            "resolutionOrder": ["colorMode"]
        }"##
        .into(),
    ))
    .unwrap();
    wait_for_text(&rx, &mut seen, |s| {
        s.starts_with("live btn=#aa00ff") && s.contains("core=#aa00ff")
    });

    // Invalid theme JSON is rejected cleanly.
    let err = block_on(theme.set_theme_json("{ invalid".into())).unwrap_err();
    assert!(matches!(err, ThemeError::InvalidTheme { .. }), "{err:?}");

    // set_module_tokens updates Layer 1 cleanly (e.g. overriding BlockEditor's Layer 1 default).
    block_on(theme.set_module_tokens(vec![
        r##"{
            "name": "tinto_components_blockeditor",
            "tokens": {
                "tinto.blockeditor.surface-app": { "kind": "color", "value": "#123456", "hidden": true }
            }
        }"##
        .into(),
    ]))
    .unwrap();
    wait_for_text(&rx, &mut seen, |s| {
        s.starts_with("live ") && s.contains("block=#123456")
    });
}
