//! BlockEditor typed look, [`BlockEditorLookProvider`], default `tinto.blockeditor.*`
//! [`ModuleTokens`], `O(1)` token baking, `RichEditorClasses`, and `RichEditorStyles`.

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, RwLock};

use nsh_base::rich_editor::view::{PartStyles, RichEditorClasses, RichEditorStyles};
use nsh_core::color::{rgb, rgba};
use nsh_core::element::{ModuleTokens, Style, Tokens, Typography, use_look_provider};
use nsh_core::prelude::*;
use nsh_core::{BoxShadow, Color, LineHeight, StyleDecl, StyleKey};
use nsh_theme::{
    Color as ThemeColor, Context, LineHeight as ThemeLineHeight, Modifier, Shadow, ShadowLayer,
    ThemeDocument, Token as ThemeToken, Typography as ThemeTypography, Value, ValueType,
};

/// Tinto role classes applied to inline code padding widget decorations (`CodePadsPlugin`).
pub const CODE_PAD_START_CLASS: &str = "w-1 h-4 bg-intent-neutral-bg-translucent rounded-l";
/// Tinto role classes applied to the trailing inline code padding widget (`CodePadsPlugin`).
pub const CODE_PAD_END_CLASS: &str = "w-1 h-4 bg-intent-neutral-bg-translucent rounded-r";
/// Tinto role classes applied to multi-block selection node decorations (`BlockRangePlugin`).
pub const BLOCK_RANGE_NODE_CLASS: &str = "bg-intent-primary-bg-translucent rounded-small";
/// Tinto role classes applied to the active `/` slash suggestion range.
pub const SLASH_DECORATION_CLASS: &str = "text-surface-text-muted";
/// Tinto role classes applied to the active `@` mention suggestion range.
pub const MENTION_DECORATION_CLASS: &str = "text-intent-primary-accent";

/// Minimum quantized column flex weight registered in [`rich_editor_styles`].
pub const MIN_STYLE_COLUMN_WIDTH: u32 = 8;
/// Maximum quantized column flex weight registered in [`rich_editor_styles`].
pub const MAX_STYLE_COLUMN_WIDTH: u32 = 100;

/// Snapshot of Tinto semantic role values for BlockEditor chrome, popups, handles, and bars.
///
/// Read inside a `computed(|| BlockEditorLook::current())` memo so UI components react
/// automatically to color mode, accent, density, or custom theme overrides.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockEditorLook {
    // Surfaces
    pub surface_app: Hsla,
    pub surface_panel: Hsla,
    pub surface_panel_alt: Hsla,
    pub surface_overlay: Hsla,

    // Borders
    pub border: Hsla,
    pub border_muted: Hsla,

    // Text & semantic text roles
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_subtle: Hsla,
    pub link: Hsla,
    pub link_hover: Hsla,
    pub text_danger: Hsla,
    pub text_warning: Hsla,
    pub text_success: Hsla,
    pub text_info: Hsla,

    // Intents
    pub neutral_bg: Hsla,
    pub neutral_bg_hover: Hsla,
    pub neutral_bg_active: Hsla,
    pub neutral_bg_selected: Hsla,
    pub neutral_bg_translucent: Hsla,
    pub neutral_text: Hsla,

    pub primary_bg: Hsla,
    pub primary_bg_hover: Hsla,
    pub primary_bg_translucent: Hsla,
    pub primary_text: Hsla,
    pub primary_accent: Hsla,

    pub danger_bg: Hsla,
    pub danger_bg_hover: Hsla,
    pub danger_bg_translucent: Hsla,
    pub danger_text: Hsla,

    pub success_bg_translucent: Hsla,
    pub success_accent: Hsla,

    pub info_bg_translucent: Hsla,
    pub info_accent: Hsla,

    pub warning_bg_translucent: Hsla,
    pub warning_accent: Hsla,

    // Interaction
    pub focus_ring: Hsla,
    pub drag_border: Hsla,
    pub drop_target: Hsla,
    pub caret: Hsla,
    pub selection_bg: Hsla,

    // Spacing
    pub gap1: f32,
    pub gap2: f32,
    pub gap3: f32,
    pub gap4: f32,
    pub gap5: f32,
    pub gap6: f32,
    pub inset1: f32,
    pub inset2: f32,
    pub inset3: f32,
    pub inset4: f32,

    // Component level dimensions
    pub control_height_sm: f32,
    pub control_height: f32,
    pub row_height: f32,
    pub adornment_sm: f32,
    pub adornment: f32,

    // Radii
    pub radius_small: f32,
    pub radius_default: f32,
    pub radius_large: f32,
    pub radius_inner: f32,
    pub radius_popup: f32,
    pub radius_full: f32,

    // Border widths
    pub border_width_outline: f32,
    pub border_width_separator: f32,
    pub border_width_focus_ring: f32,

    // Elevation
    pub shadow_popup: Arc<[BoxShadow]>,
    pub shadow_sm: Arc<[BoxShadow]>,

    // Typography
    pub text_body: Typography,
    pub text_body_small: Typography,
    pub text_regular: Typography,
    pub text_small: Typography,
    pub text_label_bold: Typography,
    pub text_title_bold: Typography,
    pub text_code: Typography,
}

/// Provider trait supplying [`BlockEditorLook`] for [`BlockEditor`](crate::block_editor::BlockEditor).
pub trait BlockEditorLookProvider: Send + Sync + 'static {
    /// Returns the active [`BlockEditorLook`].
    fn block_editor(&self) -> BlockEditorLook {
        BlockEditorLook::default()
    }
}

/// Default provider returning clean neutral [`BlockEditorLook`] values.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultBlockEditorLookProvider;

impl BlockEditorLookProvider for DefaultBlockEditorLookProvider {}

static DEFAULT_PROVIDER: LazyLock<Arc<dyn BlockEditorLookProvider>> =
    LazyLock::new(|| Arc::new(DefaultBlockEditorLookProvider));

/// Reads the active [`BlockEditorLookProvider`] from NSH's look provider chain, falling back to
/// [`DefaultBlockEditorLookProvider`].
pub fn use_block_editor_look() -> Arc<dyn BlockEditorLookProvider> {
    use_look_provider::<dyn BlockEditorLookProvider>()
        .unwrap_or_else(|| Arc::clone(&DEFAULT_PROVIDER))
}

fn neutral_typo(size: f32, line_height: f32, weight: f32) -> Typography {
    Typography::new(px(size))
        .with_line_height(LineHeight::Points(px(line_height)))
        .with_font_weight(weight)
}

impl Default for BlockEditorLook {
    fn default() -> Self {
        Self {
            surface_app: rgb(0x14171d).into(),
            surface_panel: rgb(0x1c2028).into(),
            surface_panel_alt: rgb(0x242934).into(),
            surface_overlay: rgb(0x222731).into(),

            border: rgb(0x3a4150).into(),
            border_muted: rgb(0x2d3340).into(),

            text: rgb(0xf3f4f6).into(),
            text_muted: rgb(0xa3acb9).into(),
            text_subtle: rgb(0x7c8594).into(),
            link: rgb(0x60a5fa).into(),
            link_hover: rgb(0x93c5fd).into(),
            text_danger: rgb(0xf87171).into(),
            text_warning: rgb(0xfbbf24).into(),
            text_success: rgb(0x4ade80).into(),
            text_info: rgb(0x38bdf8).into(),

            neutral_bg: rgb(0x2b313d).into(),
            neutral_bg_hover: rgb(0x363e4d).into(),
            neutral_bg_active: rgb(0x222732).into(),
            neutral_bg_selected: rgba(0x3b82f62e).into(),
            neutral_bg_translucent: rgba(0xffffff12).into(),
            neutral_text: rgb(0xf3f4f6).into(),

            primary_bg: rgb(0x2563eb).into(),
            primary_bg_hover: rgb(0x1d4ed8).into(),
            primary_bg_translucent: rgba(0x3b82f62e).into(),
            primary_text: rgb(0xffffff).into(),
            primary_accent: rgb(0x3b82f6).into(),

            danger_bg: rgb(0xdc2626).into(),
            danger_bg_hover: rgb(0xb91c1c).into(),
            danger_bg_translucent: rgba(0xef444429).into(),
            danger_text: rgb(0xffffff).into(),

            success_bg_translucent: rgba(0x22c55e29).into(),
            success_accent: rgb(0x22c55e).into(),

            info_bg_translucent: rgba(0x38bdf829).into(),
            info_accent: rgb(0x38bdf8).into(),

            warning_bg_translucent: rgba(0xf59e0b29).into(),
            warning_accent: rgb(0xf59e0b).into(),

            focus_ring: rgb(0x3b82f6).into(),
            drag_border: rgb(0x3b82f6).into(),
            drop_target: rgb(0x3b82f6).into(),
            caret: rgb(0x60a5fa).into(),
            selection_bg: rgba(0x3b82f640).into(),

            gap1: 2.0,
            gap2: 4.0,
            gap3: 8.0,
            gap4: 12.0,
            gap5: 16.0,
            gap6: 24.0,
            inset1: 4.0,
            inset2: 8.0,
            inset3: 12.0,
            inset4: 16.0,

            control_height_sm: 28.0,
            control_height: 32.0,
            row_height: 30.0,
            adornment_sm: 14.0,
            adornment: 16.0,

            radius_small: 5.0,
            radius_default: 6.0,
            radius_large: 8.0,
            radius_inner: 4.0,
            radius_popup: 8.0,
            radius_full: 9999.0,

            border_width_outline: 1.0,
            border_width_separator: 1.0,
            border_width_focus_ring: 2.0,

            shadow_popup: Arc::from([BoxShadow {
                offset_x: px(0.0),
                offset_y: px(10.0),
                blur: px(24.0),
                spread: px(0.0),
                color: Color::rgba(0, 0, 0, 96),
                inset: false,
            }]),
            shadow_sm: Arc::from([BoxShadow {
                offset_x: px(0.0),
                offset_y: px(1.0),
                blur: px(3.0),
                spread: px(0.0),
                color: Color::rgba(0, 0, 0, 56),
                inset: false,
            }]),

            text_body: neutral_typo(14.0, 22.0, 400.0),
            text_body_small: neutral_typo(13.0, 20.0, 400.0),
            text_regular: neutral_typo(13.0, 18.0, 400.0),
            text_small: neutral_typo(12.0, 16.0, 400.0),
            text_label_bold: neutral_typo(12.0, 16.0, 600.0),
            text_title_bold: neutral_typo(14.0, 20.0, 600.0),
            text_code: neutral_typo(13.0, 18.0, 400.0),
        }
    }
}

impl BlockEditorLook {
    /// Reads the active [`BlockEditorLookProvider`] (reactive inside a binding).
    pub fn current() -> Self {
        use_block_editor_look().block_editor()
    }

    /// Bakes a [`BlockEditorLook`] in one pass from resolved [`Tokens`] (`tinto.blockeditor.*`),
    /// falling back cleanly to [`BlockEditorLook::default()`] for any absent token.
    pub fn from_tokens(tokens: &Tokens) -> Self {
        let mut look = Self::default();
        if let Some(c) = tokens.color("tinto.blockeditor.surface-app") {
            look.surface_app = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.surface-panel") {
            look.surface_panel = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.surface-panel-alt") {
            look.surface_panel_alt = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.surface-overlay") {
            look.surface_overlay = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.border") {
            look.border = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.border-muted") {
            look.border_muted = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.text") {
            look.text = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.text-muted") {
            look.text_muted = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.text-subtle") {
            look.text_subtle = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.link") {
            look.link = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.link-hover") {
            look.link_hover = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.text-danger") {
            look.text_danger = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.text-warning") {
            look.text_warning = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.text-success") {
            look.text_success = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.text-info") {
            look.text_info = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.neutral-bg") {
            look.neutral_bg = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.neutral-bg-hover") {
            look.neutral_bg_hover = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.neutral-bg-active") {
            look.neutral_bg_active = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.neutral-bg-selected") {
            look.neutral_bg_selected = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.neutral-bg-translucent") {
            look.neutral_bg_translucent = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.neutral-text") {
            look.neutral_text = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.primary-bg") {
            look.primary_bg = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.primary-bg-hover") {
            look.primary_bg_hover = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.primary-bg-translucent") {
            look.primary_bg_translucent = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.primary-text") {
            look.primary_text = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.primary-accent") {
            look.primary_accent = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.danger-bg") {
            look.danger_bg = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.danger-bg-hover") {
            look.danger_bg_hover = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.danger-bg-translucent") {
            look.danger_bg_translucent = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.danger-text") {
            look.danger_text = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.success-bg-translucent") {
            look.success_bg_translucent = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.success-accent") {
            look.success_accent = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.info-bg-translucent") {
            look.info_bg_translucent = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.info-accent") {
            look.info_accent = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.warning-bg-translucent") {
            look.warning_bg_translucent = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.warning-accent") {
            look.warning_accent = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.focus-ring") {
            look.focus_ring = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.drag-border") {
            look.drag_border = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.drop-target") {
            look.drop_target = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.caret") {
            look.caret = c;
        }
        if let Some(c) = tokens.color("tinto.blockeditor.selection-bg") {
            look.selection_bg = c;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.gap1") {
            look.gap1 = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.gap2") {
            look.gap2 = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.gap3") {
            look.gap3 = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.gap4") {
            look.gap4 = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.gap5") {
            look.gap5 = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.gap6") {
            look.gap6 = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.inset1") {
            look.inset1 = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.inset2") {
            look.inset2 = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.inset3") {
            look.inset3 = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.inset4") {
            look.inset4 = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.control-height-sm") {
            look.control_height_sm = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.control-height") {
            look.control_height = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.row-height") {
            look.row_height = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.adornment-sm") {
            look.adornment_sm = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.adornment") {
            look.adornment = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.radius-small") {
            look.radius_small = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.radius-default") {
            look.radius_default = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.radius-large") {
            look.radius_large = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.radius-inner") {
            look.radius_inner = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.radius-popup") {
            look.radius_popup = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.radius-full") {
            look.radius_full = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.border-width-outline") {
            look.border_width_outline = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.border-width-separator") {
            look.border_width_separator = n;
        }
        if let Some(n) = tokens.number("tinto.blockeditor.border-width-focus-ring") {
            look.border_width_focus_ring = n;
        }
        if let Some(s) = tokens.shadow("tinto.blockeditor.shadow-popup") {
            look.shadow_popup = Arc::clone(s);
        }
        if let Some(s) = tokens.shadow("tinto.blockeditor.shadow-sm") {
            look.shadow_sm = Arc::clone(s);
        }
        if let Some(t) = tokens.typography("tinto.blockeditor.text-body") {
            look.text_body = t.clone();
        }
        if let Some(t) = tokens.typography("tinto.blockeditor.text-body-small") {
            look.text_body_small = t.clone();
        }
        if let Some(t) = tokens.typography("tinto.blockeditor.text-regular") {
            look.text_regular = t.clone();
        }
        if let Some(t) = tokens.typography("tinto.blockeditor.text-small") {
            look.text_small = t.clone();
        }
        if let Some(t) = tokens.typography("tinto.blockeditor.text-label-bold") {
            look.text_label_bold = t.clone();
        }
        if let Some(t) = tokens.typography("tinto.blockeditor.text-title-bold") {
            look.text_title_bold = t.clone();
        }
        if let Some(t) = tokens.typography("tinto.blockeditor.text-code") {
            look.text_code = t.clone();
        }
        look
    }
}

/// Fast `O(1)` [`BlockEditorLookProvider`] baked from resolved [`Tokens`] (`tinto.blockeditor.*`).
pub struct CompiledBlockEditorLookProvider {
    look: RwLock<BlockEditorLook>,
}

impl CompiledBlockEditorLookProvider {
    /// Creates a provider baked from `tokens`.
    pub fn from_tokens(tokens: &Tokens) -> Self {
        Self {
            look: RwLock::new(BlockEditorLook::from_tokens(tokens)),
        }
    }

    /// Re-bakes the cached [`BlockEditorLook`] from `tokens`.
    pub fn update_tokens(&self, tokens: &Tokens) {
        let next = BlockEditorLook::from_tokens(tokens);
        *self
            .look
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = next;
    }
}

impl BlockEditorLookProvider for CompiledBlockEditorLookProvider {
    fn block_editor(&self) -> BlockEditorLook {
        self.look
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

/// Package identifier for `tinto_components_blockeditor`'s registered [`ModuleTokens`].
pub const MODULE_ID: &str = "tinto_components_blockeditor";

/// Human-readable label for `tinto_components_blockeditor`'s registered [`ModuleTokens`].
pub const MODULE_LABEL: &str = "Tinto Block Editor";

static DEFAULT_DOC: LazyLock<ThemeDocument> = LazyLock::new(build_default_theme_document);
static DEFAULT_JSON: LazyLock<String> = LazyLock::new(|| nsh_theme::write(&DEFAULT_DOC));

/// Returns `tinto_components_blockeditor`'s cached Layer 1 [`ThemeDocument`] (`tinto.blockeditor.*`
/// tokens with `light` and `dark` `colorMode` contexts, `hidden: true`).
pub fn default_theme_document() -> &'static ThemeDocument {
    &DEFAULT_DOC
}

/// Returns the canonical `nsh-theme` JSON serialization of [`default_theme_document`].
pub fn default_theme_json() -> &'static str {
    &DEFAULT_JSON
}

/// Returns the [`ModuleTokens`] payload registered by `tinto_components_blockeditor`.
pub fn module_tokens() -> ModuleTokens {
    ModuleTokens::new(MODULE_ID, MODULE_LABEL, default_theme_json())
}

fn theme_color(hex: &str) -> Value {
    Value::Color(ThemeColor::from_hex(hex).unwrap_or(ThemeColor::rgba(0, 0, 0, 255)))
}

fn theme_typo(size: f64, line_height: f64, weight: f64) -> Value {
    Value::Typography(
        ThemeTypography::new(size)
            .with_font_weight(weight)
            .with_line_height(ThemeLineHeight::Px(line_height)),
    )
}

fn theme_shadow(y: f64, blur: f64, hex: &str) -> Value {
    let c = ThemeColor::from_hex(hex).unwrap_or(ThemeColor::rgba(0, 0, 0, 64));
    Value::Shadow(Shadow::new(vec![
        ShadowLayer::new(c).with_offset(0.0, y).with_blur(blur),
    ]))
}

fn build_default_theme_document() -> ThemeDocument {
    let mut doc = ThemeDocument::new();
    doc.name = Some(MODULE_ID.to_owned());
    let mut dark = Context::new();

    let insert = |doc: &mut ThemeDocument, name: &str, vt: ValueType, val: Value| {
        doc.insert_token(
            name,
            ThemeToken::new(vt, val).with_path(name).with_hidden(true),
        );
    };

    for (name, light_hex, dark_hex) in [
        ("tinto.blockeditor.surface-app", "#f8fafc", "#14171d"),
        ("tinto.blockeditor.surface-panel", "#ffffff", "#1c2028"),
        ("tinto.blockeditor.surface-panel-alt", "#f1f5f9", "#242934"),
        ("tinto.blockeditor.surface-overlay", "#ffffff", "#222731"),
        ("tinto.blockeditor.border", "#cbd5e1", "#3a4150"),
        ("tinto.blockeditor.border-muted", "#e2e8f0", "#2d3340"),
        ("tinto.blockeditor.text", "#0f172a", "#f3f4f6"),
        ("tinto.blockeditor.text-muted", "#475569", "#a3acb9"),
        ("tinto.blockeditor.text-subtle", "#64748b", "#7c8594"),
        ("tinto.blockeditor.link", "#2563eb", "#60a5fa"),
        ("tinto.blockeditor.link-hover", "#1d4ed8", "#93c5fd"),
        ("tinto.blockeditor.text-danger", "#dc2626", "#f87171"),
        ("tinto.blockeditor.text-warning", "#d97706", "#fbbf24"),
        ("tinto.blockeditor.text-success", "#16a34a", "#4ade80"),
        ("tinto.blockeditor.text-info", "#0284c7", "#38bdf8"),
        ("tinto.blockeditor.neutral-bg", "#e2e8f0", "#2b313d"),
        ("tinto.blockeditor.neutral-bg-hover", "#cbd5e1", "#363e4d"),
        ("tinto.blockeditor.neutral-bg-active", "#94a3b8", "#222732"),
        (
            "tinto.blockeditor.neutral-bg-selected",
            "#2563eb24",
            "#3b82f62e",
        ),
        (
            "tinto.blockeditor.neutral-bg-translucent",
            "#0000000d",
            "#ffffff12",
        ),
        ("tinto.blockeditor.neutral-text", "#0f172a", "#f3f4f6"),
        ("tinto.blockeditor.primary-bg", "#2563eb", "#3b82f6"),
        ("tinto.blockeditor.primary-bg-hover", "#1d4ed8", "#2563eb"),
        (
            "tinto.blockeditor.primary-bg-translucent",
            "#2563eb1f",
            "#3b82f62e",
        ),
        ("tinto.blockeditor.primary-text", "#ffffff", "#ffffff"),
        ("tinto.blockeditor.primary-accent", "#2563eb", "#3b82f6"),
        ("tinto.blockeditor.danger-bg", "#dc2626", "#dc2626"),
        ("tinto.blockeditor.danger-bg-hover", "#b91c1c", "#b91c1c"),
        (
            "tinto.blockeditor.danger-bg-translucent",
            "#dc26261f",
            "#ef444429",
        ),
        ("tinto.blockeditor.danger-text", "#ffffff", "#ffffff"),
        (
            "tinto.blockeditor.success-bg-translucent",
            "#16a34a1f",
            "#22c55e29",
        ),
        ("tinto.blockeditor.success-accent", "#16a34a", "#22c55e"),
        (
            "tinto.blockeditor.info-bg-translucent",
            "#0284c71f",
            "#38bdf829",
        ),
        ("tinto.blockeditor.info-accent", "#0284c7", "#38bdf8"),
        (
            "tinto.blockeditor.warning-bg-translucent",
            "#d977061f",
            "#f59e0b29",
        ),
        ("tinto.blockeditor.warning-accent", "#d97706", "#f59e0b"),
        ("tinto.blockeditor.focus-ring", "#2563eb", "#3b82f6"),
        ("tinto.blockeditor.drag-border", "#2563eb", "#3b82f6"),
        ("tinto.blockeditor.drop-target", "#2563eb", "#3b82f6"),
        ("tinto.blockeditor.caret", "#2563eb", "#60a5fa"),
        ("tinto.blockeditor.selection-bg", "#2563eb33", "#3b82f640"),
    ] {
        insert(&mut doc, name, ValueType::Color, theme_color(light_hex));
        dark.set(name, theme_color(dark_hex));
    }

    for (name, val) in [
        ("tinto.blockeditor.gap1", 2.0),
        ("tinto.blockeditor.gap2", 4.0),
        ("tinto.blockeditor.gap3", 8.0),
        ("tinto.blockeditor.gap4", 12.0),
        ("tinto.blockeditor.gap5", 16.0),
        ("tinto.blockeditor.gap6", 24.0),
        ("tinto.blockeditor.inset1", 4.0),
        ("tinto.blockeditor.inset2", 8.0),
        ("tinto.blockeditor.inset3", 12.0),
        ("tinto.blockeditor.inset4", 16.0),
        ("tinto.blockeditor.control-height-sm", 28.0),
        ("tinto.blockeditor.control-height", 32.0),
        ("tinto.blockeditor.row-height", 30.0),
        ("tinto.blockeditor.adornment-sm", 14.0),
        ("tinto.blockeditor.adornment", 16.0),
        ("tinto.blockeditor.radius-small", 5.0),
        ("tinto.blockeditor.radius-default", 6.0),
        ("tinto.blockeditor.radius-large", 8.0),
        ("tinto.blockeditor.radius-inner", 4.0),
        ("tinto.blockeditor.radius-popup", 8.0),
        ("tinto.blockeditor.radius-full", 9999.0),
        ("tinto.blockeditor.border-width-outline", 1.0),
        ("tinto.blockeditor.border-width-separator", 1.0),
        ("tinto.blockeditor.border-width-focus-ring", 2.0),
    ] {
        insert(&mut doc, name, ValueType::Number, Value::Number(val));
    }

    insert(
        &mut doc,
        "tinto.blockeditor.shadow-popup",
        ValueType::Shadow,
        theme_shadow(10.0, 24.0, "#00000033"),
    );
    dark.set(
        "tinto.blockeditor.shadow-popup",
        theme_shadow(10.0, 24.0, "#00000060"),
    );
    insert(
        &mut doc,
        "tinto.blockeditor.shadow-sm",
        ValueType::Shadow,
        theme_shadow(1.0, 3.0, "#0000001a"),
    );
    dark.set(
        "tinto.blockeditor.shadow-sm",
        theme_shadow(1.0, 3.0, "#00000038"),
    );

    for (name, size, lh, weight) in [
        ("tinto.blockeditor.text-body", 14.0, 22.0, 400.0),
        ("tinto.blockeditor.text-body-small", 13.0, 20.0, 400.0),
        ("tinto.blockeditor.text-regular", 13.0, 18.0, 400.0),
        ("tinto.blockeditor.text-small", 12.0, 16.0, 400.0),
        ("tinto.blockeditor.text-label-bold", 12.0, 16.0, 600.0),
        ("tinto.blockeditor.text-title-bold", 14.0, 20.0, 600.0),
        ("tinto.blockeditor.text-code", 13.0, 18.0, 400.0),
    ] {
        insert(
            &mut doc,
            name,
            ValueType::Typography,
            theme_typo(size, lh, weight),
        );
    }

    let color_mode = Modifier::new("light")
        .with_context("light", Context::new())
        .with_context("dark", dark);
    doc.insert_modifier("colorMode", color_mode);
    doc.resolution_order.push("colorMode".to_owned());

    doc
}

/// Tinto role-named Tailwind classes for every `RichEditor` part, node, and mark.
///
/// `pointer == true` leaves a left gutter (`pl-16`) for the hover block handle and toggle
/// chevrons; touch layouts use compact symmetric padding.
pub fn rich_editor_classes(pointer: bool) -> RichEditorClasses {
    let mut nodes = BTreeMap::new();
    nodes.insert("paragraph".into(), "text-body1 text-surface-text".into());
    nodes.insert("heading".into(), "text-surface-text".into());
    nodes.insert("heading[level=1]".into(), "text-h1".into());
    nodes.insert("heading[level=2]".into(), "text-h2".into());
    nodes.insert("heading[level=3]".into(), "text-h3".into());
    nodes.insert("heading[level=4]".into(), "text-h4".into());
    nodes.insert(
        "blockquote".into(),
        "border-l-2 border-surface-border pl-inset4 py-inset1 text-surface-text-muted gap-gap2"
            .into(),
    );
    nodes.insert(
        "codeBlock".into(),
        "rounded-default border border-surface-border-muted bg-surface-panel2 px-inset4 py-inset3 text-default-code text-surface-text"
            .into(),
    );
    nodes.insert("bulletList".into(), "pl-6 gap-gap1".into());
    nodes.insert("orderedList".into(), "pl-6 gap-gap1".into());
    nodes.insert("taskList".into(), "gap-gap1".into());
    nodes.insert("listItem".into(), "gap-gap1".into());
    nodes.insert("taskItem".into(), "gap-gap2 items-start".into());
    nodes.insert(
        "horizontalRule".into(),
        "h-px bg-surface-border-muted my-1".into(),
    );
    nodes.insert(
        "callout".into(),
        "gap-gap2 rounded-default border border-intent-primary-accent bg-intent-primary-bg-translucent px-inset4 py-inset3"
            .into(),
    );
    nodes.insert("columns".into(), "flex-row gap-gap4 items-start".into());
    nodes.insert("column".into(), "flex-1 min-w-0 gap-gap3".into());
    nodes.insert("toggle".into(), "gap-gap1 pl-7".into());
    nodes.insert(
        "toggleTitle".into(),
        "text-body1 font-medium text-surface-text".into(),
    );
    nodes.insert("toggleBody".into(), "gap-gap3".into());
    nodes.insert("toggleBody[open=false]".into(), "hidden".into());
    nodes.insert(
        "mention".into(),
        "rounded-small bg-intent-primary-bg-translucent px-1 text-intent-primary-accent font-medium"
            .into(),
    );
    nodes.insert("image".into(), "rounded-default max-w-full".into());
    nodes.insert(
        "table".into(),
        "border border-surface-border-muted rounded-small overflow-hidden".into(),
    );
    nodes.insert(
        "tableRow".into(),
        "border-b border-surface-border-muted".into(),
    );
    nodes.insert(
        "tableHeader".into(),
        "bg-surface-panel2 px-inset3 py-inset2 border-r border-surface-border-muted text-default-title1-bold text-surface-text"
            .into(),
    );
    nodes.insert(
        "tableCell".into(),
        "px-inset3 py-inset2 border-r border-surface-border-muted text-body1 text-surface-text"
            .into(),
    );

    let mut marks = BTreeMap::new();
    marks.insert("bold".into(), "font-bold".into());
    marks.insert("italic".into(), "italic".into());
    marks.insert("underline".into(), "underline".into());
    marks.insert("strike".into(), "line-through".into());
    marks.insert(
        "code".into(),
        "font-mono text-small-code bg-intent-neutral-bg-translucent".into(),
    );
    marks.insert(
        "highlight".into(),
        "bg-intent-primary-bg-translucent rounded-small-inner".into(),
    );
    marks.insert("link".into(), "text-surface-link underline".into());
    marks.insert(
        "textStyle[color=muted]".into(),
        "text-surface-text-muted".into(),
    );
    marks.insert(
        "textStyle[color=danger]".into(),
        "text-surface-text-danger".into(),
    );
    marks.insert(
        "textStyle[color=warning]".into(),
        "text-surface-text-warning".into(),
    );
    marks.insert(
        "textStyle[color=success]".into(),
        "text-surface-text-success".into(),
    );
    marks.insert(
        "textStyle[color=info]".into(),
        "text-surface-text-info".into(),
    );
    marks.insert(
        "textStyle[color=primary]".into(),
        "text-intent-primary-accent".into(),
    );

    let mut classes = RichEditorClasses::default();
    classes.root = Some(SharedString::from("bg-transparent text-surface-text"));
    classes.content = Some(SharedString::from(if pointer {
        "gap-gap2 pl-16 pr-0 py-1"
    } else {
        "gap-gap2 px-inset3 py-1"
    }));
    classes.caret = Some(SharedString::from("bg-interaction-caret"));
    classes.selection = Some(SharedString::from("bg-interaction-text-selection-bg"));
    classes.placeholder = Some(SharedString::from("text-surface-text-subtle"));
    classes.gap_cursor = Some(SharedString::from("bg-interaction-caret"));
    classes.drop_cursor = Some(SharedString::from("bg-intent-primary-bg rounded-full"));
    classes.selected_node = Some(SharedString::from(BLOCK_RANGE_NODE_CLASS));
    classes.selected_cell = Some(SharedString::from("bg-intent-primary-bg-translucent"));
    classes.list_marker = Some(SharedString::from("text-surface-text-muted"));
    classes.task_checkbox = Some(SharedString::from(
        "w-4 h-4 rounded-small-inner border border-surface-border checked:bg-intent-primary-bg checked:border-intent-primary-bg",
    ));
    classes.table_grip = Some(SharedString::from(
        "bg-intent-neutral-bg-hover hover:bg-intent-primary-bg rounded-full",
    ));
    classes.table_resize_handle = Some(SharedString::from("bg-intent-primary-accent"));
    classes.table_drop_indicator = Some(SharedString::from("bg-intent-primary-bg rounded-full"));
    classes.nodes = Some(nodes);
    classes.marks = Some(marks);
    classes
}

/// Inline styles for `RichEditor`, pre-populating quantized ClickUp column widths
/// `column[width=8]`..`column[width=100]` with proportional `flex_grow`, `flex_basis: 0`,
/// and `min_width: 0`.
pub fn rich_editor_styles() -> RichEditorStyles {
    let mut node_styles = BTreeMap::new();
    let zero_basis = StyleKey::FlexBasis.length_value(Length::from(px(0.0))).ok();
    let zero_min_w = StyleKey::MinWidth.length_value(Length::from(px(0.0))).ok();

    for width in MIN_STYLE_COLUMN_WIDTH..=MAX_STYLE_COLUMN_WIDTH {
        let mut decls = Vec::with_capacity(3);
        if let Ok(grow) = StyleKey::FlexGrow.number_value(width as f32) {
            decls.push(StyleDecl::Set(StyleKey::FlexGrow, grow));
        }
        if let Some(basis) = zero_basis.clone() {
            decls.push(StyleDecl::Set(StyleKey::FlexBasis, basis));
        }
        if let Some(min_w) = zero_min_w.clone() {
            decls.push(StyleDecl::Set(StyleKey::MinWidth, min_w));
        }
        node_styles.insert(format!("column[width={width}]"), Style::from_decls(decls));
    }

    let mut styles = RichEditorStyles::default();
    styles.nodes = Some(PartStyles(node_styles));
    styles
}
