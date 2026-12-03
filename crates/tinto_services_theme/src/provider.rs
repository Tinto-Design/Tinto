//! `O(1)` pre-baked lookup table engine and reactive look providers driven purely by 3-layer
//! resolved [`Tokens`] (`nsh_theme::resolve_layered`).
//!
//! Whenever the active workspace theme, module defaults, or modifier selection changes
//! (`colorMode`, `accent`, `density`, `set_theme_json`, `set_module_tokens`),
//! [`CompiledLookProvider`] resolves the 3-layer token stack via [`Tokens::resolve_layered`]
//! and bakes flat lookup tables ([`CompiledLooks`]) for `CoreLookProvider`, `BaseLookProvider`,
//! `TintoLookProvider`, and `BlockEditorLookProvider` in `< 1 ms`, ticking a single reactive
//! `Signal<u64>` revision counter. Mounted components read their look in `O(1)` with zero
//! runtime string lookups.
//!
//! Subtrees wrapped in [`ThemeScope`](nsh_core::element::ThemeScope) are supported cleanly:
//! when [`nsh_core::element::scope_tokens`] returns `Some(scoped)`, [`CompiledLookProvider`]
//! caches a lazily baked [`CompiledLooks`] keyed by the scope's `Arc<Tokens>` pointer and
//! prunes stale entries automatically.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use nsh_base::theme::{BaseLook, BaseLookProvider};
use nsh_core::element::{
    CoreLook, CoreLookProvider, Owner, SharedString, Signal, Tokens, runtime_entered, scope_tokens,
    set_look_provider, signal,
};
use nsh_core::geometry::px;
use nsh_theme::ThemeDocument;
use tinto_components::button::{ButtonLook, ButtonQuery};
use tinto_components::combobox::{ComboboxLook, ComboboxQuery};
use tinto_components::dialog::DialogLook;
use tinto_components::hover_card::HoverCardLook;
use tinto_components::keymap_editor::KeymapEditorLook;
use tinto_components::menu::{
    MenuItemLook, MenuItemQuery, MenuPopupLook, MenuSeparatorLook,
};
use tinto_components::segmented_control::{SegmentedControlLook, SegmentedControlQuery};
use tinto_components::select::{SelectLook, SelectQuery};
use tinto_components::slot::SlotLook;
use tinto_components::theme::{CompiledTintoLooks, TintoLookProvider};
use tinto_components::tree::{TreeLook, TreeQuery};
use tinto_components_blockeditor::theme::{BlockEditorLook, BlockEditorLookProvider};

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Built-in Rust module default theme documents (`tinto` + `tinto_components_blockeditor`),
/// always mounted at the base of Layer 1 unless overridden by a module document with the same name.
pub fn builtin_module_defaults() -> Vec<Arc<ThemeDocument>> {
    vec![
        Arc::new(tinto_components::theme::default_theme_document().clone()),
        Arc::new(tinto_components_blockeditor::theme::default_theme_document().clone()),
    ]
}

/// Merges built-in module defaults with additional module documents (deduplicating by `doc.name`,
/// later entries replacing earlier ones with the same name).
pub(crate) fn merge_module_defaults(extra: Vec<Arc<ThemeDocument>>) -> Vec<Arc<ThemeDocument>> {
    let mut merged = builtin_module_defaults();
    for doc in extra {
        if let Some(name) = doc.name.as_deref()
            && let Some(slot) = merged
                .iter_mut()
                .find(|existing| existing.name.as_deref() == Some(name))
        {
            *slot = doc;
            continue;
        }
        merged.push(doc);
    }
    merged
}

/// Parses a slice of module default theme JSON strings into [`ThemeDocument`]s.
pub(crate) fn parse_module_docs(jsons: &[String]) -> Result<Vec<Arc<ThemeDocument>>, String> {
    let mut docs = Vec::with_capacity(jsons.len());
    for (idx, json) in jsons.iter().enumerate() {
        let read = nsh_theme::read(json);
        let errors: Vec<String> = read
            .diagnostics
            .iter()
            .filter(|d| d.is_error())
            .map(ToString::to_string)
            .collect();
        if !errors.is_empty() {
            return Err(format!(
                "moduleTokens[{idx}] is invalid: {}",
                errors.join("; ")
            ));
        }
        docs.push(Arc::new(read.document));
    }
    Ok(docs)
}

/// Flat pre-computed look tables for every built-in NSH & Tinto Rust component.
#[derive(Debug, Clone)]
pub struct CompiledLooks {
    pub core: CoreLook,
    pub base: Arc<BaseLook>,
    pub tinto: CompiledTintoLooks,
    pub block_editor: BlockEditorLook,
}

impl Default for CompiledLooks {
    fn default() -> Self {
        Self::from_tokens(&Tokens::default())
    }
}

impl CompiledLooks {
    /// Bakes every built-in component's pre-computed look table in one pass directly from
    /// resolved `tokens` (`tinto.*` and `tinto.blockeditor.*`).
    pub fn from_tokens(tokens: &Tokens) -> Self {
        Self {
            core: bake_core(tokens),
            base: Arc::new(bake_base(tokens)),
            tinto: CompiledTintoLooks::from_tokens(tokens),
            block_editor: BlockEditorLook::from_tokens(tokens),
        }
    }

    /// Convenience accessor for `ButtonLook` tables.
    pub fn button(&self, query: ButtonQuery) -> &ButtonLook {
        &self.tinto.button[query.index()]
    }

    /// Convenience accessor for `SelectLook` tables.
    pub fn select(&self, query: SelectQuery) -> &SelectLook {
        &self.tinto.select[query.index()]
    }

    /// Convenience accessor for `ComboboxLook` tables.
    pub fn combobox(&self, query: ComboboxQuery) -> &ComboboxLook {
        &self.tinto.combobox[query.index()]
    }
}

fn selection_from_tokens(tokens: &Tokens) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for axis in tokens.modifiers() {
        out.insert(axis.name.to_string(), axis.selected.to_string());
    }
    if let Some(sel) = tokens.selection() {
        for (k, v) in sel.picks.iter() {
            out.entry(k.to_owned()).or_insert_with(|| v.clone());
        }
    }
    out
}

struct ProviderState {
    module_defaults: Vec<Arc<ThemeDocument>>,
    color_mode_hint: Option<(String, String, String)>,
    raw_workspace: Arc<ThemeDocument>,
    selection: HashMap<String, String>,
    resolved_tokens: Arc<Tokens>,
    surface: Arc<CompiledLooks>,
    last_pushed_composed: Option<Arc<ThemeDocument>>,
    scope_cache: HashMap<usize, (Weak<Tokens>, Arc<CompiledLooks>)>,
}

impl ProviderState {
    fn hint_refs(&self) -> Option<(&str, &str, &str)> {
        self.color_mode_hint
            .as_ref()
            .map(|(m, l, d)| (m.as_str(), l.as_str(), d.as_str()))
    }

    fn resolve_and_bake(&mut self) {
        let refs: Vec<&ThemeDocument> = self.module_defaults.iter().map(Arc::as_ref).collect();
        let (resolved, _diags) = Tokens::resolve_layered(
            &refs,
            &self.raw_workspace,
            &self.selection,
            self.hint_refs(),
        );
        self.surface = Arc::new(CompiledLooks::from_tokens(&resolved));
        self.resolved_tokens = Arc::new(resolved);
        self.scope_cache.clear();
    }

    fn compose_if_changed(&mut self) -> Option<String> {
        let refs: Vec<&ThemeDocument> = self.module_defaults.iter().map(Arc::as_ref).collect();
        let composed = ThemeDocument::compose_layered(
            &refs,
            &self.raw_workspace,
            &self.selection,
            self.hint_refs(),
        );
        if self
            .last_pushed_composed
            .as_deref()
            .is_some_and(|prev| *prev == composed)
        {
            return None;
        }
        let json = nsh_theme::write(&composed);
        self.last_pushed_composed = Some(Arc::new(composed));
        Some(json)
    }

    fn for_scope(&mut self, scoped: &Arc<Tokens>) -> Arc<CompiledLooks> {
        let key = Arc::as_ptr(scoped) as usize;
        if let Some((weak, cached)) = self.scope_cache.get(&key)
            && weak
                .upgrade()
                .is_some_and(|existing| Arc::ptr_eq(&existing, scoped))
        {
            return Arc::clone(cached);
        }
        if self.scope_cache.len() >= 16 {
            self.scope_cache.retain(|_, (weak, _)| weak.strong_count() > 0);
        }
        let compiled = if let Some(doc) = scoped.document() {
            let ws_doc: &ThemeDocument = if self
                .last_pushed_composed
                .as_deref()
                .is_some_and(|pushed| pushed == doc)
            {
                &self.raw_workspace
            } else {
                doc
            };
            let sel = selection_from_tokens(scoped);
            let refs: Vec<&ThemeDocument> = self.module_defaults.iter().map(Arc::as_ref).collect();
            let (layered, _) =
                Tokens::resolve_layered(&refs, ws_doc, &sel, self.hint_refs());
            Arc::new(CompiledLooks::from_tokens(&layered))
        } else {
            Arc::new(CompiledLooks::from_tokens(scoped))
        };
        self.scope_cache
            .insert(key, (Arc::downgrade(scoped), Arc::clone(&compiled)));
        compiled
    }
}

/// Reactive `O(1)` look provider serving `CoreLookProvider`, `BaseLookProvider`,
/// `TintoLookProvider`, and `BlockEditorLookProvider` from 3-layer resolved [`Tokens`].
pub struct CompiledLookProvider {
    revision: Option<Signal<u64>>,
    state: Mutex<ProviderState>,
}

impl CompiledLookProvider {
    /// Creates a new provider resolving `module_defaults` (merged with built-in Rust module
    /// defaults) beneath `tokens`'s active workspace document and selection.
    pub fn new(
        extra_module_defaults: Vec<Arc<ThemeDocument>>,
        tokens: Arc<Tokens>,
        color_mode_hint: Option<(String, String, String)>,
    ) -> Arc<Self> {
        let revision = if runtime_entered() {
            Some(Owner::detached().run(|| signal(0_u64)))
        } else {
            None
        };
        let module_defaults = merge_module_defaults(extra_module_defaults);
        let raw_workspace = Arc::new(tokens.document().cloned().unwrap_or_default());
        let selection = selection_from_tokens(&tokens);
        let mut state = ProviderState {
            module_defaults,
            color_mode_hint,
            raw_workspace,
            selection,
            resolved_tokens: tokens,
            surface: Arc::new(CompiledLooks::default()),
            last_pushed_composed: None,
            scope_cache: HashMap::new(),
        };
        state.resolve_and_bake();
        Arc::new(Self {
            revision,
            state: Mutex::new(state),
        })
    }

    /// Creates a provider directly from already-resolved [`Tokens`] (for unit tests and
    /// standalone use without an NSH engine).
    pub fn from_resolved_tokens(tokens: Arc<Tokens>) -> Arc<Self> {
        let revision = if runtime_entered() {
            Some(Owner::detached().run(|| signal(0_u64)))
        } else {
            None
        };
        let surface = Arc::new(CompiledLooks::from_tokens(&tokens));
        let raw_workspace = Arc::new(tokens.document().cloned().unwrap_or_default());
        let selection = selection_from_tokens(&tokens);
        Arc::new(Self {
            revision,
            state: Mutex::new(ProviderState {
                module_defaults: builtin_module_defaults(),
                color_mode_hint: None,
                raw_workspace,
                selection,
                resolved_tokens: tokens,
                surface,
                last_pushed_composed: None,
                scope_cache: HashMap::new(),
            }),
        })
    }

    /// Registers this provider on the current NSH surface for all four built-in look traits
    /// (`CoreLookProvider`, `BaseLookProvider`, `TintoLookProvider`, `BlockEditorLookProvider`).
    pub fn install_on_surface(self: &Arc<Self>) {
        if !runtime_entered() {
            return;
        }
        set_look_provider::<dyn CoreLookProvider>(Arc::clone(self) as Arc<dyn CoreLookProvider>);
        set_look_provider::<dyn BaseLookProvider>(Arc::clone(self) as Arc<dyn BaseLookProvider>);
        set_look_provider::<dyn TintoLookProvider>(Arc::clone(self) as Arc<dyn TintoLookProvider>);
        set_look_provider::<dyn BlockEditorLookProvider>(
            Arc::clone(self) as Arc<dyn BlockEditorLookProvider>,
        );
    }

    /// Synchronizes from NSH's active surface `tokens` (external `set_theme`, `set_modifier`,
    /// or color-scheme change), re-resolving 3-layer tokens and re-baking `O(1)` tables.
    /// Returns `Some(composed_json)` when NSH's active document should be updated with new
    /// Layer 1 values.
    pub(crate) fn sync_from_surface(
        &self,
        tokens: Arc<Tokens>,
        dark_fallback: Option<bool>,
    ) -> Option<String> {
        let composed_json = {
            let mut state = lock(&self.state);
            if let Some(doc) = tokens.document() {
                let is_our_push = state
                    .last_pushed_composed
                    .as_deref()
                    .is_some_and(|pushed| pushed == doc);
                if !is_our_push {
                    state.raw_workspace = Arc::new(doc.clone());
                    state.last_pushed_composed = None;
                }
            }
            let mut sel = selection_from_tokens(&tokens);
            if let Some(is_dark) = dark_fallback
                && let Some((mod_name, light_ctx, dark_ctx)) = &state.color_mode_hint
                && !sel.contains_key(mod_name)
            {
                sel.insert(
                    mod_name.clone(),
                    if is_dark {
                        dark_ctx.clone()
                    } else {
                        light_ctx.clone()
                    },
                );
            }
            state.selection = sel;
            state.resolve_and_bake();
            state.compose_if_changed()
        };
        self.bump_revision();
        composed_json
    }

    /// Applies a new workspace [`ThemeDocument`] (`set_theme_json`) synchronously in `< 1 ms`,
    /// re-resolving the 3-layer stack and re-baking all `O(1)` tables, and returns the composed
    /// JSON document to push into NSH's live theme store.
    pub fn update_workspace_document(&self, workspace: Arc<ThemeDocument>) -> String {
        let composed_json = {
            let mut state = lock(&self.state);
            state.raw_workspace = workspace;
            state.last_pushed_composed = None;
            state.resolve_and_bake();
            state
                .compose_if_changed()
                .unwrap_or_else(|| nsh_theme::write(&state.raw_workspace))
        };
        self.bump_revision();
        composed_json
    }

    /// Updates the Layer 1 module default documents (`set_module_tokens` / startup reconciliation)
    /// and re-resolves + re-bakes all `O(1)` tables synchronously. Returns the composed JSON
    /// document if NSH's active document changed.
    pub fn update_module_defaults(
        &self,
        extra_module_defaults: Vec<Arc<ThemeDocument>>,
        color_mode_hint: Option<(String, String, String)>,
    ) -> Option<String> {
        let composed_json = {
            let mut state = lock(&self.state);
            state.module_defaults = merge_module_defaults(extra_module_defaults);
            if color_mode_hint.is_some() {
                state.color_mode_hint = color_mode_hint;
            }
            state.last_pushed_composed = None;
            state.resolve_and_bake();
            state.compose_if_changed()
        };
        self.bump_revision();
        composed_json
    }

    /// Updates the active modifier selection directly (used by headless tests and provisional
    /// startup before NSH's first modifier effect fires).
    pub fn update_selection(&self, selection: HashMap<String, String>) {
        {
            let mut state = lock(&self.state);
            state.selection = selection;
            state.resolve_and_bake();
        }
        self.bump_revision();
    }

    /// Returns whether this provider has custom Layer 1 module defaults beyond built-ins
    /// or has previously pushed a composed document to NSH's live theme store.
    pub(crate) fn should_push_composed(&self) -> bool {
        let state = lock(&self.state);
        state.module_defaults.len() > 2 || state.last_pushed_composed.is_some()
    }

    /// Returns the current surface [`CompiledLooks`] snapshot (without reactive tracking).
    pub fn surface_looks(&self) -> Arc<CompiledLooks> {
        Arc::clone(&lock(&self.state).surface)
    }

    /// Returns the current 3-layer resolved surface [`Tokens`] snapshot.
    pub fn resolved_tokens(&self) -> Arc<Tokens> {
        Arc::clone(&lock(&self.state).resolved_tokens)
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
        self.current_looks().tinto.button[query.index()].clone()
    }

    fn select(&self, query: SelectQuery) -> SelectLook {
        self.current_looks().tinto.select[query.index()].clone()
    }

    fn combobox(&self, query: ComboboxQuery) -> ComboboxLook {
        self.current_looks().tinto.combobox[query.index()].clone()
    }

    fn dialog(&self) -> DialogLook {
        self.current_looks().tinto.dialog.clone()
    }

    fn hover_card(&self) -> HoverCardLook {
        self.current_looks().tinto.hover_card.clone()
    }

    fn menu(&self) -> MenuPopupLook {
        self.current_looks().tinto.menu.clone()
    }

    fn menu_item(&self, query: MenuItemQuery) -> MenuItemLook {
        self.current_looks().tinto.menu_item[query.index()].clone()
    }

    fn menu_separator(&self) -> MenuSeparatorLook {
        self.current_looks().tinto.menu_separator.clone()
    }

    fn segmented_control(&self, query: SegmentedControlQuery) -> SegmentedControlLook {
        self.current_looks().tinto.segmented_control[query.index()].clone()
    }

    fn tree(&self, query: TreeQuery) -> TreeLook {
        self.current_looks().tinto.tree[query.index()].clone()
    }

    fn keymap_editor(&self) -> KeymapEditorLook {
        self.current_looks().tinto.keymap_editor.clone()
    }

    fn slot(&self) -> SlotLook {
        self.current_looks().tinto.slot.clone()
    }
}

impl BlockEditorLookProvider for CompiledLookProvider {
    fn block_editor(&self) -> BlockEditorLook {
        self.current_looks().block_editor.clone()
    }
}

// ---------------------------------------------------------------------------
// CoreLook & BaseLook bakers (populated directly from `tinto.*` foundation tokens)

fn bake_core(tokens: &Tokens) -> CoreLook {
    let mut look = CoreLook::from_tokens(tokens);
    if let Some(c) = tokens.color("tinto.surface.overlay") {
        look.popover = c;
    }
    if let Some(c) = tokens.color("tinto.surface.text") {
        look.popover_foreground = c;
        look.accent_foreground = c;
    }
    if let Some(c) = tokens.color("tinto.intent.primary.bg") {
        look.primary = c;
    }
    if let Some(c) = tokens.color("tinto.intent.neutral.bg-hover") {
        look.accent = c;
    }
    if let Some(c) = tokens.color("tinto.surface.text-muted") {
        look.muted_foreground = c;
    }
    if let Some(c) = tokens.color("tinto.surface.border") {
        look.border = c;
    }
    if let Some(c) = tokens.color("tinto.intent.danger.bg") {
        look.destructive = c;
    }
    if let Some(f) = tokens.font("tinto.font.sans") {
        look.font_sans = Some(Arc::clone(f));
    }
    if let Some(f) = tokens.font("tinto.font.mono") {
        look.font_mono = Some(Arc::clone(f));
    }
    look
}

fn bake_base(tokens: &Tokens) -> BaseLook {
    let mut look = BaseLook::from_tokens(tokens);
    if let Some(c) = tokens.color("tinto.surface.app") {
        look.background = c;
    }
    if let Some(c) = tokens.color("tinto.surface.text") {
        look.foreground = c;
        look.card_foreground = c;
        look.popover_foreground = c;
        look.accent_foreground = c;
        look.sidebar_foreground = c;
        look.sidebar_accent_foreground = c;
    }
    if let Some(c) = tokens.color("tinto.surface.panel") {
        look.card = c;
        look.sidebar = c;
    }
    if let Some(c) = tokens.color("tinto.surface.overlay") {
        look.popover = c;
    }
    if let Some(c) = tokens.color("tinto.intent.primary.bg") {
        look.primary = c;
        look.sidebar_primary = c;
    }
    if let Some(c) = tokens.color("tinto.intent.primary.fg") {
        look.primary_foreground = c;
        look.sidebar_primary_foreground = c;
    }
    if let Some(c) = tokens.color("tinto.intent.neutral.bg") {
        look.secondary = c;
    }
    if let Some(c) = tokens.color("tinto.intent.neutral.fg") {
        look.secondary_foreground = c;
    }
    if let Some(c) = tokens.color("tinto.intent.neutral.bg-strong") {
        look.muted = c;
    }
    if let Some(c) = tokens.color("tinto.surface.text-muted") {
        look.muted_foreground = c;
    }
    if let Some(c) = tokens.color("tinto.intent.neutral.bg-hover") {
        look.accent = c;
        look.sidebar_accent = c;
    }
    if let Some(c) = tokens.color("tinto.intent.danger.bg") {
        look.destructive = c;
    }
    if let Some(c) = tokens.color("tinto.surface.border") {
        look.border = c;
        look.input = c;
        look.sidebar_border = c;
    }
    if let Some(c) = tokens.color("tinto.interaction.focus-ring") {
        look.ring = c;
        look.sidebar_ring = c;
    }
    if let Some(n) = tokens.number("tinto.radius.default") {
        look.radius = px(n);
    }
    if let Some(f) = tokens.font("tinto.font.sans") {
        look.font_sans = Some(SharedString::from(f.to_string()));
    }
    if let Some(f) = tokens.font("tinto.font.mono") {
        look.font_mono = Some(SharedString::from(f.to_string()));
    }
    if let Some(c) = tokens.color("tinto.interaction.selection") {
        look.selection = Some(c);
    }
    if let Some(c) = tokens.color("tinto.surface.text-success") {
        look.success = Some(c);
    }
    if let Some(c) = tokens.color("tinto.surface.text-warning") {
        look.warning = Some(c);
    }
    if let Some(c) = tokens.color("tinto.surface.text-info") {
        look.info = Some(c);
    }
    look
}
