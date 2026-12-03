//! The theme service's bridge to NSH on its surface: everything NSH-bound. It applies the
//! service's picks (`set_modifier`), appearances (`set_color_scheme`), Layer 1 module defaults,
//! and live workspace theme updates on the engine thread, watches NSH's `modifiers()` for the
//! published snapshot, and watches NSH's `tokens()` to re-resolve the 3-layer stack and re-bake
//! the surface's `O(1)` [`CompiledLookProvider`] tables once per change. Outside an engine there
//! is no bridge.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use futures::StreamExt as _;
use futures::channel::mpsc::unbounded;
use futures::channel::oneshot;
use nsh_core::element::{
    ModifierAxis, modifiers, runtime_entered, set_modifier, set_theme, start_task, tokens,
};
use nsh_core::prelude::{Appearance, Owner, dark, effect, set_color_scheme, spawn, untracked};
use tinto_app::services::theme::{ColorModeChoice, ThemeModifier};

use crate::options::ThemeOptions;
use crate::provider::{CompiledLookProvider, parse_module_docs};
use crate::service::{Action, Bridge, Provisional, TintoTheme};

/// Whether this runs where an engine runs Rust code (else there is no NSH to tell).
pub(crate) fn in_engine() -> bool {
    runtime_entered()
}

/// The modifiers NSH shows, as the contract has them.
fn shown(axes: Vec<ModifierAxis>) -> Vec<ThemeModifier> {
    axes.into_iter()
        .map(|axis| ThemeModifier {
            name: axis.name.into(),
            contexts: axis.contexts.into_iter().map(Into::into).collect(),
            default: axis.default.into(),
            selected: axis.selected.into(),
        })
        .collect()
}

fn appearance(choice: ColorModeChoice) -> Appearance {
    match choice {
        ColorModeChoice::System => Appearance::System,
        ColorModeChoice::Light => Appearance::Light,
        ColorModeChoice::Dark => Appearance::Dark,
    }
}

/// What NSH shows on this engine thread's surface, for a synchronous call from JS, where NSH's
/// reactive runtime is not entered and it cannot be read: whether it is dark, and the active
/// document's modifiers. [`follow_shown`] keeps it current.
#[derive(Clone, Default)]
struct Shown {
    dark: bool,
    modifiers: Vec<ThemeModifier>,
}

thread_local! {
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
    static SURFACE_PROVIDER: RefCell<Option<Arc<CompiledLookProvider>>> = const { RefCell::new(None) };
}

/// Keeps [`SHOWN`] on what the surface shows, from before the app's first op on (the set's
/// setup, `register`'s), and installs the surface's provisional [`CompiledLookProvider`] so
/// `addTheme`'s synchronous call in JS updates it before `mount()` renders the first frame.
pub(crate) fn follow_shown() {
    if !in_engine() {
        return;
    }
    Owner::detached().run(|| {
        let provider = CompiledLookProvider::new(Vec::new(), untracked(tokens), None);
        provider.install_on_surface();
        SURFACE_PROVIDER.with_borrow_mut(|slot| *slot = Some(Arc::clone(&provider)));
        effect(move || {
            let is_dark = dark();
            let now = Shown {
                dark: is_dark,
                modifiers: shown(modifiers()),
            };
            SHOWN.with_borrow_mut(|shown| *shown = Some(now));
            let active = tokens();
            untracked(|| {
                let _ = provider.sync_from_surface(active, Some(is_dark));
            });
        });
    });
}

/// Whether this runs inside a synchronous call from JS (a class member, a class extension's
/// method), where NSH queues theme writes with the call's turn: NSH starts a core task there,
/// and nowhere else outside its runtime.
fn in_js_call() -> bool {
    !in_engine() && start_task(async {}).is_ok()
}

/// What NSH shows where the builder runs: read in NSH's runtime (a Rust root), else as
/// [`follow_shown`] last saw it in a synchronous call from JS (TS's `addTheme`); `None` outside
/// an engine.
fn shown_now() -> Option<Shown> {
    if in_engine() {
        return Some(Shown {
            dark: untracked(dark),
            modifiers: shown(untracked(modifiers)),
        });
    }
    if in_js_call() {
        return SHOWN.with_borrow(Clone::clone);
    }
    None
}

/// The builder's provisional pick, synchronous where it runs (while a Rust root is built, or in
/// TS's `addTheme` call before `mount`), so it reaches the app's first frame: `options`' start
/// contexts, the light/dark context of its choice, and (when in an engine) provisional
/// installation of the `O(1)` [`CompiledLookProvider`] on the surface before the first frame.
pub(crate) fn provisional_pick(options: &ThemeOptions) -> Provisional {
    let mut provisional = Provisional::default();
    let Some(now) = shown_now() else {
        return provisional;
    };
    let has = |modifier: &str, context: &str| {
        now.modifiers
            .iter()
            .any(|axis| axis.name == modifier && axis.has_context(context))
    };
    let mut provisional_selection = HashMap::new();
    for axis in &now.modifiers {
        provisional_selection.insert(axis.name.clone(), axis.selected.clone());
    }
    for (modifier, context) in options.valid_contexts() {
        if has(modifier, context) {
            set_modifier(modifier, context);
            provisional_selection.insert(modifier.to_owned(), context.to_owned());
        }
    }
    let color = &options.color_mode;
    let choice = color.choice;
    if matches!(choice, ColorModeChoice::Light | ColorModeChoice::Dark) {
        set_color_scheme(appearance(choice));
        provisional.appearance = Some(choice);
    }
    let context = match choice {
        ColorModeChoice::System if now.dark => &color.dark,
        ColorModeChoice::System | ColorModeChoice::Light => &color.light,
        ColorModeChoice::Dark => &color.dark,
    };
    if !color.modifier.trim().is_empty() && has(&color.modifier, context) {
        set_modifier(&color.modifier, context);
        provisional.color_pick = Some(context.clone());
        provisional_selection.insert(color.modifier.clone(), context.clone());
    } else if !color.modifier.trim().is_empty() {
        provisional_selection.insert(color.modifier.clone(), context.clone());
    }
    let extra_docs = parse_module_docs(&options.module_tokens).unwrap_or_default();
    let hint = options.color_mode.owned_hint();
    if let Some(provider) = SURFACE_PROVIDER.with_borrow(Clone::clone) {
        let _ = provider.update_module_defaults(extra_docs, hint);
        provider.update_selection(provisional_selection);
        provisional.look_provider = Some(provider);
    } else if in_engine() {
        let provider = CompiledLookProvider::new(extra_docs, untracked(tokens), hint);
        provider.update_selection(provisional_selection);
        provider.install_on_surface();
        provisional.look_provider = Some(provider);
    }
    provisional
}

/// Applies `action` to NSH.
fn apply(action: Action, provider: &CompiledLookProvider) {
    match action {
        Action::Pick { modifier, context } => set_modifier(&modifier, &context),
        Action::Appearance(choice) => set_color_scheme(appearance(choice)),
        Action::ApplyModuleTokens { docs, done } => {
            if let Some(composed) = provider.update_module_defaults(docs, None) {
                let _ = set_theme(Some(&composed));
            }
            if let Some(done) = done {
                let _ = done.send(());
            }
        }
        Action::ApplyTheme { doc, done } => {
            let composed = provider.update_workspace_document(doc);
            let _ = set_theme(Some(&composed));
            if let Some(done) = done {
                let _ = done.send(());
            }
        }
        Action::Flushed(done) => {
            let _ = done.send(());
        }
    }
}

/// Gives `theme` what NSH shows now.
fn theme_now(theme: &std::sync::Weak<TintoTheme>) {
    if let Some(theme) = theme.upgrade() {
        theme.observe(shown(untracked(modifiers)));
    }
}

/// Starts `theme`'s bridge on the surface whose engine thread this is (startup's), installs and
/// reconciles the `O(1)` [`CompiledLookProvider`] for all built-in libraries and Layer 1 module
/// defaults, and resolves once the start picks and color mode were applied; outside an engine it
/// does nothing.
pub(crate) async fn start_bridge(theme: &Arc<TintoTheme>) {
    if !in_engine() {
        return;
    }
    let (provisional_provider, module_docs, color_mode_hint) = theme.take_bridge_setup();
    let has_extra_modules = !module_docs.is_empty();
    let provider = match provisional_provider {
        Some(existing) => {
            let composed = existing.update_module_defaults(module_docs, color_mode_hint);
            if has_extra_modules
                && let Some(json) = composed
            {
                let _ = set_theme(Some(&json));
            }
            existing.install_on_surface();
            existing
        }
        None => {
            let created =
                CompiledLookProvider::new(module_docs, untracked(tokens), color_mode_hint);
            if has_extra_modules
                && let Some(json) = created.sync_from_surface(untracked(tokens), Some(untracked(dark)))
            {
                let _ = set_theme(Some(&json));
            }
            created.install_on_surface();
            created
        }
    };

    let (actions, mut taken) = unbounded::<Action>();
    theme.connect(Bridge {
        actions: actions.clone(),
    });
    let watched = Arc::downgrade(theme);
    let provider_for_actions = Arc::clone(&provider);
    let provider_for_tokens = Arc::clone(&provider);
    Owner::detached().run(move || {
        // Picks and live theme updates from any thread reach NSH on the engine's.
        drop(spawn(async move {
            while let Some(action) = taken.next().await {
                apply(action, &provider_for_actions);
            }
        }));
        // What NSH shows now: the start picks and color mode go from it.
        theme_now(&watched);
        // NSH's selection, published as it changes: after a pick took effect.
        effect(move || {
            let shown = shown(modifiers());
            if let Some(theme) = watched.upgrade() {
                untracked(move || theme.observe(shown));
            }
        });
        // Re-resolve 3-layer tokens & re-bake O(1) look tables once whenever NSH's active
        // surface tokens or appearance change.
        effect(move || {
            let active = tokens();
            let is_dark = dark();
            untracked(|| {
                let should_push = provider_for_tokens.should_push_composed();
                if let Some(composed) = provider_for_tokens.sync_from_surface(active, Some(is_dark))
                    && should_push
                {
                    let _ = set_theme(Some(&composed));
                }
            });
        });
    });
    let (done, applied) = oneshot::channel();
    if actions.unbounded_send(Action::Flushed(done)).is_ok() {
        let _ = applied.await;
    }
}
