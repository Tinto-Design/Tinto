//! `O(1)` pre-baked lookup table engine and reactive look providers for `*.look.json`.
//!
//! Whenever the active [`Tokens`] change (`colorMode`, `accent`, `density`, `os`, `set_theme`,
//! `update_tokens`) or a new `*.look.json` document is applied (`set_look_json`),
//! [`CompiledLooks::compile`] evaluates all `when`/`set` rules **once** (`< 50 µs`) into flat
//! pre-computed arrays (`[ButtonLook; 72]`, `[SelectLook; 6]`, etc.) and bumps a single reactive
//! `Signal<u64>` revision counter. Mounted components read their look in `O(1)` by array index.
//!
//! Subtrees wrapped in [`ThemeScope`](nsh_core::element::ThemeScope) are supported cleanly: when
//! [`nsh_core::element::scope_tokens`] returns `Some(scoped)`, [`CompiledLookProvider`] caches a
//! lazily compiled [`CompiledLooks`] keyed by the scope's `Arc<Tokens>` pointer and prunes stale
//! entries automatically.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use nsh_base::theme::{BaseLook, BaseLookProvider};
use nsh_core::element::{
    CoreLook, CoreLookProvider, Owner, SharedString, Signal, Tokens, runtime_entered, scope_tokens,
    set_look_provider, signal,
};
use nsh_core::geometry::px;
use tinto_components::button::{ButtonLook, ButtonQuery};
use tinto_components::combobox::{ComboboxLook, ComboboxQuery};
use tinto_components::dialog::DialogLook;
use tinto_components::hover_card::HoverCardLook;
use tinto_components::keymap_editor::KeymapEditorLook;
use tinto_components::menu::{MenuItemLook, MenuItemQuery, MenuPopupLook, MenuSeparatorLook};
use tinto_components::segmented_control::{SegmentedControlLook, SegmentedControlQuery};
use tinto_components::select::{SelectLook, SelectQuery};
use tinto_components::slot::SlotLook;
use tinto_components::theme::TintoLookProvider;
use tinto_components::tree::{TreeLook, TreeQuery};
use tinto_components_blockeditor::theme::{BlockEditorLook, BlockEditorLookProvider};
use tinto_components_nodeeditor::{NodeEditorLook, NodeEditorLookProvider};

use crate::look_json::{
    LookDocument, LookValueExpr, eval_rules, resolve_color, resolve_font, resolve_number,
    resolve_shadow, resolve_typography,
};

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Extensible hook allowing external component libraries (such as Studio's `DesignControls`) to
/// participate in `tinto_services_theme`'s `O(1)` compilation & live hot-reload pipeline.
///
/// Register compilers on [`ThemeOptions::look_compiler`](crate::ThemeOptions::look_compiler).
pub trait LookTableCompiler: Send + Sync + 'static {
    /// Called once on startup and again whenever the surface's active [`Tokens`] or `*.look.json`
    /// document changes. Implementations compile their own pre-baked look table from `doc` and
    /// `tokens`, update their provider state, and install their `*LookProvider` via
    /// [`nsh_core::element::set_look_provider`] (reading `revision` inside provider methods for
    /// reactive updates).
    fn compile_and_provide(
        &self,
        doc: &Arc<LookDocument>,
        tokens: &Arc<Tokens>,
        revision: Option<Signal<u64>>,
    );
}

/// Helper for custom [`LookTableCompiler`] implementations: compiles a single-query (zero-axis)
/// `*Look` struct from `doc` and `tokens`, starting from `default`.
pub fn compile_single<L>(
    doc: &LookDocument,
    component_key: &str,
    default: L,
    mut apply: impl FnMut(&mut L, &str, &LookValueExpr),
) -> L {
    let mut look = default;
    eval_rules(doc.rules_for(component_key), &[], |field, expr| {
        apply(&mut look, field, expr);
    });
    look
}

/// Flat pre-computed look tables for every built-in NSH & Tinto component.
#[derive(Debug, Clone)]
pub struct CompiledLooks {
    pub core: CoreLook,
    pub base: Arc<BaseLook>,
    pub button: [ButtonLook; ButtonQuery::COUNT],
    pub select: [SelectLook; SelectQuery::COUNT],
    pub combobox: [ComboboxLook; ComboboxQuery::COUNT],
    pub dialog: DialogLook,
    pub hover_card: HoverCardLook,
    pub menu: MenuPopupLook,
    pub menu_item: [MenuItemLook; MenuItemQuery::COUNT],
    pub menu_separator: MenuSeparatorLook,
    pub segmented_control: [SegmentedControlLook; SegmentedControlQuery::COUNT],
    pub tree: [TreeLook; TreeQuery::COUNT],
    pub keymap_editor: KeymapEditorLook,
    pub slot: SlotLook,
    pub block_editor: BlockEditorLook,
    pub node_editor: NodeEditorLook,
}

impl Default for CompiledLooks {
    fn default() -> Self {
        Self::compile(&LookDocument::default(), &Tokens::default())
    }
}

impl CompiledLooks {
    /// Compiles every built-in component's pre-baked look table from `doc` and `tokens` in one
    /// pass.
    pub fn compile(doc: &LookDocument, tokens: &Tokens) -> Self {
        Self {
            core: compile_core(doc, tokens),
            base: Arc::new(compile_base(doc, tokens)),
            button: compile_buttons(doc, tokens),
            select: compile_selects(doc, tokens),
            combobox: compile_comboboxes(doc, tokens),
            dialog: compile_dialog(doc, tokens),
            hover_card: compile_hover_card(doc, tokens),
            menu: compile_menu(doc, tokens),
            menu_item: compile_menu_items(doc, tokens),
            menu_separator: compile_menu_separator(doc, tokens),
            segmented_control: compile_segmented_controls(doc, tokens),
            tree: compile_trees(doc, tokens),
            keymap_editor: compile_keymap_editor(doc, tokens),
            slot: compile_slot(doc, tokens),
            block_editor: compile_block_editor(doc, tokens),
            node_editor: compile_node_editor(doc, tokens),
        }
    }
}

struct ProviderState {
    doc: Arc<LookDocument>,
    surface_tokens: Arc<Tokens>,
    surface: Arc<CompiledLooks>,
    scope_cache: HashMap<usize, (Weak<Tokens>, Arc<CompiledLooks>)>,
    compilers: Vec<Arc<dyn LookTableCompiler>>,
}

impl ProviderState {
    fn for_scope(&mut self, scoped: &Arc<Tokens>) -> Arc<CompiledLooks> {
        let key = Arc::as_ptr(scoped) as usize;
        if let Some((weak, cached)) = self.scope_cache.get(&key)
            && weak
                .upgrade()
                .is_some_and(|existing| Arc::ptr_eq(&existing, scoped))
        {
            return Arc::clone(cached);
        }
        // Prune dead scope entries opportunistically to avoid unbounded growth.
        if self.scope_cache.len() >= 16 {
            self.scope_cache
                .retain(|_, (weak, _)| weak.strong_count() > 0);
        }
        let compiled = Arc::new(CompiledLooks::compile(&self.doc, scoped));
        self.scope_cache
            .insert(key, (Arc::downgrade(scoped), Arc::clone(&compiled)));
        compiled
    }
}

/// Reactive `O(1)` look provider serving `CoreLookProvider`, `BaseLookProvider`,
/// `TintoLookProvider`, `BlockEditorLookProvider`, and `NodeEditorLookProvider`.
pub struct CompiledLookProvider {
    revision: Option<Signal<u64>>,
    state: Mutex<ProviderState>,
}

impl CompiledLookProvider {
    /// Creates a new provider compiled from `doc` and `tokens`. When called inside an entered NSH
    /// reactive runtime, allocates a detached reactive revision `Signal<u64>`.
    pub fn new(
        doc: Arc<LookDocument>,
        tokens: Arc<Tokens>,
        compilers: Vec<Arc<dyn LookTableCompiler>>,
    ) -> Arc<Self> {
        let revision = if runtime_entered() {
            Some(Owner::detached().run(|| signal(0_u64)))
        } else {
            None
        };
        let surface = Arc::new(CompiledLooks::compile(&doc, &tokens));
        let provider = Arc::new(Self {
            revision,
            state: Mutex::new(ProviderState {
                doc,
                surface_tokens: tokens,
                surface,
                scope_cache: HashMap::new(),
                compilers,
            }),
        });
        provider.notify_compilers();
        provider
    }

    /// Registers this provider on the current NSH surface for all five built-in look traits
    /// (`CoreLookProvider`, `BaseLookProvider`, `TintoLookProvider`, `BlockEditorLookProvider`,
    /// `NodeEditorLookProvider`) and invokes all registered custom [`LookTableCompiler`]s.
    pub fn install_on_surface(self: &Arc<Self>) {
        if !runtime_entered() {
            return;
        }
        set_look_provider::<dyn CoreLookProvider>(Arc::clone(self) as Arc<dyn CoreLookProvider>);
        set_look_provider::<dyn BaseLookProvider>(Arc::clone(self) as Arc<dyn BaseLookProvider>);
        set_look_provider::<dyn TintoLookProvider>(Arc::clone(self) as Arc<dyn TintoLookProvider>);
        set_look_provider::<dyn BlockEditorLookProvider>(
            Arc::clone(self) as Arc<dyn BlockEditorLookProvider>
        );
        set_look_provider::<dyn NodeEditorLookProvider>(
            Arc::clone(self) as Arc<dyn NodeEditorLookProvider>
        );
        self.notify_compilers();
    }

    /// Recompiles all flat lookup tables against new surface `tokens` and bumps the reactive
    /// revision signal.
    pub fn update_tokens(&self, tokens: Arc<Tokens>) {
        let (doc, compilers) = {
            let mut state = lock(&self.state);
            if Arc::ptr_eq(&state.surface_tokens, &tokens) || *state.surface_tokens == *tokens {
                return;
            }
            state.surface_tokens = Arc::clone(&tokens);
            state.surface = Arc::new(CompiledLooks::compile(&state.doc, &tokens));
            state.scope_cache.clear();
            (Arc::clone(&state.doc), state.compilers.clone())
        };
        for compiler in &compilers {
            compiler.compile_and_provide(&doc, &tokens, self.revision);
        }
        self.bump_revision();
    }

    /// Applies a new parsed [`LookDocument`] immediately (live hot-reload), recompiling all flat
    /// lookup tables once and bumping the reactive revision signal.
    pub fn update_document(&self, doc: Arc<LookDocument>) {
        let (tokens, compilers) = {
            let mut state = lock(&self.state);
            state.doc = Arc::clone(&doc);
            state.surface = Arc::new(CompiledLooks::compile(&doc, &state.surface_tokens));
            state.scope_cache.clear();
            (Arc::clone(&state.surface_tokens), state.compilers.clone())
        };
        for compiler in &compilers {
            compiler.compile_and_provide(&doc, &tokens, self.revision);
        }
        self.bump_revision();
    }

    /// Adds a custom [`LookTableCompiler`] and compiles it immediately against the active state.
    pub fn add_compiler(&self, compiler: Arc<dyn LookTableCompiler>) {
        let (doc, tokens) = {
            let mut state = lock(&self.state);
            if state
                .compilers
                .iter()
                .any(|existing| Arc::ptr_eq(existing, &compiler))
            {
                return;
            }
            state.compilers.push(Arc::clone(&compiler));
            (Arc::clone(&state.doc), Arc::clone(&state.surface_tokens))
        };
        compiler.compile_and_provide(&doc, &tokens, self.revision);
    }

    /// Replaces the custom compiler list (used when startup options reconcile with provisional
    /// compilers).
    pub fn ensure_compilers(&self, compilers: &[Arc<dyn LookTableCompiler>]) {
        for compiler in compilers {
            self.add_compiler(Arc::clone(compiler));
        }
    }

    /// Returns the current surface [`CompiledLooks`] snapshot (without reactive tracking).
    pub fn surface_looks(&self) -> Arc<CompiledLooks> {
        Arc::clone(&lock(&self.state).surface)
    }

    fn notify_compilers(&self) {
        let (doc, tokens, compilers) = {
            let state = lock(&self.state);
            (
                Arc::clone(&state.doc),
                Arc::clone(&state.surface_tokens),
                state.compilers.clone(),
            )
        };
        for compiler in &compilers {
            compiler.compile_and_provide(&doc, &tokens, self.revision);
        }
    }

    fn bump_revision(&self) {
        if let Some(rev) = self.revision
            && runtime_entered()
        {
            rev.update(|r| *r = r.wrapping_add(1));
        }
    }

    /// Returns the active [`CompiledLooks`] for the current reactive call site (surface or
    /// enclosing `ThemeScope`), subscribing to changes.
    fn current_looks(&self) -> Arc<CompiledLooks> {
        if runtime_entered() {
            if let Some(rev) = self.revision {
                let _ = rev.get();
            }
            if let Some(scoped) = scope_tokens() {
                return lock(&self.state).for_scope(&scoped);
            }
        }
        Arc::clone(&lock(&self.state).surface)
    }
}

impl CoreLookProvider for CompiledLookProvider {
    fn core(&self) -> CoreLook {
        self.current_looks().core.clone()
    }
}

impl BaseLookProvider for CompiledLookProvider {
    fn base(&self) -> Arc<BaseLook> {
        Arc::clone(&self.current_looks().base)
    }
}

impl TintoLookProvider for CompiledLookProvider {
    fn button(&self, query: ButtonQuery) -> ButtonLook {
        self.current_looks().button[query.index()].clone()
    }

    fn select(&self, query: SelectQuery) -> SelectLook {
        self.current_looks().select[query.index()].clone()
    }

    fn combobox(&self, query: ComboboxQuery) -> ComboboxLook {
        self.current_looks().combobox[query.index()].clone()
    }

    fn dialog(&self) -> DialogLook {
        self.current_looks().dialog.clone()
    }

    fn hover_card(&self) -> HoverCardLook {
        self.current_looks().hover_card.clone()
    }

    fn menu(&self) -> MenuPopupLook {
        self.current_looks().menu.clone()
    }

    fn menu_item(&self, query: MenuItemQuery) -> MenuItemLook {
        self.current_looks().menu_item[query.index()].clone()
    }

    fn menu_separator(&self) -> MenuSeparatorLook {
        self.current_looks().menu_separator.clone()
    }

    fn segmented_control(&self, query: SegmentedControlQuery) -> SegmentedControlLook {
        self.current_looks().segmented_control[query.index()].clone()
    }

    fn tree(&self, query: TreeQuery) -> TreeLook {
        self.current_looks().tree[query.index()].clone()
    }

    fn keymap_editor(&self) -> KeymapEditorLook {
        self.current_looks().keymap_editor.clone()
    }

    fn slot(&self) -> SlotLook {
        self.current_looks().slot.clone()
    }
}

impl BlockEditorLookProvider for CompiledLookProvider {
    fn block_editor(&self) -> BlockEditorLook {
        self.current_looks().block_editor.clone()
    }
}

impl NodeEditorLookProvider for CompiledLookProvider {
    fn node_editor(&self) -> NodeEditorLook {
        self.current_looks().node_editor.clone()
    }
}

// ---------------------------------------------------------------------------
// Component rule compilers

fn compile_core(doc: &LookDocument, tokens: &Tokens) -> CoreLook {
    let mut look = CoreLook::from_tokens(tokens);
    eval_rules(
        doc.rules_for("nsh/core::Core"),
        &[],
        |field, expr| match field {
            "popover" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.popover = c;
                }
            }
            "popoverForeground" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.popover_foreground = c;
                }
            }
            "primary" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.primary = c;
                }
            }
            "accent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.accent = c;
                }
            }
            "accentForeground" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.accent_foreground = c;
                }
            }
            "mutedForeground" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.muted_foreground = c;
                }
            }
            "border" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.border = c;
                }
            }
            "destructive" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.destructive = c;
                }
            }
            "fontSans" => {
                if let Some(f) = resolve_font(expr, tokens) {
                    look.font_sans = Some(f);
                }
            }
            "fontMono" => {
                if let Some(f) = resolve_font(expr, tokens) {
                    look.font_mono = Some(f);
                }
            }
            _ => {}
        },
    );
    look
}

fn compile_base(doc: &LookDocument, tokens: &Tokens) -> BaseLook {
    let mut look = BaseLook::from_tokens(tokens);
    eval_rules(
        doc.rules_for("nsh/base::Base"),
        &[],
        |field, expr| match field {
            "background" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.background = c;
                }
            }
            "foreground" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.foreground = c;
                }
            }
            "card" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.card = c;
                }
            }
            "cardForeground" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.card_foreground = c;
                }
            }
            "popover" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.popover = c;
                }
            }
            "popoverForeground" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.popover_foreground = c;
                }
            }
            "primary" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.primary = c;
                }
            }
            "primaryForeground" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.primary_foreground = c;
                }
            }
            "secondary" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.secondary = c;
                }
            }
            "secondaryForeground" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.secondary_foreground = c;
                }
            }
            "muted" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.muted = c;
                }
            }
            "mutedForeground" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.muted_foreground = c;
                }
            }
            "accent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.accent = c;
                }
            }
            "accentForeground" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.accent_foreground = c;
                }
            }
            "destructive" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.destructive = c;
                }
            }
            "border" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.border = c;
                }
            }
            "input" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.input = c;
                }
            }
            "ring" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.ring = c;
                }
            }
            "chart1" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.chart_1 = c;
                }
            }
            "chart2" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.chart_2 = c;
                }
            }
            "chart3" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.chart_3 = c;
                }
            }
            "chart4" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.chart_4 = c;
                }
            }
            "chart5" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.chart_5 = c;
                }
            }
            "sidebar" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.sidebar = c;
                }
            }
            "sidebarForeground" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.sidebar_foreground = c;
                }
            }
            "sidebarPrimary" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.sidebar_primary = c;
                }
            }
            "sidebarPrimaryForeground" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.sidebar_primary_foreground = c;
                }
            }
            "sidebarAccent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.sidebar_accent = c;
                }
            }
            "sidebarAccentForeground" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.sidebar_accent_foreground = c;
                }
            }
            "sidebarBorder" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.sidebar_border = c;
                }
            }
            "sidebarRing" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.sidebar_ring = c;
                }
            }
            "radius" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius = px(n);
                }
            }
            "fontSans" => {
                if let Some(f) = resolve_font(expr, tokens) {
                    look.font_sans = Some(SharedString::from(f.to_string()));
                }
            }
            "fontMono" => {
                if let Some(f) = resolve_font(expr, tokens) {
                    look.font_mono = Some(SharedString::from(f.to_string()));
                }
            }
            "selection" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.selection = Some(c);
                }
            }
            "success" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.success = Some(c);
                }
            }
            "warning" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.warning = Some(c);
                }
            }
            "info" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.info = Some(c);
                }
            }
            "highlight" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.highlight = Some(c);
                }
            }
            "diffAdded" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.diff_added = Some(c);
                }
            }
            "diffDeleted" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.diff_deleted = Some(c);
                }
            }
            "syntaxComment" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.syntax_comment = Some(c);
                }
            }
            "syntaxKeyword" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.syntax_keyword = Some(c);
                }
            }
            "syntaxString" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.syntax_string = Some(c);
                }
            }
            "syntaxNumber" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.syntax_number = Some(c);
                }
            }
            "syntaxFunction" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.syntax_function = Some(c);
                }
            }
            "syntaxProperty" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.syntax_property = Some(c);
                }
            }
            "syntaxType" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.syntax_type = Some(c);
                }
            }
            _ => {}
        },
    );
    look
}

fn bool_str(b: bool) -> &'static str {
    if b { "true" } else { "false" }
}

fn compile_buttons(doc: &LookDocument, tokens: &Tokens) -> [ButtonLook; ButtonQuery::COUNT] {
    let rules = doc.rules_for("tinto/components::Button");
    std::array::from_fn(|idx| {
        let q = ButtonQuery::from_index(idx);
        let mut look = ButtonLook::neutral_default(q);
        let query = [
            ("variant", q.variant.name()),
            ("size", q.size.name()),
            ("outlined", bool_str(q.outlined)),
            ("disabled", bool_str(q.disabled)),
        ];
        eval_rules(rules, &query, |field, expr| match field {
            "bg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.bg = c;
                }
            }
            "bgHover" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.bg_hover = c;
                }
            }
            "bgActive" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.bg_active = c;
                }
            }
            "fg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fg = c;
                }
            }
            "fgHover" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fg_hover = c;
                }
            }
            "border" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.border = c;
                }
            }
            "borderWidth" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.border_width = n;
                }
            }
            "ring" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.ring = c;
                }
            }
            "ringWidth" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.ring_width = n;
                }
            }
            "height" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.height = n;
                }
            }
            "inset" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset = n;
                }
            }
            "gap" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.gap = n;
                }
            }
            "radius" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius = n;
                }
            }
            "adornment" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.adornment = n;
                }
            }
            "text" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text = t;
                }
            }
            _ => {}
        });
        look
    })
}

fn compile_selects(doc: &LookDocument, tokens: &Tokens) -> [SelectLook; SelectQuery::COUNT] {
    let rules = doc.rules_for("tinto/components::Select");
    std::array::from_fn(|idx| {
        let q = SelectQuery::from_index(idx);
        let mut look = SelectLook::neutral_default(q);
        let query = [("size", q.size.name()), ("disabled", bool_str(q.disabled))];
        eval_rules(rules, &query, |field, expr| match field {
            "bg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.bg = c;
                }
            }
            "bgHover" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.bg_hover = c;
                }
            }
            "border" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.border = c;
                }
            }
            "popupBg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.popup_bg = c;
                }
            }
            "popupBorder" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.popup_border = c;
                }
            }
            "fg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fg = c;
                }
            }
            "fgMuted" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fg_muted = c;
                }
            }
            "fgDisabled" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fg_disabled = c;
                }
            }
            "borderWidth" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.border_width = n;
                }
            }
            "ring" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.ring = c;
                }
            }
            "ringWidth" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.ring_width = n;
                }
            }
            "height" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.height = n;
                }
            }
            "inset" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset = n;
                }
            }
            "itemPy" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.item_py = n;
                }
            }
            "gap" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.gap = n;
                }
            }
            "radius" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius = n;
                }
            }
            "innerRadius" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inner_radius = n;
                }
            }
            "text" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text = t;
                }
            }
            "textGroup" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text_group = t;
                }
            }
            _ => {}
        });
        look
    })
}

fn compile_comboboxes(doc: &LookDocument, tokens: &Tokens) -> [ComboboxLook; ComboboxQuery::COUNT] {
    let rules = doc.rules_for("tinto/components::Combobox");
    std::array::from_fn(|idx| {
        let q = ComboboxQuery::from_index(idx);
        let mut look = ComboboxLook::neutral_default(q);
        let query = [("size", q.size.name()), ("disabled", bool_str(q.disabled))];
        eval_rules(rules, &query, |field, expr| match field {
            "bg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.bg = c;
                }
            }
            "border" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.border = c;
                }
            }
            "popupBg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.popup_bg = c;
                }
            }
            "popupBorder" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.popup_border = c;
                }
            }
            "fg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fg = c;
                }
            }
            "fgMuted" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fg_muted = c;
                }
            }
            "fgDisabled" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fg_disabled = c;
                }
            }
            "borderWidth" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.border_width = n;
                }
            }
            "ring" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.ring = c;
                }
            }
            "ringWidth" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.ring_width = n;
                }
            }
            "height" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.height = n;
                }
            }
            "inset" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset = n;
                }
            }
            "itemPy" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.item_py = n;
                }
            }
            "gap" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.gap = n;
                }
            }
            "radius" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius = n;
                }
            }
            "innerRadius" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inner_radius = n;
                }
            }
            "text" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text = t;
                }
            }
            "textGroup" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text_group = t;
                }
            }
            _ => {}
        });
        look
    })
}

fn compile_dialog(doc: &LookDocument, tokens: &Tokens) -> DialogLook {
    compile_single(
        doc,
        "tinto/components::Dialog",
        DialogLook::default(),
        |look, field, expr| match field {
            "scrim" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.scrim = c;
                }
            }
            "surface" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.surface = c;
                }
            }
            "border" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.border = c;
                }
            }
            "borderWidth" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.border_width = n;
                }
            }
            "radius" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius = n;
                }
            }
            "inset" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset = n;
                }
            }
            "headerGap" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.header_gap = n;
                }
            }
            "bodyGap" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.body_gap = n;
                }
            }
            "footerGap" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.footer_gap = n;
                }
            }
            "text" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.text = c;
                }
            }
            "textMuted" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.text_muted = c;
                }
            }
            "titleText" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.title_text = t;
                }
            }
            "descriptionText" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.description_text = t;
                }
            }
            "shadow" => {
                if let Some(s) = resolve_shadow(expr, tokens) {
                    look.shadow = s;
                }
            }
            _ => {}
        },
    )
}

fn compile_hover_card(doc: &LookDocument, tokens: &Tokens) -> HoverCardLook {
    compile_single(
        doc,
        "tinto/components::HoverCard",
        HoverCardLook::default(),
        |look, field, expr| match field {
            "bg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.bg = c;
                }
            }
            "border" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.border = c;
                }
            }
            "borderWidth" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.border_width = n;
                }
            }
            "radius" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius = n;
                }
            }
            "inset" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset = n;
                }
            }
            "shadow" => {
                if let Some(s) = resolve_shadow(expr, tokens) {
                    look.shadow = s;
                }
            }
            _ => {}
        },
    )
}

fn compile_menu(doc: &LookDocument, tokens: &Tokens) -> MenuPopupLook {
    compile_single(
        doc,
        "tinto/components::Menu",
        MenuPopupLook::default(),
        |look, field, expr| match field {
            "bg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.bg = c;
                }
            }
            "border" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.border = c;
                }
            }
            "borderWidth" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.border_width = n;
                }
            }
            "radius" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius = n;
                }
            }
            "insetY" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset_y = n;
                }
            }
            "scrim" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.scrim = c;
                }
            }
            "shadow" => {
                if let Some(s) = resolve_shadow(expr, tokens) {
                    look.shadow = s;
                }
            }
            _ => {}
        },
    )
}

fn compile_menu_items(doc: &LookDocument, tokens: &Tokens) -> [MenuItemLook; MenuItemQuery::COUNT] {
    let rules = doc.rules_for("tinto/components::MenuItem");
    std::array::from_fn(|idx| {
        let q = MenuItemQuery::from_index(idx);
        let mut look = MenuItemLook::neutral_default(q);
        let query = [
            ("variant", q.variant.name()),
            ("disabled", bool_str(q.disabled)),
        ];
        eval_rules(rules, &query, |field, expr| match field {
            "bg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.bg = c;
                }
            }
            "bgHover" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.bg_hover = c;
                }
            }
            "bgActive" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.bg_active = c;
                }
            }
            "fg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fg = c;
                }
            }
            "fgHover" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fg_hover = c;
                }
            }
            "shortcutFg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.shortcut_fg = c;
                }
            }
            "ring" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.ring = c;
                }
            }
            "ringWidth" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.ring_width = n;
                }
            }
            "height" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.height = n;
                }
            }
            "outerInset" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.outer_inset = n;
                }
            }
            "insetX" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset_x = n;
                }
            }
            "gap" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.gap = n;
                }
            }
            "radius" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius = n;
                }
            }
            "adornment" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.adornment = n;
                }
            }
            "text" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text = t;
                }
            }
            "shortcutText" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.shortcut_text = t;
                }
            }
            _ => {}
        });
        look
    })
}

fn compile_menu_separator(doc: &LookDocument, tokens: &Tokens) -> MenuSeparatorLook {
    compile_single(
        doc,
        "tinto/components::MenuSeparator",
        MenuSeparatorLook::default(),
        |look, field, expr| match field {
            "color" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.color = c;
                }
            }
            "thickness" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.thickness = n;
                }
            }
            "marginY" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.margin_y = n;
                }
            }
            _ => {}
        },
    )
}

fn compile_segmented_controls(
    doc: &LookDocument,
    tokens: &Tokens,
) -> [SegmentedControlLook; SegmentedControlQuery::COUNT] {
    let rules = doc.rules_for("tinto/components::SegmentedControl");
    std::array::from_fn(|idx| {
        let q = SegmentedControlQuery::from_index(idx);
        let mut look = SegmentedControlLook::neutral_default(q);
        let query = [("size", q.size.name()), ("disabled", bool_str(q.disabled))];
        eval_rules(rules, &query, |field, expr| match field {
            "trackBg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.track_bg = c;
                }
            }
            "trackBorder" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.track_border = c;
                }
            }
            "indicatorBg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.indicator_bg = c;
                }
            }
            "indicatorBorder" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.indicator_border = c;
                }
            }
            "fg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fg = c;
                }
            }
            "fgSelected" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fg_selected = c;
                }
            }
            "fgMuted" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fg_muted = c;
                }
            }
            "fgDisabled" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fg_disabled = c;
                }
            }
            "borderWidth" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.border_width = n;
                }
            }
            "ring" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.ring = c;
                }
            }
            "ringWidth" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.ring_width = n;
                }
            }
            "height" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.height = n;
                }
            }
            "innerHeight" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inner_height = n;
                }
            }
            "innerInset" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inner_inset = n;
                }
            }
            "inset" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset = n;
                }
            }
            "contentGap" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.content_gap = n;
                }
            }
            "itemGap" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.item_gap = n;
                }
            }
            "radius" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius = n;
                }
            }
            "innerRadius" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inner_radius = n;
                }
            }
            "text" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text = t;
                }
            }
            "textSelected" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text_selected = t;
                }
            }
            _ => {}
        });
        look
    })
}

fn compile_trees(doc: &LookDocument, tokens: &Tokens) -> [TreeLook; TreeQuery::COUNT] {
    let rules = doc.rules_for("tinto/components::Tree");
    std::array::from_fn(|idx| {
        let q = TreeQuery::from_index(idx);
        let mut look = TreeLook::neutral_default(q);
        let query = [("size", q.size.name())];
        eval_rules(rules, &query, |field, expr| match field {
            "fg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fg = c;
                }
            }
            "fgMuted" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fg_muted = c;
                }
            }
            "fgDisabled" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fg_disabled = c;
                }
            }
            "bgHover" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.bg_hover = c;
                }
            }
            "bgSelected" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.bg_selected = c;
                }
            }
            "bgSelectedHover" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.bg_selected_hover = c;
                }
            }
            "ring" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.ring = c;
                }
            }
            "ringWidth" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.ring_width = n;
                }
            }
            "rowHeight" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.row_height = n;
                }
            }
            "insetX" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset_x = n;
                }
            }
            "gap" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.gap = n;
                }
            }
            "indent" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.indent = n;
                }
            }
            "chevronSize" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.chevron_size = n;
                }
            }
            "radius" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius = n;
                }
            }
            "text" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text = t;
                }
            }
            _ => {}
        });
        look
    })
}

fn compile_keymap_editor(doc: &LookDocument, tokens: &Tokens) -> KeymapEditorLook {
    compile_single(
        doc,
        "tinto/components::KeymapEditor",
        KeymapEditorLook::default(),
        |look, field, expr| match field {
            "surfaceApp" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.surface_app = c;
                }
            }
            "surfacePanel1" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.surface_panel1 = c;
                }
            }
            "surfacePanel2" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.surface_panel2 = c;
                }
            }
            "surfaceOverlay" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.surface_overlay = c;
                }
            }
            "alternateRow" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.alternate_row = c;
                }
            }
            "scrim" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.scrim = c;
                }
            }
            "border" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.border = c;
                }
            }
            "borderMuted" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.border_muted = c;
                }
            }
            "outlineWidth" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.outline_width = n.max(1.0);
                }
            }
            "text" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.text = c;
                }
            }
            "textMuted" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.text_muted = c;
                }
            }
            "textSubtle" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.text_subtle = c;
                }
            }
            "textDanger" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.text_danger = c;
                }
            }
            "textWarning" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.text_warning = c;
                }
            }
            "neutralBg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.neutral_bg = c;
                }
            }
            "neutralHover" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.neutral_hover = c;
                }
            }
            "primaryAccent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.primary_accent = c;
                }
            }
            "primaryTranslucent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.primary_translucent = c;
                }
            }
            "dangerBg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.danger_bg = c;
                }
            }
            "dangerTranslucent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.danger_translucent = c;
                }
            }
            "warningAccent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.warning_accent = c;
                }
            }
            "warningTranslucent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.warning_translucent = c;
                }
            }
            "gap1" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.gap1 = n;
                }
            }
            "gap2" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.gap2 = n;
                }
            }
            "gap3" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.gap3 = n;
                }
            }
            "inset1" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset1 = n;
                }
            }
            "inset2" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset2 = n;
                }
            }
            "inset3" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset3 = n;
                }
            }
            "inset4" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset4 = n;
                }
            }
            "inset6" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset6 = n;
                }
            }
            "controlHeight" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.control_height = n.max(24.0);
                }
            }
            "rowHeight" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.row_height = n.max(28.0);
                }
            }
            "radiusSmall" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius_small = n;
                }
            }
            "radiusSmallInner" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius_small_inner = n;
                }
            }
            "radiusDefault" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius_default = n;
                }
            }
            "textSmall" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text_small = t;
                }
            }
            "textSmallBold" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text_small_bold = t;
                }
            }
            "textSmallCode" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text_small_code = t;
                }
            }
            "textDefaultBold" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text_default_bold = t;
                }
            }
            "textDefaultCode" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text_default_code = t;
                }
            }
            _ => {}
        },
    )
}

fn compile_slot(doc: &LookDocument, tokens: &Tokens) -> SlotLook {
    compile_single(
        doc,
        "tinto/components::Slot",
        SlotLook::default(),
        |look, field, expr| match field {
            "fill" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.fill = c;
                }
            }
            "border" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.border = c;
                }
            }
            "borderWidth" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.border_width = n;
                }
            }
            "radius" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius = n;
                }
            }
            "size" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.size = n;
                }
            }
            "inset" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset = n;
                }
            }
            "text" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text = t;
                }
            }
            "label" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.label = c;
                }
            }
            _ => {}
        },
    )
}

fn compile_block_editor(doc: &LookDocument, tokens: &Tokens) -> BlockEditorLook {
    compile_single(
        doc,
        "tinto/components/blockeditor::BlockEditor",
        BlockEditorLook::default(),
        |look, field, expr| match field {
            "surfaceApp" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.surface_app = c;
                }
            }
            "surfacePanel" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.surface_panel = c;
                }
            }
            "surfacePanelAlt" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.surface_panel_alt = c;
                }
            }
            "surfaceOverlay" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.surface_overlay = c;
                }
            }
            "border" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.border = c;
                }
            }
            "borderMuted" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.border_muted = c;
                }
            }
            "text" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.text = c;
                }
            }
            "textMuted" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.text_muted = c;
                }
            }
            "textSubtle" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.text_subtle = c;
                }
            }
            "link" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.link = c;
                }
            }
            "linkHover" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.link_hover = c;
                }
            }
            "textDanger" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.text_danger = c;
                }
            }
            "textWarning" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.text_warning = c;
                }
            }
            "textSuccess" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.text_success = c;
                }
            }
            "textInfo" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.text_info = c;
                }
            }
            "neutralBg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.neutral_bg = c;
                }
            }
            "neutralBgHover" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.neutral_bg_hover = c;
                }
            }
            "neutralBgActive" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.neutral_bg_active = c;
                }
            }
            "neutralBgSelected" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.neutral_bg_selected = c;
                }
            }
            "neutralBgTranslucent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.neutral_bg_translucent = c;
                }
            }
            "neutralText" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.neutral_text = c;
                }
            }
            "primaryBg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.primary_bg = c;
                }
            }
            "primaryBgHover" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.primary_bg_hover = c;
                }
            }
            "primaryBgTranslucent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.primary_bg_translucent = c;
                }
            }
            "primaryText" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.primary_text = c;
                }
            }
            "primaryAccent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.primary_accent = c;
                }
            }
            "dangerBg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.danger_bg = c;
                }
            }
            "dangerBgHover" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.danger_bg_hover = c;
                }
            }
            "dangerBgTranslucent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.danger_bg_translucent = c;
                }
            }
            "dangerText" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.danger_text = c;
                }
            }
            "successBgTranslucent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.success_bg_translucent = c;
                }
            }
            "successAccent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.success_accent = c;
                }
            }
            "infoBgTranslucent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.info_bg_translucent = c;
                }
            }
            "infoAccent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.info_accent = c;
                }
            }
            "warningBgTranslucent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.warning_bg_translucent = c;
                }
            }
            "warningAccent" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.warning_accent = c;
                }
            }
            "focusRing" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.focus_ring = c;
                }
            }
            "dragBorder" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.drag_border = c;
                }
            }
            "dropTarget" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.drop_target = c;
                }
            }
            "caret" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.caret = c;
                }
            }
            "selectionBg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.selection_bg = c;
                }
            }
            "gap1" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.gap1 = n;
                }
            }
            "gap2" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.gap2 = n;
                }
            }
            "gap3" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.gap3 = n;
                }
            }
            "gap4" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.gap4 = n;
                }
            }
            "gap5" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.gap5 = n;
                }
            }
            "gap6" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.gap6 = n;
                }
            }
            "inset1" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset1 = n;
                }
            }
            "inset2" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset2 = n;
                }
            }
            "inset3" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset3 = n;
                }
            }
            "inset4" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.inset4 = n;
                }
            }
            "controlHeightSm" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.control_height_sm = n;
                }
            }
            "controlHeight" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.control_height = n;
                }
            }
            "rowHeight" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.row_height = n;
                }
            }
            "adornmentSm" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.adornment_sm = n;
                }
            }
            "adornment" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.adornment = n;
                }
            }
            "radiusSmall" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius_small = n;
                }
            }
            "radiusDefault" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius_default = n;
                }
            }
            "radiusLarge" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius_large = n;
                }
            }
            "radiusInner" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius_inner = n;
                }
            }
            "radiusPopup" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius_popup = n;
                }
            }
            "radiusFull" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius_full = n;
                }
            }
            "borderWidthOutline" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.border_width_outline = n;
                }
            }
            "borderWidthSeparator" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.border_width_separator = n;
                }
            }
            "borderWidthFocusRing" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.border_width_focus_ring = n;
                }
            }
            "shadowPopup" => {
                if let Some(s) = resolve_shadow(expr, tokens) {
                    look.shadow_popup = s;
                }
            }
            "shadowSm" => {
                if let Some(s) = resolve_shadow(expr, tokens) {
                    look.shadow_sm = s;
                }
            }
            "textBody" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text_body = t;
                }
            }
            "textBodySmall" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text_body_small = t;
                }
            }
            "textRegular" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text_regular = t;
                }
            }
            "textSmall" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text_small = t;
                }
            }
            "textLabelBold" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text_label_bold = t;
                }
            }
            "textTitleBold" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text_title_bold = t;
                }
            }
            "textCode" => {
                if let Some(t) = resolve_typography(expr, tokens) {
                    look.text_code = t;
                }
            }
            _ => {}
        },
    )
}

fn compile_node_editor(doc: &LookDocument, tokens: &Tokens) -> NodeEditorLook {
    compile_single(
        doc,
        "tinto/components/nodeeditor::NodeEditor",
        NodeEditorLook::default(),
        |look, field, expr| match field {
            "canvasBg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.canvas_bg = c;
                }
            }
            "nodeBg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.node_bg = c;
                }
            }
            "nodeHeaderBg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.node_header_bg = c;
                }
            }
            "nodeBorder" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.node_border = c;
                }
            }
            "nodeBorderSelected" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.node_border_selected = c;
                }
            }
            "wireColor" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.wire_color = c;
                }
            }
            "wireSelectedColor" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.wire_selected_color = c;
                }
            }
            "portBg" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.port_bg = c;
                }
            }
            "portBorder" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.port_border = c;
                }
            }
            "text" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.text = c;
                }
            }
            "textMuted" => {
                if let Some(c) = resolve_color(expr, tokens) {
                    look.text_muted = c;
                }
            }
            "radius" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.radius = n;
                }
            }
            "borderWidth" => {
                if let Some(n) = resolve_number(expr, tokens) {
                    look.border_width = n;
                }
            }
            _ => {}
        },
    )
}
