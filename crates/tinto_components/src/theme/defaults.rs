//! Default `tinto.*` component tokens and `O(1)` token-baked [`TintoLookProvider`].
//!
//! `tinto_components` ships a neutral Layer 1 [`ThemeDocument`] declaring `tinto.*` foundation
//! and component tokens with `light` and `dark` `colorMode` contexts (`hidden: true`). Consuming
//! apps override or alias any `tinto.*` token in their own workspace `*.theme.json`, and
//! [`CompiledTintoLooks::from_tokens`] bakes all flat component lookup tables once per theme
//! change so component renders perform zero runtime string lookups.

use std::sync::{Arc, LazyLock, RwLock};

use nsh_core::color::{Hsla, rgba};
use nsh_core::element::{ModuleTokens, Tokens};
use nsh_theme::{
    Color as ThemeColor, Context, Font, LineHeight as ThemeLineHeight, Modifier, Shadow,
    ShadowLayer, ThemeDocument, Token, Typography as ThemeTypography, Value, ValueType,
};

use crate::button::{ButtonLook, ButtonQuery, ButtonVariant};
use crate::combobox::{ComboboxLook, ComboboxQuery};
use crate::dialog::DialogLook;
use crate::hover_card::HoverCardLook;
use crate::keymap_editor::KeymapEditorLook;
use crate::menu::{MenuItemLook, MenuItemQuery, MenuItemVariant, MenuPopupLook, MenuSeparatorLook};
use crate::segmented_control::{SegmentedControlLook, SegmentedControlQuery};
use crate::select::{SelectLook, SelectQuery};
use crate::slot::SlotLook;
use crate::theme::{ComponentSize, TintoLookProvider};
use crate::tree::{TreeLook, TreeQuery};

/// Package identifier for `tinto_components`'s registered [`ModuleTokens`].
pub const MODULE_ID: &str = "tinto";

/// Human-readable label for `tinto_components`'s registered [`ModuleTokens`].
pub const MODULE_LABEL: &str = "Tinto Components";

static DEFAULT_DOC: LazyLock<ThemeDocument> = LazyLock::new(build_default_theme_document);
static DEFAULT_JSON: LazyLock<String> = LazyLock::new(|| nsh_theme::write(&DEFAULT_DOC));

/// Returns `tinto_components`'s cached neutral Layer 1 [`ThemeDocument`] (`tinto.*` tokens with
/// `light` and `dark` `colorMode` contexts, `hidden: true`).
pub fn default_theme_document() -> &'static ThemeDocument {
    &DEFAULT_DOC
}

/// Returns the canonical `nsh-theme` JSON serialization of [`default_theme_document`].
pub fn default_theme_json() -> &'static str {
    &DEFAULT_JSON
}

/// Returns the [`ModuleTokens`] payload registered by `tinto_components::set()`.
pub fn module_tokens() -> ModuleTokens {
    ModuleTokens::new(MODULE_ID, MODULE_LABEL, default_theme_json())
}

// ---------------------------------------------------------------------------
// Default ThemeDocument builder (`tinto.*`, Light base + Dark modifier)

fn color(hex: &str) -> Value {
    let parsed = ThemeColor::from_hex(hex).unwrap_or(ThemeColor::rgba(0, 0, 0, 255));
    Value::Color(parsed)
}

fn typo(size: f64, line_height: f64, weight: f64, font_ref: &str) -> Value {
    Value::Typography(
        ThemeTypography::new(size)
            .with_font_family(nsh_theme::Member::Reference(font_ref.to_owned()))
            .with_font_weight(weight)
            .with_line_height(ThemeLineHeight::Px(line_height)),
    )
}

fn shadow(y: f64, blur: f64, color_hex: &str) -> Value {
    let c = ThemeColor::from_hex(color_hex).unwrap_or(ThemeColor::rgba(0, 0, 0, 64));
    Value::Shadow(Shadow::new(vec![
        ShadowLayer::new(c).with_offset(0.0, y).with_blur(blur),
    ]))
}

fn insert_hidden(doc: &mut ThemeDocument, name: &str, vt: ValueType, value: Value) {
    doc.insert_token(
        name,
        Token::new(vt, value).with_path(name).with_hidden(true),
    );
}

fn insert_color_pair(
    doc: &mut ThemeDocument,
    dark: &mut Context,
    name: &str,
    light_hex: &str,
    dark_hex: &str,
) {
    insert_hidden(doc, name, ValueType::Color, color(light_hex));
    dark.set(name, color(dark_hex));
}

fn insert_ref(doc: &mut ThemeDocument, name: &str, vt: ValueType, target: &str) {
    insert_hidden(doc, name, vt, Value::reference(target));
}

fn build_default_theme_document() -> ThemeDocument {
    let mut doc = ThemeDocument::new();
    doc.name = Some(MODULE_ID.to_owned());
    let mut dark = Context::new();

    // -----------------------------------------------------------------------
    // Shared Tinto foundation tokens (feed CoreLook, BaseLook & components)

    // Surfaces
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.surface.app",
        "#f8fafc",
        "#14171d",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.surface.panel",
        "#ffffff",
        "#1c2028",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.surface.panel-alt",
        "#f1f5f9",
        "#242934",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.surface.overlay",
        "#ffffff",
        "#222731",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.surface.alternate-row",
        "#00000008",
        "#ffffff08",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.surface.scrim",
        "#0000004d",
        "#00000080",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.surface.border",
        "#cbd5e1",
        "#3a4150",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.surface.border-muted",
        "#e2e8f0",
        "#2d3340",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.surface.text",
        "#0f172a",
        "#f3f4f6",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.surface.text-muted",
        "#475569",
        "#a3acb9",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.surface.text-subtle",
        "#64748b",
        "#7c8594",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.surface.link",
        "#2563eb",
        "#60a5fa",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.surface.link-hover",
        "#1d4ed8",
        "#93c5fd",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.surface.text-danger",
        "#dc2626",
        "#f87171",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.surface.text-warning",
        "#d97706",
        "#fbbf24",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.surface.text-success",
        "#16a34a",
        "#4ade80",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.surface.text-info",
        "#0284c7",
        "#38bdf8",
    );

    // Intents
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.neutral.bg",
        "#e2e8f0",
        "#2b313d",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.neutral.bg-hover",
        "#cbd5e1",
        "#363e4d",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.neutral.bg-active",
        "#94a3b8",
        "#222732",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.neutral.bg-strong",
        "#f1f5f9",
        "#232833",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.neutral.fg",
        "#0f172a",
        "#f3f4f6",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.neutral.fg-muted",
        "#475569",
        "#a3acb9",
    );

    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.primary.bg",
        "#2563eb",
        "#3b82f6",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.primary.bg-hover",
        "#1d4ed8",
        "#2563eb",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.primary.bg-active",
        "#1e40af",
        "#1d4ed8",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.primary.fg",
        "#ffffff",
        "#ffffff",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.primary.accent",
        "#2563eb",
        "#3b82f6",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.primary.translucent",
        "#2563eb1f",
        "#3b82f62e",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.primary.selected",
        "#2563eb24",
        "#3b82f638",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.primary.selected-hover",
        "#2563eb33",
        "#3b82f64d",
    );

    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.danger.bg",
        "#dc2626",
        "#dc2626",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.danger.bg-hover",
        "#b91c1c",
        "#b91c1c",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.danger.bg-active",
        "#991b1b",
        "#991b1b",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.danger.fg",
        "#ffffff",
        "#ffffff",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.danger.translucent",
        "#dc26261f",
        "#ef444429",
    );

    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.success.bg",
        "#16a34a",
        "#16a34a",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.success.bg-hover",
        "#15803d",
        "#15803d",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.success.bg-active",
        "#166534",
        "#166534",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.success.fg",
        "#ffffff",
        "#ffffff",
    );

    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.warning.accent",
        "#d97706",
        "#f59e0b",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.intent.warning.translucent",
        "#d977061f",
        "#f59e0b29",
    );

    // Interaction
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.interaction.focus-ring",
        "#2563eb",
        "#3b82f6",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.interaction.focus-ring-danger",
        "#dc2626",
        "#ef4444",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.interaction.focus-ring-success",
        "#16a34a",
        "#22c55e",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.interaction.selection",
        "#2563eb33",
        "#3b82f64d",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.interaction.disabled.bg",
        "#f1f5f9",
        "#232730",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.interaction.disabled.fg",
        "#94a3b8",
        "#6b7280",
    );
    insert_color_pair(
        &mut doc,
        &mut dark,
        "tinto.interaction.disabled.border",
        "#e2e8f0",
        "#2d323d",
    );

    // Fonts
    insert_hidden(
        &mut doc,
        "tinto.font.sans",
        ValueType::Font,
        Value::Font(Font::new("Inter, system-ui, sans-serif")),
    );
    insert_hidden(
        &mut doc,
        "tinto.font.mono",
        ValueType::Font,
        Value::Font(Font::new("JetBrains Mono, ui-monospace, monospace")),
    );

    // Radii & border widths & spacing
    for (name, val) in [
        ("tinto.radius.small", 5.0),
        ("tinto.radius.small-inner", 3.0),
        ("tinto.radius.default", 6.0),
        ("tinto.radius.default-inner", 4.0),
        ("tinto.radius.large", 8.0),
        ("tinto.radius.large-inner", 5.0),
        ("tinto.border-width.outline", 1.0),
        ("tinto.border-width.separator", 1.0),
        ("tinto.border-width.focus-ring", 2.0),
        ("tinto.gap.1", 4.0),
        ("tinto.gap.2", 8.0),
        ("tinto.gap.3", 12.0),
        ("tinto.gap.4", 16.0),
        ("tinto.inset.1", 4.0),
        ("tinto.inset.2", 8.0),
        ("tinto.inset.3", 10.0),
        ("tinto.inset.4", 16.0),
        ("tinto.inset.6", 24.0),
    ] {
        insert_hidden(&mut doc, name, ValueType::Number, Value::Number(val));
    }

    // Shadows
    insert_hidden(
        &mut doc,
        "tinto.shadow.sm",
        ValueType::Shadow,
        shadow(1.0, 3.0, "#0000001a"),
    );
    dark.set("tinto.shadow.sm", shadow(1.0, 3.0, "#00000038"));
    insert_hidden(
        &mut doc,
        "tinto.shadow.md",
        ValueType::Shadow,
        shadow(4.0, 12.0, "#00000024"),
    );
    dark.set("tinto.shadow.md", shadow(4.0, 12.0, "#00000048"));
    insert_hidden(
        &mut doc,
        "tinto.shadow.lg",
        ValueType::Shadow,
        shadow(10.0, 24.0, "#00000033"),
    );
    dark.set("tinto.shadow.lg", shadow(10.0, 24.0, "#00000060"));

    // Typography foundation
    for (name, size, lh, weight, font) in [
        (
            "tinto.typography.small-subtitle",
            11.0,
            14.0,
            400.0,
            "tinto.font.sans",
        ),
        (
            "tinto.typography.small-regular",
            12.0,
            16.0,
            400.0,
            "tinto.font.sans",
        ),
        (
            "tinto.typography.small-title",
            12.0,
            16.0,
            400.0,
            "tinto.font.sans",
        ),
        (
            "tinto.typography.small-title-bold",
            12.0,
            16.0,
            600.0,
            "tinto.font.sans",
        ),
        (
            "tinto.typography.small-code",
            11.0,
            16.0,
            400.0,
            "tinto.font.mono",
        ),
        (
            "tinto.typography.default-regular",
            13.0,
            18.0,
            400.0,
            "tinto.font.sans",
        ),
        (
            "tinto.typography.default-title",
            13.0,
            18.0,
            400.0,
            "tinto.font.sans",
        ),
        (
            "tinto.typography.default-title-bold",
            13.0,
            18.0,
            600.0,
            "tinto.font.sans",
        ),
        (
            "tinto.typography.default-code",
            13.0,
            18.0,
            400.0,
            "tinto.font.mono",
        ),
        (
            "tinto.typography.large-title",
            14.0,
            20.0,
            400.0,
            "tinto.font.sans",
        ),
        (
            "tinto.typography.large-title-bold",
            14.0,
            20.0,
            600.0,
            "tinto.font.sans",
        ),
    ] {
        insert_hidden(
            &mut doc,
            name,
            ValueType::Typography,
            typo(size, lh, weight, font),
        );
    }

    // -----------------------------------------------------------------------
    // Component: tinto.button.*
    insert_ref(
        &mut doc,
        "tinto.button.border",
        ValueType::Color,
        "tinto.surface.border",
    );
    insert_hidden(
        &mut doc,
        "tinto.button.border-width",
        ValueType::Number,
        Value::Number(0.0),
    );
    insert_ref(
        &mut doc,
        "tinto.button.outlined.border-width",
        ValueType::Number,
        "tinto.border-width.outline",
    );
    insert_ref(
        &mut doc,
        "tinto.button.ring",
        ValueType::Color,
        "tinto.interaction.focus-ring",
    );
    insert_ref(
        &mut doc,
        "tinto.button.ring-width",
        ValueType::Number,
        "tinto.border-width.focus-ring",
    );

    // Button variants
    insert_ref(
        &mut doc,
        "tinto.button.neutral.bg",
        ValueType::Color,
        "tinto.intent.neutral.bg",
    );
    insert_ref(
        &mut doc,
        "tinto.button.neutral.bg-hover",
        ValueType::Color,
        "tinto.intent.neutral.bg-hover",
    );
    insert_ref(
        &mut doc,
        "tinto.button.neutral.bg-active",
        ValueType::Color,
        "tinto.intent.neutral.bg-active",
    );
    insert_ref(
        &mut doc,
        "tinto.button.neutral.fg",
        ValueType::Color,
        "tinto.intent.neutral.fg",
    );
    insert_ref(
        &mut doc,
        "tinto.button.neutral.fg-hover",
        ValueType::Color,
        "tinto.intent.neutral.fg",
    );

    insert_ref(
        &mut doc,
        "tinto.button.primary.bg",
        ValueType::Color,
        "tinto.intent.primary.bg",
    );
    insert_ref(
        &mut doc,
        "tinto.button.primary.bg-hover",
        ValueType::Color,
        "tinto.intent.primary.bg-hover",
    );
    insert_ref(
        &mut doc,
        "tinto.button.primary.bg-active",
        ValueType::Color,
        "tinto.intent.primary.bg-active",
    );
    insert_ref(
        &mut doc,
        "tinto.button.primary.fg",
        ValueType::Color,
        "tinto.intent.primary.fg",
    );
    insert_ref(
        &mut doc,
        "tinto.button.primary.fg-hover",
        ValueType::Color,
        "tinto.intent.primary.fg",
    );

    insert_ref(
        &mut doc,
        "tinto.button.danger.bg",
        ValueType::Color,
        "tinto.intent.danger.bg",
    );
    insert_ref(
        &mut doc,
        "tinto.button.danger.bg-hover",
        ValueType::Color,
        "tinto.intent.danger.bg-hover",
    );
    insert_ref(
        &mut doc,
        "tinto.button.danger.bg-active",
        ValueType::Color,
        "tinto.intent.danger.bg-active",
    );
    insert_ref(
        &mut doc,
        "tinto.button.danger.fg",
        ValueType::Color,
        "tinto.intent.danger.fg",
    );
    insert_ref(
        &mut doc,
        "tinto.button.danger.fg-hover",
        ValueType::Color,
        "tinto.intent.danger.fg",
    );
    insert_ref(
        &mut doc,
        "tinto.button.danger.ring",
        ValueType::Color,
        "tinto.interaction.focus-ring-danger",
    );

    insert_ref(
        &mut doc,
        "tinto.button.success.bg",
        ValueType::Color,
        "tinto.intent.success.bg",
    );
    insert_ref(
        &mut doc,
        "tinto.button.success.bg-hover",
        ValueType::Color,
        "tinto.intent.success.bg-hover",
    );
    insert_ref(
        &mut doc,
        "tinto.button.success.bg-active",
        ValueType::Color,
        "tinto.intent.success.bg-active",
    );
    insert_ref(
        &mut doc,
        "tinto.button.success.fg",
        ValueType::Color,
        "tinto.intent.success.fg",
    );
    insert_ref(
        &mut doc,
        "tinto.button.success.fg-hover",
        ValueType::Color,
        "tinto.intent.success.fg",
    );
    insert_ref(
        &mut doc,
        "tinto.button.success.ring",
        ValueType::Color,
        "tinto.interaction.focus-ring-success",
    );

    insert_hidden(
        &mut doc,
        "tinto.button.ghost.bg",
        ValueType::Color,
        color("#00000000"),
    );
    insert_ref(
        &mut doc,
        "tinto.button.ghost.bg-hover",
        ValueType::Color,
        "tinto.intent.neutral.bg-hover",
    );
    insert_ref(
        &mut doc,
        "tinto.button.ghost.bg-active",
        ValueType::Color,
        "tinto.intent.neutral.bg-active",
    );
    insert_ref(
        &mut doc,
        "tinto.button.ghost.fg",
        ValueType::Color,
        "tinto.intent.neutral.fg",
    );
    insert_ref(
        &mut doc,
        "tinto.button.ghost.fg-hover",
        ValueType::Color,
        "tinto.intent.neutral.fg",
    );

    insert_hidden(
        &mut doc,
        "tinto.button.link.bg",
        ValueType::Color,
        color("#00000000"),
    );
    insert_hidden(
        &mut doc,
        "tinto.button.link.bg-hover",
        ValueType::Color,
        color("#00000000"),
    );
    insert_hidden(
        &mut doc,
        "tinto.button.link.bg-active",
        ValueType::Color,
        color("#00000000"),
    );
    insert_ref(
        &mut doc,
        "tinto.button.link.fg",
        ValueType::Color,
        "tinto.surface.link",
    );
    insert_ref(
        &mut doc,
        "tinto.button.link.fg-hover",
        ValueType::Color,
        "tinto.surface.link-hover",
    );

    insert_ref(
        &mut doc,
        "tinto.button.disabled.bg",
        ValueType::Color,
        "tinto.interaction.disabled.bg",
    );
    insert_ref(
        &mut doc,
        "tinto.button.disabled.fg",
        ValueType::Color,
        "tinto.interaction.disabled.fg",
    );
    insert_ref(
        &mut doc,
        "tinto.button.disabled.border",
        ValueType::Color,
        "tinto.interaction.disabled.border",
    );

    // Button sizes
    for (sz, h, inset, gap, rad_ref, adorn, txt_ref) in [
        (
            "small",
            28.0,
            10.0,
            6.0,
            "tinto.radius.small",
            14.0,
            "tinto.typography.small-title-bold",
        ),
        (
            "default",
            32.0,
            12.0,
            8.0,
            "tinto.radius.default",
            16.0,
            "tinto.typography.default-title-bold",
        ),
        (
            "large",
            36.0,
            16.0,
            8.0,
            "tinto.radius.large",
            18.0,
            "tinto.typography.large-title-bold",
        ),
    ] {
        insert_hidden(
            &mut doc,
            &format!("tinto.button.{sz}.height"),
            ValueType::Number,
            Value::Number(h),
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.button.{sz}.inset"),
            ValueType::Number,
            Value::Number(inset),
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.button.{sz}.gap"),
            ValueType::Number,
            Value::Number(gap),
        );
        insert_ref(
            &mut doc,
            &format!("tinto.button.{sz}.radius"),
            ValueType::Number,
            rad_ref,
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.button.{sz}.adornment"),
            ValueType::Number,
            Value::Number(adorn),
        );
        insert_ref(
            &mut doc,
            &format!("tinto.button.{sz}.text"),
            ValueType::Typography,
            txt_ref,
        );
    }

    // -----------------------------------------------------------------------
    // Component: tinto.select.*
    insert_ref(
        &mut doc,
        "tinto.select.bg",
        ValueType::Color,
        "tinto.intent.neutral.bg",
    );
    insert_ref(
        &mut doc,
        "tinto.select.bg-hover",
        ValueType::Color,
        "tinto.intent.neutral.bg-hover",
    );
    insert_ref(
        &mut doc,
        "tinto.select.border",
        ValueType::Color,
        "tinto.surface.border-muted",
    );
    insert_ref(
        &mut doc,
        "tinto.select.popup-bg",
        ValueType::Color,
        "tinto.surface.panel",
    );
    insert_ref(
        &mut doc,
        "tinto.select.popup-border",
        ValueType::Color,
        "tinto.surface.border",
    );
    insert_ref(
        &mut doc,
        "tinto.select.fg",
        ValueType::Color,
        "tinto.intent.neutral.fg",
    );
    insert_ref(
        &mut doc,
        "tinto.select.fg-muted",
        ValueType::Color,
        "tinto.intent.neutral.fg-muted",
    );
    insert_ref(
        &mut doc,
        "tinto.select.fg-disabled",
        ValueType::Color,
        "tinto.interaction.disabled.fg",
    );
    insert_ref(
        &mut doc,
        "tinto.select.border-width",
        ValueType::Number,
        "tinto.border-width.outline",
    );
    insert_ref(
        &mut doc,
        "tinto.select.ring",
        ValueType::Color,
        "tinto.interaction.focus-ring",
    );
    insert_ref(
        &mut doc,
        "tinto.select.ring-width",
        ValueType::Number,
        "tinto.border-width.focus-ring",
    );
    insert_ref(
        &mut doc,
        "tinto.select.disabled.bg",
        ValueType::Color,
        "tinto.interaction.disabled.bg",
    );
    insert_ref(
        &mut doc,
        "tinto.select.disabled.border",
        ValueType::Color,
        "tinto.interaction.disabled.border",
    );
    insert_ref(
        &mut doc,
        "tinto.select.disabled.fg",
        ValueType::Color,
        "tinto.interaction.disabled.fg",
    );
    for (sz, h, inset, item_py, gap, rad, inner_rad, txt, grp) in [
        (
            "small",
            28.0,
            10.0,
            4.0,
            6.0,
            "tinto.radius.small",
            "tinto.radius.small-inner",
            "tinto.typography.small-title",
            "tinto.typography.small-title-bold",
        ),
        (
            "default",
            32.0,
            12.0,
            6.0,
            8.0,
            "tinto.radius.default",
            "tinto.radius.default-inner",
            "tinto.typography.default-title",
            "tinto.typography.default-title-bold",
        ),
        (
            "large",
            36.0,
            14.0,
            8.0,
            8.0,
            "tinto.radius.large",
            "tinto.radius.large-inner",
            "tinto.typography.large-title",
            "tinto.typography.large-title-bold",
        ),
    ] {
        insert_hidden(
            &mut doc,
            &format!("tinto.select.{sz}.height"),
            ValueType::Number,
            Value::Number(h),
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.select.{sz}.inset"),
            ValueType::Number,
            Value::Number(inset),
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.select.{sz}.item-py"),
            ValueType::Number,
            Value::Number(item_py),
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.select.{sz}.gap"),
            ValueType::Number,
            Value::Number(gap),
        );
        insert_ref(
            &mut doc,
            &format!("tinto.select.{sz}.radius"),
            ValueType::Number,
            rad,
        );
        insert_ref(
            &mut doc,
            &format!("tinto.select.{sz}.inner-radius"),
            ValueType::Number,
            inner_rad,
        );
        insert_ref(
            &mut doc,
            &format!("tinto.select.{sz}.text"),
            ValueType::Typography,
            txt,
        );
        insert_ref(
            &mut doc,
            &format!("tinto.select.{sz}.text-group"),
            ValueType::Typography,
            grp,
        );
    }

    // -----------------------------------------------------------------------
    // Component: tinto.combobox.*
    insert_ref(
        &mut doc,
        "tinto.combobox.bg",
        ValueType::Color,
        "tinto.intent.neutral.bg",
    );
    insert_ref(
        &mut doc,
        "tinto.combobox.border",
        ValueType::Color,
        "tinto.surface.border-muted",
    );
    insert_ref(
        &mut doc,
        "tinto.combobox.popup-bg",
        ValueType::Color,
        "tinto.surface.panel",
    );
    insert_ref(
        &mut doc,
        "tinto.combobox.popup-border",
        ValueType::Color,
        "tinto.surface.border",
    );
    insert_ref(
        &mut doc,
        "tinto.combobox.fg",
        ValueType::Color,
        "tinto.intent.neutral.fg",
    );
    insert_ref(
        &mut doc,
        "tinto.combobox.fg-muted",
        ValueType::Color,
        "tinto.intent.neutral.fg-muted",
    );
    insert_ref(
        &mut doc,
        "tinto.combobox.fg-disabled",
        ValueType::Color,
        "tinto.interaction.disabled.fg",
    );
    insert_ref(
        &mut doc,
        "tinto.combobox.border-width",
        ValueType::Number,
        "tinto.border-width.outline",
    );
    insert_ref(
        &mut doc,
        "tinto.combobox.ring",
        ValueType::Color,
        "tinto.interaction.focus-ring",
    );
    insert_ref(
        &mut doc,
        "tinto.combobox.ring-width",
        ValueType::Number,
        "tinto.border-width.focus-ring",
    );
    insert_ref(
        &mut doc,
        "tinto.combobox.disabled.bg",
        ValueType::Color,
        "tinto.interaction.disabled.bg",
    );
    insert_ref(
        &mut doc,
        "tinto.combobox.disabled.border",
        ValueType::Color,
        "tinto.interaction.disabled.border",
    );
    insert_ref(
        &mut doc,
        "tinto.combobox.disabled.fg",
        ValueType::Color,
        "tinto.interaction.disabled.fg",
    );
    for (sz, h, inset, item_py, gap, rad, inner_rad, txt, grp) in [
        (
            "small",
            28.0,
            10.0,
            4.0,
            6.0,
            "tinto.radius.small",
            "tinto.radius.small-inner",
            "tinto.typography.small-title",
            "tinto.typography.small-title-bold",
        ),
        (
            "default",
            32.0,
            12.0,
            6.0,
            8.0,
            "tinto.radius.default",
            "tinto.radius.default-inner",
            "tinto.typography.default-title",
            "tinto.typography.default-title-bold",
        ),
        (
            "large",
            36.0,
            14.0,
            8.0,
            8.0,
            "tinto.radius.large",
            "tinto.radius.large-inner",
            "tinto.typography.large-title",
            "tinto.typography.large-title-bold",
        ),
    ] {
        insert_hidden(
            &mut doc,
            &format!("tinto.combobox.{sz}.height"),
            ValueType::Number,
            Value::Number(h),
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.combobox.{sz}.inset"),
            ValueType::Number,
            Value::Number(inset),
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.combobox.{sz}.item-py"),
            ValueType::Number,
            Value::Number(item_py),
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.combobox.{sz}.gap"),
            ValueType::Number,
            Value::Number(gap),
        );
        insert_ref(
            &mut doc,
            &format!("tinto.combobox.{sz}.radius"),
            ValueType::Number,
            rad,
        );
        insert_ref(
            &mut doc,
            &format!("tinto.combobox.{sz}.inner-radius"),
            ValueType::Number,
            inner_rad,
        );
        insert_ref(
            &mut doc,
            &format!("tinto.combobox.{sz}.text"),
            ValueType::Typography,
            txt,
        );
        insert_ref(
            &mut doc,
            &format!("tinto.combobox.{sz}.text-group"),
            ValueType::Typography,
            grp,
        );
    }

    // -----------------------------------------------------------------------
    // Component: tinto.dialog.*
    insert_ref(
        &mut doc,
        "tinto.dialog.scrim",
        ValueType::Color,
        "tinto.surface.scrim",
    );
    insert_ref(
        &mut doc,
        "tinto.dialog.surface",
        ValueType::Color,
        "tinto.surface.panel",
    );
    insert_ref(
        &mut doc,
        "tinto.dialog.border",
        ValueType::Color,
        "tinto.surface.border-muted",
    );
    insert_ref(
        &mut doc,
        "tinto.dialog.border-width",
        ValueType::Number,
        "tinto.border-width.outline",
    );
    insert_ref(
        &mut doc,
        "tinto.dialog.radius",
        ValueType::Number,
        "tinto.radius.default",
    );
    insert_ref(
        &mut doc,
        "tinto.dialog.inset",
        ValueType::Number,
        "tinto.inset.4",
    );
    insert_ref(
        &mut doc,
        "tinto.dialog.header-gap",
        ValueType::Number,
        "tinto.gap.2",
    );
    insert_ref(
        &mut doc,
        "tinto.dialog.body-gap",
        ValueType::Number,
        "tinto.gap.4",
    );
    insert_ref(
        &mut doc,
        "tinto.dialog.footer-gap",
        ValueType::Number,
        "tinto.gap.3",
    );
    insert_ref(
        &mut doc,
        "tinto.dialog.text",
        ValueType::Color,
        "tinto.surface.text",
    );
    insert_ref(
        &mut doc,
        "tinto.dialog.text-muted",
        ValueType::Color,
        "tinto.surface.text-muted",
    );
    insert_ref(
        &mut doc,
        "tinto.dialog.title-text",
        ValueType::Typography,
        "tinto.typography.default-title-bold",
    );
    insert_ref(
        &mut doc,
        "tinto.dialog.description-text",
        ValueType::Typography,
        "tinto.typography.default-regular",
    );
    insert_ref(
        &mut doc,
        "tinto.dialog.shadow",
        ValueType::Shadow,
        "tinto.shadow.lg",
    );

    // -----------------------------------------------------------------------
    // Component: tinto.hover-card.*
    insert_ref(
        &mut doc,
        "tinto.hover-card.bg",
        ValueType::Color,
        "tinto.surface.panel",
    );
    insert_ref(
        &mut doc,
        "tinto.hover-card.border",
        ValueType::Color,
        "tinto.surface.border-muted",
    );
    insert_ref(
        &mut doc,
        "tinto.hover-card.border-width",
        ValueType::Number,
        "tinto.border-width.outline",
    );
    insert_ref(
        &mut doc,
        "tinto.hover-card.radius",
        ValueType::Number,
        "tinto.radius.default",
    );
    insert_ref(
        &mut doc,
        "tinto.hover-card.inset",
        ValueType::Number,
        "tinto.inset.3",
    );
    insert_ref(
        &mut doc,
        "tinto.hover-card.shadow",
        ValueType::Shadow,
        "tinto.shadow.lg",
    );

    // -----------------------------------------------------------------------
    // Component: tinto.menu.*
    insert_ref(
        &mut doc,
        "tinto.menu.bg",
        ValueType::Color,
        "tinto.surface.panel",
    );
    insert_ref(
        &mut doc,
        "tinto.menu.border",
        ValueType::Color,
        "tinto.surface.border-muted",
    );
    insert_ref(
        &mut doc,
        "tinto.menu.border-width",
        ValueType::Number,
        "tinto.border-width.outline",
    );
    insert_ref(
        &mut doc,
        "tinto.menu.radius",
        ValueType::Number,
        "tinto.radius.default",
    );
    insert_ref(
        &mut doc,
        "tinto.menu.inset-y",
        ValueType::Number,
        "tinto.inset.1",
    );
    insert_ref(
        &mut doc,
        "tinto.menu.scrim",
        ValueType::Color,
        "tinto.surface.scrim",
    );
    insert_ref(
        &mut doc,
        "tinto.menu.shadow",
        ValueType::Shadow,
        "tinto.shadow.md",
    );

    // -----------------------------------------------------------------------
    // Component: tinto.menu-item.*
    insert_hidden(
        &mut doc,
        "tinto.menu-item.bg",
        ValueType::Color,
        color("#00000000"),
    );
    insert_ref(
        &mut doc,
        "tinto.menu-item.ring-width",
        ValueType::Number,
        "tinto.border-width.focus-ring",
    );
    insert_hidden(
        &mut doc,
        "tinto.menu-item.height",
        ValueType::Number,
        Value::Number(28.0),
    );
    insert_ref(
        &mut doc,
        "tinto.menu-item.outer-inset",
        ValueType::Number,
        "tinto.inset.1",
    );
    insert_ref(
        &mut doc,
        "tinto.menu-item.inset-x",
        ValueType::Number,
        "tinto.inset.3",
    );
    insert_ref(
        &mut doc,
        "tinto.menu-item.gap",
        ValueType::Number,
        "tinto.gap.2",
    );
    insert_ref(
        &mut doc,
        "tinto.menu-item.radius",
        ValueType::Number,
        "tinto.radius.small",
    );
    insert_hidden(
        &mut doc,
        "tinto.menu-item.adornment",
        ValueType::Number,
        Value::Number(14.0),
    );
    insert_ref(
        &mut doc,
        "tinto.menu-item.text",
        ValueType::Typography,
        "tinto.typography.small-regular",
    );
    insert_ref(
        &mut doc,
        "tinto.menu-item.shortcut-text",
        ValueType::Typography,
        "tinto.typography.small-subtitle",
    );

    insert_ref(
        &mut doc,
        "tinto.menu-item.default.fg",
        ValueType::Color,
        "tinto.surface.text",
    );
    insert_ref(
        &mut doc,
        "tinto.menu-item.default.bg-hover",
        ValueType::Color,
        "tinto.intent.primary.bg",
    );
    insert_ref(
        &mut doc,
        "tinto.menu-item.default.bg-active",
        ValueType::Color,
        "tinto.intent.primary.bg-active",
    );
    insert_ref(
        &mut doc,
        "tinto.menu-item.default.fg-hover",
        ValueType::Color,
        "tinto.intent.primary.fg",
    );
    insert_ref(
        &mut doc,
        "tinto.menu-item.default.shortcut-fg",
        ValueType::Color,
        "tinto.surface.text-subtle",
    );
    insert_ref(
        &mut doc,
        "tinto.menu-item.default.ring",
        ValueType::Color,
        "tinto.interaction.focus-ring",
    );

    insert_ref(
        &mut doc,
        "tinto.menu-item.danger.fg",
        ValueType::Color,
        "tinto.surface.text-danger",
    );
    insert_ref(
        &mut doc,
        "tinto.menu-item.danger.bg-hover",
        ValueType::Color,
        "tinto.intent.danger.bg",
    );
    insert_ref(
        &mut doc,
        "tinto.menu-item.danger.bg-active",
        ValueType::Color,
        "tinto.intent.danger.bg-active",
    );
    insert_ref(
        &mut doc,
        "tinto.menu-item.danger.fg-hover",
        ValueType::Color,
        "tinto.intent.danger.fg",
    );
    insert_ref(
        &mut doc,
        "tinto.menu-item.danger.shortcut-fg",
        ValueType::Color,
        "tinto.surface.text-danger",
    );
    insert_ref(
        &mut doc,
        "tinto.menu-item.danger.ring",
        ValueType::Color,
        "tinto.interaction.focus-ring-danger",
    );

    insert_ref(
        &mut doc,
        "tinto.menu-item.disabled.fg",
        ValueType::Color,
        "tinto.interaction.disabled.fg",
    );

    // -----------------------------------------------------------------------
    // Component: tinto.menu-separator.*
    insert_ref(
        &mut doc,
        "tinto.menu-separator.color",
        ValueType::Color,
        "tinto.surface.border-muted",
    );
    insert_ref(
        &mut doc,
        "tinto.menu-separator.thickness",
        ValueType::Number,
        "tinto.border-width.separator",
    );
    insert_ref(
        &mut doc,
        "tinto.menu-separator.margin-y",
        ValueType::Number,
        "tinto.inset.1",
    );

    // -----------------------------------------------------------------------
    // Component: tinto.segmented-control.*
    insert_ref(
        &mut doc,
        "tinto.segmented-control.track-bg",
        ValueType::Color,
        "tinto.intent.neutral.bg",
    );
    insert_ref(
        &mut doc,
        "tinto.segmented-control.track-border",
        ValueType::Color,
        "tinto.surface.border-muted",
    );
    insert_ref(
        &mut doc,
        "tinto.segmented-control.indicator-bg",
        ValueType::Color,
        "tinto.surface.panel",
    );
    insert_ref(
        &mut doc,
        "tinto.segmented-control.indicator-border",
        ValueType::Color,
        "tinto.surface.border",
    );
    insert_ref(
        &mut doc,
        "tinto.segmented-control.fg",
        ValueType::Color,
        "tinto.intent.neutral.fg-muted",
    );
    insert_ref(
        &mut doc,
        "tinto.segmented-control.fg-selected",
        ValueType::Color,
        "tinto.intent.neutral.fg",
    );
    insert_ref(
        &mut doc,
        "tinto.segmented-control.fg-muted",
        ValueType::Color,
        "tinto.intent.neutral.fg-muted",
    );
    insert_ref(
        &mut doc,
        "tinto.segmented-control.fg-disabled",
        ValueType::Color,
        "tinto.interaction.disabled.fg",
    );
    insert_ref(
        &mut doc,
        "tinto.segmented-control.border-width",
        ValueType::Number,
        "tinto.border-width.outline",
    );
    insert_ref(
        &mut doc,
        "tinto.segmented-control.ring",
        ValueType::Color,
        "tinto.interaction.focus-ring",
    );
    insert_ref(
        &mut doc,
        "tinto.segmented-control.ring-width",
        ValueType::Number,
        "tinto.border-width.focus-ring",
    );
    insert_ref(
        &mut doc,
        "tinto.segmented-control.disabled.track-bg",
        ValueType::Color,
        "tinto.interaction.disabled.bg",
    );
    insert_ref(
        &mut doc,
        "tinto.segmented-control.disabled.track-border",
        ValueType::Color,
        "tinto.interaction.disabled.border",
    );
    insert_ref(
        &mut doc,
        "tinto.segmented-control.disabled.indicator-bg",
        ValueType::Color,
        "tinto.intent.neutral.bg-strong",
    );
    insert_ref(
        &mut doc,
        "tinto.segmented-control.disabled.indicator-border",
        ValueType::Color,
        "tinto.interaction.disabled.border",
    );
    for (sz, h, ih, ii, inset, cg, ig, rad, irad, txt, txtsel) in [
        (
            "small",
            28.0,
            22.0,
            3.0,
            8.0,
            6.0,
            2.0,
            "tinto.radius.small",
            "tinto.radius.small-inner",
            "tinto.typography.small-title",
            "tinto.typography.small-title-bold",
        ),
        (
            "default",
            32.0,
            26.0,
            3.0,
            10.0,
            8.0,
            2.0,
            "tinto.radius.default",
            "tinto.radius.default-inner",
            "tinto.typography.default-title",
            "tinto.typography.default-title-bold",
        ),
        (
            "large",
            36.0,
            30.0,
            3.0,
            12.0,
            8.0,
            4.0,
            "tinto.radius.large",
            "tinto.radius.large-inner",
            "tinto.typography.large-title",
            "tinto.typography.large-title-bold",
        ),
    ] {
        insert_hidden(
            &mut doc,
            &format!("tinto.segmented-control.{sz}.height"),
            ValueType::Number,
            Value::Number(h),
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.segmented-control.{sz}.inner-height"),
            ValueType::Number,
            Value::Number(ih),
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.segmented-control.{sz}.inner-inset"),
            ValueType::Number,
            Value::Number(ii),
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.segmented-control.{sz}.inset"),
            ValueType::Number,
            Value::Number(inset),
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.segmented-control.{sz}.content-gap"),
            ValueType::Number,
            Value::Number(cg),
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.segmented-control.{sz}.item-gap"),
            ValueType::Number,
            Value::Number(ig),
        );
        insert_ref(
            &mut doc,
            &format!("tinto.segmented-control.{sz}.radius"),
            ValueType::Number,
            rad,
        );
        insert_ref(
            &mut doc,
            &format!("tinto.segmented-control.{sz}.inner-radius"),
            ValueType::Number,
            irad,
        );
        insert_ref(
            &mut doc,
            &format!("tinto.segmented-control.{sz}.text"),
            ValueType::Typography,
            txt,
        );
        insert_ref(
            &mut doc,
            &format!("tinto.segmented-control.{sz}.text-selected"),
            ValueType::Typography,
            txtsel,
        );
    }

    // -----------------------------------------------------------------------
    // Component: tinto.tree.*
    insert_ref(
        &mut doc,
        "tinto.tree.fg",
        ValueType::Color,
        "tinto.surface.text",
    );
    insert_ref(
        &mut doc,
        "tinto.tree.fg-muted",
        ValueType::Color,
        "tinto.surface.text-muted",
    );
    insert_ref(
        &mut doc,
        "tinto.tree.fg-disabled",
        ValueType::Color,
        "tinto.interaction.disabled.fg",
    );
    insert_ref(
        &mut doc,
        "tinto.tree.bg-hover",
        ValueType::Color,
        "tinto.intent.neutral.bg-hover",
    );
    insert_ref(
        &mut doc,
        "tinto.tree.bg-selected",
        ValueType::Color,
        "tinto.intent.primary.selected",
    );
    insert_ref(
        &mut doc,
        "tinto.tree.bg-selected-hover",
        ValueType::Color,
        "tinto.intent.primary.selected-hover",
    );
    insert_ref(
        &mut doc,
        "tinto.tree.ring",
        ValueType::Color,
        "tinto.interaction.focus-ring",
    );
    insert_ref(
        &mut doc,
        "tinto.tree.ring-width",
        ValueType::Number,
        "tinto.border-width.focus-ring",
    );
    for (sz, rh, ix, gap, indent, chev, rad, txt) in [
        (
            "small",
            26.0,
            8.0,
            6.0,
            14.0,
            18.0,
            "tinto.radius.small-inner",
            "tinto.typography.small-title",
        ),
        (
            "default",
            30.0,
            10.0,
            8.0,
            16.0,
            20.0,
            "tinto.radius.default-inner",
            "tinto.typography.default-title",
        ),
        (
            "large",
            36.0,
            12.0,
            8.0,
            20.0,
            24.0,
            "tinto.radius.large-inner",
            "tinto.typography.large-title",
        ),
    ] {
        insert_hidden(
            &mut doc,
            &format!("tinto.tree.{sz}.row-height"),
            ValueType::Number,
            Value::Number(rh),
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.tree.{sz}.inset-x"),
            ValueType::Number,
            Value::Number(ix),
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.tree.{sz}.gap"),
            ValueType::Number,
            Value::Number(gap),
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.tree.{sz}.indent"),
            ValueType::Number,
            Value::Number(indent),
        );
        insert_hidden(
            &mut doc,
            &format!("tinto.tree.{sz}.chevron-size"),
            ValueType::Number,
            Value::Number(chev),
        );
        insert_ref(
            &mut doc,
            &format!("tinto.tree.{sz}.radius"),
            ValueType::Number,
            rad,
        );
        insert_ref(
            &mut doc,
            &format!("tinto.tree.{sz}.text"),
            ValueType::Typography,
            txt,
        );
    }

    // -----------------------------------------------------------------------
    // Component: tinto.slot.*
    insert_ref(
        &mut doc,
        "tinto.slot.fill",
        ValueType::Color,
        "tinto.intent.primary.translucent",
    );
    insert_ref(
        &mut doc,
        "tinto.slot.border",
        ValueType::Color,
        "tinto.intent.primary.accent",
    );
    insert_ref(
        &mut doc,
        "tinto.slot.border-width",
        ValueType::Number,
        "tinto.border-width.outline",
    );
    insert_ref(
        &mut doc,
        "tinto.slot.radius",
        ValueType::Number,
        "tinto.radius.default",
    );
    insert_hidden(
        &mut doc,
        "tinto.slot.size",
        ValueType::Number,
        Value::Number(32.0),
    );
    insert_ref(
        &mut doc,
        "tinto.slot.inset",
        ValueType::Number,
        "tinto.inset.2",
    );
    insert_ref(
        &mut doc,
        "tinto.slot.text",
        ValueType::Typography,
        "tinto.typography.small-regular",
    );
    insert_ref(
        &mut doc,
        "tinto.slot.label",
        ValueType::Color,
        "tinto.surface.text-subtle",
    );

    // -----------------------------------------------------------------------
    // Component: tinto.keymap-editor.*
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.surface-app",
        ValueType::Color,
        "tinto.surface.app",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.surface-panel1",
        ValueType::Color,
        "tinto.surface.panel",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.surface-panel2",
        ValueType::Color,
        "tinto.surface.panel-alt",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.surface-overlay",
        ValueType::Color,
        "tinto.surface.overlay",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.alternate-row",
        ValueType::Color,
        "tinto.surface.alternate-row",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.scrim",
        ValueType::Color,
        "tinto.surface.scrim",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.border",
        ValueType::Color,
        "tinto.surface.border",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.border-muted",
        ValueType::Color,
        "tinto.surface.border-muted",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.outline-width",
        ValueType::Number,
        "tinto.border-width.outline",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.text",
        ValueType::Color,
        "tinto.surface.text",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.text-muted",
        ValueType::Color,
        "tinto.surface.text-muted",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.text-subtle",
        ValueType::Color,
        "tinto.surface.text-subtle",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.text-danger",
        ValueType::Color,
        "tinto.surface.text-danger",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.text-warning",
        ValueType::Color,
        "tinto.surface.text-warning",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.neutral-bg",
        ValueType::Color,
        "tinto.intent.neutral.bg",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.neutral-hover",
        ValueType::Color,
        "tinto.intent.neutral.bg-hover",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.primary-accent",
        ValueType::Color,
        "tinto.intent.primary.accent",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.primary-translucent",
        ValueType::Color,
        "tinto.intent.primary.translucent",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.danger-bg",
        ValueType::Color,
        "tinto.intent.danger.bg",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.danger-translucent",
        ValueType::Color,
        "tinto.intent.danger.translucent",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.warning-accent",
        ValueType::Color,
        "tinto.intent.warning.accent",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.warning-translucent",
        ValueType::Color,
        "tinto.intent.warning.translucent",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.gap1",
        ValueType::Number,
        "tinto.gap.1",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.gap2",
        ValueType::Number,
        "tinto.gap.2",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.gap3",
        ValueType::Number,
        "tinto.gap.3",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.inset1",
        ValueType::Number,
        "tinto.inset.1",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.inset2",
        ValueType::Number,
        "tinto.inset.2",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.inset3",
        ValueType::Number,
        "tinto.inset.3",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.inset4",
        ValueType::Number,
        "tinto.inset.4",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.inset6",
        ValueType::Number,
        "tinto.inset.6",
    );
    insert_hidden(
        &mut doc,
        "tinto.keymap-editor.control-height",
        ValueType::Number,
        Value::Number(28.0),
    );
    insert_hidden(
        &mut doc,
        "tinto.keymap-editor.row-height",
        ValueType::Number,
        Value::Number(32.0),
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.radius-small",
        ValueType::Number,
        "tinto.radius.small",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.radius-small-inner",
        ValueType::Number,
        "tinto.radius.small-inner",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.radius-default",
        ValueType::Number,
        "tinto.radius.default",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.text-small",
        ValueType::Typography,
        "tinto.typography.small-regular",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.text-small-bold",
        ValueType::Typography,
        "tinto.typography.small-title-bold",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.text-small-code",
        ValueType::Typography,
        "tinto.typography.small-code",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.text-default-bold",
        ValueType::Typography,
        "tinto.typography.default-title-bold",
    );
    insert_ref(
        &mut doc,
        "tinto.keymap-editor.text-default-code",
        ValueType::Typography,
        "tinto.typography.default-code",
    );

    // Color-mode modifier (`light` = base, `dark` = dark overrides)
    let color_mode = Modifier::new("light")
        .with_context("light", Context::new())
        .with_context("dark", dark);
    doc.insert_modifier("colorMode", color_mode);
    doc.resolution_order.push("colorMode".to_owned());

    doc
}

// ---------------------------------------------------------------------------
// O(1) Token-baked lookup tables (`CompiledTintoLooks` & `CompiledTintoLookProvider`)

/// Flat pre-computed `O(1)` lookup tables for all styled components in `tinto_components`,
/// baked directly from resolved [`Tokens`] (`tinto.*`).
#[derive(Debug, Clone)]
pub struct CompiledTintoLooks {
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
}

impl Default for CompiledTintoLooks {
    fn default() -> Self {
        Self::from_tokens(&Tokens::default())
    }
}

impl CompiledTintoLooks {
    /// Bakes every `tinto_components` look table in one pass from resolved `tokens` (`tinto.*`),
    /// falling back cleanly to each component's neutral default for any absent token.
    pub fn from_tokens(tokens: &Tokens) -> Self {
        Self {
            button: bake_buttons(tokens),
            select: bake_selects(tokens),
            combobox: bake_comboboxes(tokens),
            dialog: bake_dialog(tokens),
            hover_card: bake_hover_card(tokens),
            menu: bake_menu(tokens),
            menu_item: bake_menu_items(tokens),
            menu_separator: bake_menu_separator(tokens),
            segmented_control: bake_segmented_controls(tokens),
            tree: bake_trees(tokens),
            keymap_editor: bake_keymap_editor(tokens),
            slot: bake_slot(tokens),
        }
    }
}

/// Fast `O(1)` [`TintoLookProvider`] backed by [`CompiledTintoLooks`], zero string lookups on read.
pub struct CompiledTintoLookProvider {
    looks: RwLock<Arc<CompiledTintoLooks>>,
}

impl CompiledTintoLookProvider {
    /// Bakes a new provider directly from `tokens`.
    pub fn from_tokens(tokens: &Tokens) -> Self {
        Self {
            looks: RwLock::new(Arc::new(CompiledTintoLooks::from_tokens(tokens))),
        }
    }

    /// Re-bakes all flat lookup tables in place from `tokens`.
    pub fn update_tokens(&self, tokens: &Tokens) {
        let next = Arc::new(CompiledTintoLooks::from_tokens(tokens));
        let mut guard = self
            .looks
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = next;
    }

    /// Returns a snapshot of the current baked tables.
    pub fn snapshot(&self) -> Arc<CompiledTintoLooks> {
        let guard = self
            .looks
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::clone(&guard)
    }
}

impl TintoLookProvider for CompiledTintoLookProvider {
    fn button(&self, query: ButtonQuery) -> ButtonLook {
        self.snapshot().button[query.index()].clone()
    }

    fn select(&self, query: SelectQuery) -> SelectLook {
        self.snapshot().select[query.index()].clone()
    }

    fn combobox(&self, query: ComboboxQuery) -> ComboboxLook {
        self.snapshot().combobox[query.index()].clone()
    }

    fn dialog(&self) -> DialogLook {
        self.snapshot().dialog.clone()
    }

    fn hover_card(&self) -> HoverCardLook {
        self.snapshot().hover_card.clone()
    }

    fn menu(&self) -> MenuPopupLook {
        self.snapshot().menu.clone()
    }

    fn menu_item(&self, query: MenuItemQuery) -> MenuItemLook {
        self.snapshot().menu_item[query.index()].clone()
    }

    fn menu_separator(&self) -> MenuSeparatorLook {
        self.snapshot().menu_separator.clone()
    }

    fn segmented_control(&self, query: SegmentedControlQuery) -> SegmentedControlLook {
        self.snapshot().segmented_control[query.index()].clone()
    }

    fn tree(&self, query: TreeQuery) -> TreeLook {
        self.snapshot().tree[query.index()].clone()
    }

    fn keymap_editor(&self) -> KeymapEditorLook {
        self.snapshot().keymap_editor.clone()
    }

    fn slot(&self) -> SlotLook {
        self.snapshot().slot.clone()
    }
}

// ---------------------------------------------------------------------------
// Per-component bakers (read `tinto.<component>.*` directly from `&Tokens`)

fn transparent() -> Hsla {
    rgba(0x00000000).into()
}

fn bake_buttons(tokens: &Tokens) -> [ButtonLook; ButtonQuery::COUNT] {
    let base_border = tokens.color("tinto.button.border");
    let base_border_w = tokens.number("tinto.button.border-width");
    let outlined_border_w = tokens.number("tinto.button.outlined.border-width");
    let base_ring = tokens.color("tinto.button.ring");
    let base_ring_w = tokens.number("tinto.button.ring-width");
    let disabled_bg = tokens.color("tinto.button.disabled.bg");
    let disabled_fg = tokens.color("tinto.button.disabled.fg");
    let disabled_border = tokens.color("tinto.button.disabled.border");

    let sizes: [(
        Option<f32>,
        Option<f32>,
        Option<f32>,
        Option<f32>,
        Option<f32>,
        Option<nsh_core::element::Typography>,
    ); 3] = ComponentSize::ALL.map(|sz| {
        let s = sz.name();
        (
            tokens.number(&format!("tinto.button.{s}.height")),
            tokens.number(&format!("tinto.button.{s}.inset")),
            tokens.number(&format!("tinto.button.{s}.gap")),
            tokens.number(&format!("tinto.button.{s}.radius")),
            tokens.number(&format!("tinto.button.{s}.adornment")),
            tokens
                .typography(&format!("tinto.button.{s}.text"))
                .cloned(),
        )
    });

    let variants: [(
        Option<Hsla>,
        Option<Hsla>,
        Option<Hsla>,
        Option<Hsla>,
        Option<Hsla>,
        Option<Hsla>,
    ); 6] = ButtonVariant::ALL.map(|var| {
        let v = var.name();
        (
            tokens.color(&format!("tinto.button.{v}.bg")),
            tokens.color(&format!("tinto.button.{v}.bg-hover")),
            tokens.color(&format!("tinto.button.{v}.bg-active")),
            tokens.color(&format!("tinto.button.{v}.fg")),
            tokens.color(&format!("tinto.button.{v}.fg-hover")),
            tokens.color(&format!("tinto.button.{v}.ring")),
        )
    });

    std::array::from_fn(|idx| {
        let q = ButtonQuery::from_index(idx);
        let mut look = ButtonLook::neutral_default(q);

        if let Some(c) = base_border {
            look.border = c;
        }
        if let Some(n) = base_border_w {
            look.border_width = n;
        }
        if let Some(c) = base_ring {
            look.ring = c;
        }
        if let Some(n) = base_ring_w {
            look.ring_width = n;
        }

        let (h, inset, gap, rad, adorn, txt) = &sizes[q.size.index()];
        if let Some(n) = h {
            look.height = *n;
        }
        if let Some(n) = inset {
            look.inset = *n;
        }
        if let Some(n) = gap {
            look.gap = *n;
        }
        if let Some(n) = rad {
            look.radius = *n;
        }
        if let Some(n) = adorn {
            look.adornment = *n;
        }
        if let Some(t) = txt {
            look.text = t.clone();
        }

        let (bg, bg_h, bg_a, fg, fg_h, ring) = variants[q.variant.index()];
        if let Some(c) = bg {
            look.bg = c;
        }
        if let Some(c) = bg_h {
            look.bg_hover = c;
        }
        if let Some(c) = bg_a {
            look.bg_active = c;
        }
        if let Some(c) = fg {
            look.fg = c;
        }
        if let Some(c) = fg_h {
            look.fg_hover = c;
        }
        if let Some(c) = ring {
            look.ring = c;
        }

        if q.outlined {
            if q.variant == ButtonVariant::Link {
                look.border_width = 0.0;
            } else if let Some(n) = outlined_border_w {
                look.border_width = n;
            }
        }

        if q.disabled {
            if matches!(q.variant, ButtonVariant::Ghost | ButtonVariant::Link) {
                look.bg = transparent();
                look.bg_hover = transparent();
                look.bg_active = transparent();
            } else if let Some(c) = disabled_bg {
                look.bg = c;
                look.bg_hover = c;
                look.bg_active = c;
            }
            if let Some(c) = disabled_fg {
                look.fg = c;
                look.fg_hover = c;
            }
            if let Some(c) = disabled_border {
                look.border = c;
            }
        }

        look
    })
}

fn bake_selects(tokens: &Tokens) -> [SelectLook; SelectQuery::COUNT] {
    let bg = tokens.color("tinto.select.bg");
    let bg_hover = tokens.color("tinto.select.bg-hover");
    let border = tokens.color("tinto.select.border");
    let popup_bg = tokens.color("tinto.select.popup-bg");
    let popup_border = tokens.color("tinto.select.popup-border");
    let fg = tokens.color("tinto.select.fg");
    let fg_muted = tokens.color("tinto.select.fg-muted");
    let fg_disabled = tokens.color("tinto.select.fg-disabled");
    let border_width = tokens.number("tinto.select.border-width");
    let ring = tokens.color("tinto.select.ring");
    let ring_width = tokens.number("tinto.select.ring-width");
    let dis_bg = tokens.color("tinto.select.disabled.bg");
    let dis_border = tokens.color("tinto.select.disabled.border");
    let dis_fg = tokens.color("tinto.select.disabled.fg");

    let sizes = ComponentSize::ALL.map(|sz| {
        let s = sz.name();
        (
            tokens.number(&format!("tinto.select.{s}.height")),
            tokens.number(&format!("tinto.select.{s}.inset")),
            tokens.number(&format!("tinto.select.{s}.item-py")),
            tokens.number(&format!("tinto.select.{s}.gap")),
            tokens.number(&format!("tinto.select.{s}.radius")),
            tokens.number(&format!("tinto.select.{s}.inner-radius")),
            tokens
                .typography(&format!("tinto.select.{s}.text"))
                .cloned(),
            tokens
                .typography(&format!("tinto.select.{s}.text-group"))
                .cloned(),
        )
    });

    std::array::from_fn(|idx| {
        let q = SelectQuery::from_index(idx);
        let mut look = SelectLook::neutral_default(q);
        if let Some(c) = bg {
            look.bg = c;
        }
        if let Some(c) = bg_hover {
            look.bg_hover = c;
        }
        if let Some(c) = border {
            look.border = c;
        }
        if let Some(c) = popup_bg {
            look.popup_bg = c;
        }
        if let Some(c) = popup_border {
            look.popup_border = c;
        }
        if let Some(c) = fg {
            look.fg = c;
        }
        if let Some(c) = fg_muted {
            look.fg_muted = c;
        }
        if let Some(c) = fg_disabled {
            look.fg_disabled = c;
        }
        if let Some(n) = border_width {
            look.border_width = n;
        }
        if let Some(c) = ring {
            look.ring = c;
        }
        if let Some(n) = ring_width {
            look.ring_width = n;
        }

        let (h, inset, ipy, gap, rad, irad, txt, grp) = &sizes[q.size.index()];
        if let Some(n) = h {
            look.height = *n;
        }
        if let Some(n) = inset {
            look.inset = *n;
        }
        if let Some(n) = ipy {
            look.item_py = *n;
        }
        if let Some(n) = gap {
            look.gap = *n;
        }
        if let Some(n) = rad {
            look.radius = *n;
        }
        if let Some(n) = irad {
            look.inner_radius = *n;
        }
        if let Some(t) = txt {
            look.text = t.clone();
        }
        if let Some(t) = grp {
            look.text_group = t.clone();
        }

        if q.disabled {
            if let Some(c) = dis_bg {
                look.bg = c;
                look.bg_hover = c;
            }
            if let Some(c) = dis_border {
                look.border = c;
            }
            if let Some(c) = dis_fg {
                look.fg = c;
            }
        }
        look
    })
}

fn bake_comboboxes(tokens: &Tokens) -> [ComboboxLook; ComboboxQuery::COUNT] {
    let bg = tokens.color("tinto.combobox.bg");
    let border = tokens.color("tinto.combobox.border");
    let popup_bg = tokens.color("tinto.combobox.popup-bg");
    let popup_border = tokens.color("tinto.combobox.popup-border");
    let fg = tokens.color("tinto.combobox.fg");
    let fg_muted = tokens.color("tinto.combobox.fg-muted");
    let fg_disabled = tokens.color("tinto.combobox.fg-disabled");
    let border_width = tokens.number("tinto.combobox.border-width");
    let ring = tokens.color("tinto.combobox.ring");
    let ring_width = tokens.number("tinto.combobox.ring-width");
    let dis_bg = tokens.color("tinto.combobox.disabled.bg");
    let dis_border = tokens.color("tinto.combobox.disabled.border");
    let dis_fg = tokens.color("tinto.combobox.disabled.fg");

    let sizes = ComponentSize::ALL.map(|sz| {
        let s = sz.name();
        (
            tokens.number(&format!("tinto.combobox.{s}.height")),
            tokens.number(&format!("tinto.combobox.{s}.inset")),
            tokens.number(&format!("tinto.combobox.{s}.item-py")),
            tokens.number(&format!("tinto.combobox.{s}.gap")),
            tokens.number(&format!("tinto.combobox.{s}.radius")),
            tokens.number(&format!("tinto.combobox.{s}.inner-radius")),
            tokens
                .typography(&format!("tinto.combobox.{s}.text"))
                .cloned(),
            tokens
                .typography(&format!("tinto.combobox.{s}.text-group"))
                .cloned(),
        )
    });

    std::array::from_fn(|idx| {
        let q = ComboboxQuery::from_index(idx);
        let mut look = ComboboxLook::neutral_default(q);
        if let Some(c) = bg {
            look.bg = c;
        }
        if let Some(c) = border {
            look.border = c;
        }
        if let Some(c) = popup_bg {
            look.popup_bg = c;
        }
        if let Some(c) = popup_border {
            look.popup_border = c;
        }
        if let Some(c) = fg {
            look.fg = c;
        }
        if let Some(c) = fg_muted {
            look.fg_muted = c;
        }
        if let Some(c) = fg_disabled {
            look.fg_disabled = c;
        }
        if let Some(n) = border_width {
            look.border_width = n;
        }
        if let Some(c) = ring {
            look.ring = c;
        }
        if let Some(n) = ring_width {
            look.ring_width = n;
        }

        let (h, inset, ipy, gap, rad, irad, txt, grp) = &sizes[q.size.index()];
        if let Some(n) = h {
            look.height = *n;
        }
        if let Some(n) = inset {
            look.inset = *n;
        }
        if let Some(n) = ipy {
            look.item_py = *n;
        }
        if let Some(n) = gap {
            look.gap = *n;
        }
        if let Some(n) = rad {
            look.radius = *n;
        }
        if let Some(n) = irad {
            look.inner_radius = *n;
        }
        if let Some(t) = txt {
            look.text = t.clone();
        }
        if let Some(t) = grp {
            look.text_group = t.clone();
        }

        if q.disabled {
            if let Some(c) = dis_bg {
                look.bg = c;
            }
            if let Some(c) = dis_border {
                look.border = c;
            }
            if let Some(c) = dis_fg {
                look.fg = c;
            }
        }
        look
    })
}

fn bake_dialog(tokens: &Tokens) -> DialogLook {
    let mut look = DialogLook::default();
    if let Some(c) = tokens.color("tinto.dialog.scrim") {
        look.scrim = c;
    }
    if let Some(c) = tokens.color("tinto.dialog.surface") {
        look.surface = c;
    }
    if let Some(c) = tokens.color("tinto.dialog.border") {
        look.border = c;
    }
    if let Some(n) = tokens.number("tinto.dialog.border-width") {
        look.border_width = n;
    }
    if let Some(n) = tokens.number("tinto.dialog.radius") {
        look.radius = n;
    }
    if let Some(n) = tokens.number("tinto.dialog.inset") {
        look.inset = n;
    }
    if let Some(n) = tokens.number("tinto.dialog.header-gap") {
        look.header_gap = n;
    }
    if let Some(n) = tokens.number("tinto.dialog.body-gap") {
        look.body_gap = n;
    }
    if let Some(n) = tokens.number("tinto.dialog.footer-gap") {
        look.footer_gap = n;
    }
    if let Some(c) = tokens.color("tinto.dialog.text") {
        look.text = c;
    }
    if let Some(c) = tokens.color("tinto.dialog.text-muted") {
        look.text_muted = c;
    }
    if let Some(t) = tokens.typography("tinto.dialog.title-text") {
        look.title_text = t.clone();
    }
    if let Some(t) = tokens.typography("tinto.dialog.description-text") {
        look.description_text = t.clone();
    }
    if let Some(s) = tokens.shadow("tinto.dialog.shadow") {
        look.shadow = Arc::clone(s);
    }
    look
}

fn bake_hover_card(tokens: &Tokens) -> HoverCardLook {
    let mut look = HoverCardLook::default();
    if let Some(c) = tokens.color("tinto.hover-card.bg") {
        look.bg = c;
    }
    if let Some(c) = tokens.color("tinto.hover-card.border") {
        look.border = c;
    }
    if let Some(n) = tokens.number("tinto.hover-card.border-width") {
        look.border_width = n;
    }
    if let Some(n) = tokens.number("tinto.hover-card.radius") {
        look.radius = n;
    }
    if let Some(n) = tokens.number("tinto.hover-card.inset") {
        look.inset = n;
    }
    if let Some(s) = tokens.shadow("tinto.hover-card.shadow") {
        look.shadow = Arc::clone(s);
    }
    look
}

fn bake_menu(tokens: &Tokens) -> MenuPopupLook {
    let mut look = MenuPopupLook::default();
    if let Some(c) = tokens.color("tinto.menu.bg") {
        look.bg = c;
    }
    if let Some(c) = tokens.color("tinto.menu.border") {
        look.border = c;
    }
    if let Some(n) = tokens.number("tinto.menu.border-width") {
        look.border_width = n;
    }
    if let Some(n) = tokens.number("tinto.menu.radius") {
        look.radius = n;
    }
    if let Some(n) = tokens.number("tinto.menu.inset-y") {
        look.inset_y = n;
    }
    if let Some(c) = tokens.color("tinto.menu.scrim") {
        look.scrim = c;
    }
    if let Some(s) = tokens.shadow("tinto.menu.shadow") {
        look.shadow = Arc::clone(s);
    }
    look
}

fn bake_menu_items(tokens: &Tokens) -> [MenuItemLook; MenuItemQuery::COUNT] {
    let bg = tokens.color("tinto.menu-item.bg");
    let ring_width = tokens.number("tinto.menu-item.ring-width");
    let height = tokens.number("tinto.menu-item.height");
    let outer_inset = tokens.number("tinto.menu-item.outer-inset");
    let inset_x = tokens.number("tinto.menu-item.inset-x");
    let gap = tokens.number("tinto.menu-item.gap");
    let radius = tokens.number("tinto.menu-item.radius");
    let adornment = tokens.number("tinto.menu-item.adornment");
    let text = tokens.typography("tinto.menu-item.text").cloned();
    let shortcut_text = tokens.typography("tinto.menu-item.shortcut-text").cloned();
    let disabled_fg = tokens.color("tinto.menu-item.disabled.fg");

    let variants = MenuItemVariant::ALL.map(|var| {
        let v = var.name();
        (
            tokens.color(&format!("tinto.menu-item.{v}.fg")),
            tokens.color(&format!("tinto.menu-item.{v}.bg-hover")),
            tokens.color(&format!("tinto.menu-item.{v}.bg-active")),
            tokens.color(&format!("tinto.menu-item.{v}.fg-hover")),
            tokens.color(&format!("tinto.menu-item.{v}.shortcut-fg")),
            tokens.color(&format!("tinto.menu-item.{v}.ring")),
        )
    });

    std::array::from_fn(|idx| {
        let q = MenuItemQuery::from_index(idx);
        let mut look = MenuItemLook::neutral_default(q);
        if let Some(c) = bg {
            look.bg = c;
        }
        if let Some(n) = ring_width {
            look.ring_width = n;
        }
        if let Some(n) = height {
            look.height = n;
        }
        if let Some(n) = outer_inset {
            look.outer_inset = n;
        }
        if let Some(n) = inset_x {
            look.inset_x = n;
        }
        if let Some(n) = gap {
            look.gap = n;
        }
        if let Some(n) = radius {
            look.radius = n;
        }
        if let Some(n) = adornment {
            look.adornment = n;
        }
        if let Some(t) = &text {
            look.text = t.clone();
        }
        if let Some(t) = &shortcut_text {
            look.shortcut_text = t.clone();
        }

        let (fg, bg_h, bg_a, fg_h, sc_fg, ring) = variants[q.variant.index()];
        if let Some(c) = fg {
            look.fg = c;
        }
        if let Some(c) = bg_h {
            look.bg_hover = c;
        }
        if let Some(c) = bg_a {
            look.bg_active = c;
        }
        if let Some(c) = fg_h {
            look.fg_hover = c;
        }
        if let Some(c) = sc_fg {
            look.shortcut_fg = c;
        }
        if let Some(c) = ring {
            look.ring = c;
        }

        if q.disabled {
            look.bg = transparent();
            look.bg_hover = transparent();
            look.bg_active = transparent();
            if let Some(c) = disabled_fg {
                look.fg = c;
                look.fg_hover = c;
                look.shortcut_fg = c;
            }
        }
        look
    })
}

fn bake_menu_separator(tokens: &Tokens) -> MenuSeparatorLook {
    let mut look = MenuSeparatorLook::default();
    if let Some(c) = tokens.color("tinto.menu-separator.color") {
        look.color = c;
    }
    if let Some(n) = tokens.number("tinto.menu-separator.thickness") {
        look.thickness = n;
    }
    if let Some(n) = tokens.number("tinto.menu-separator.margin-y") {
        look.margin_y = n;
    }
    look
}

fn bake_segmented_controls(
    tokens: &Tokens,
) -> [SegmentedControlLook; SegmentedControlQuery::COUNT] {
    let track_bg = tokens.color("tinto.segmented-control.track-bg");
    let track_border = tokens.color("tinto.segmented-control.track-border");
    let indicator_bg = tokens.color("tinto.segmented-control.indicator-bg");
    let indicator_border = tokens.color("tinto.segmented-control.indicator-border");
    let fg = tokens.color("tinto.segmented-control.fg");
    let fg_selected = tokens.color("tinto.segmented-control.fg-selected");
    let fg_muted = tokens.color("tinto.segmented-control.fg-muted");
    let fg_disabled = tokens.color("tinto.segmented-control.fg-disabled");
    let border_width = tokens.number("tinto.segmented-control.border-width");
    let ring = tokens.color("tinto.segmented-control.ring");
    let ring_width = tokens.number("tinto.segmented-control.ring-width");
    let dis_track_bg = tokens.color("tinto.segmented-control.disabled.track-bg");
    let dis_track_border = tokens.color("tinto.segmented-control.disabled.track-border");
    let dis_ind_bg = tokens.color("tinto.segmented-control.disabled.indicator-bg");
    let dis_ind_border = tokens.color("tinto.segmented-control.disabled.indicator-border");

    let sizes = ComponentSize::ALL.map(|sz| {
        let s = sz.name();
        (
            tokens.number(&format!("tinto.segmented-control.{s}.height")),
            tokens.number(&format!("tinto.segmented-control.{s}.inner-height")),
            tokens.number(&format!("tinto.segmented-control.{s}.inner-inset")),
            tokens.number(&format!("tinto.segmented-control.{s}.inset")),
            tokens.number(&format!("tinto.segmented-control.{s}.content-gap")),
            tokens.number(&format!("tinto.segmented-control.{s}.item-gap")),
            tokens.number(&format!("tinto.segmented-control.{s}.radius")),
            tokens.number(&format!("tinto.segmented-control.{s}.inner-radius")),
            tokens
                .typography(&format!("tinto.segmented-control.{s}.text"))
                .cloned(),
            tokens
                .typography(&format!("tinto.segmented-control.{s}.text-selected"))
                .cloned(),
        )
    });

    std::array::from_fn(|idx| {
        let q = SegmentedControlQuery::from_index(idx);
        let mut look = SegmentedControlLook::neutral_default(q);
        if let Some(c) = track_bg {
            look.track_bg = c;
        }
        if let Some(c) = track_border {
            look.track_border = c;
        }
        if let Some(c) = indicator_bg {
            look.indicator_bg = c;
        }
        if let Some(c) = indicator_border {
            look.indicator_border = c;
        }
        if let Some(c) = fg {
            look.fg = c;
        }
        if let Some(c) = fg_selected {
            look.fg_selected = c;
        }
        if let Some(c) = fg_muted {
            look.fg_muted = c;
        }
        if let Some(c) = fg_disabled {
            look.fg_disabled = c;
        }
        if let Some(n) = border_width {
            look.border_width = n;
        }
        if let Some(c) = ring {
            look.ring = c;
        }
        if let Some(n) = ring_width {
            look.ring_width = n;
        }

        let (h, ih, ii, inset, cg, ig, rad, irad, txt, txtsel) = &sizes[q.size.index()];
        if let Some(n) = h {
            look.height = *n;
        }
        if let Some(n) = ih {
            look.inner_height = *n;
        }
        if let Some(n) = ii {
            look.inner_inset = *n;
        }
        if let Some(n) = inset {
            look.inset = *n;
        }
        if let Some(n) = cg {
            look.content_gap = *n;
        }
        if let Some(n) = ig {
            look.item_gap = *n;
        }
        if let Some(n) = rad {
            look.radius = *n;
        }
        if let Some(n) = irad {
            look.inner_radius = *n;
        }
        if let Some(t) = txt {
            look.text = t.clone();
        }
        if let Some(t) = txtsel {
            look.text_selected = t.clone();
        }

        if q.disabled {
            if let Some(c) = dis_track_bg {
                look.track_bg = c;
            }
            if let Some(c) = dis_track_border {
                look.track_border = c;
            }
            if let Some(c) = dis_ind_bg {
                look.indicator_bg = c;
            }
            if let Some(c) = dis_ind_border {
                look.indicator_border = c;
            }
        }
        look
    })
}

fn bake_trees(tokens: &Tokens) -> [TreeLook; TreeQuery::COUNT] {
    let fg = tokens.color("tinto.tree.fg");
    let fg_muted = tokens.color("tinto.tree.fg-muted");
    let fg_disabled = tokens.color("tinto.tree.fg-disabled");
    let bg_hover = tokens.color("tinto.tree.bg-hover");
    let bg_selected = tokens.color("tinto.tree.bg-selected");
    let bg_selected_hover = tokens.color("tinto.tree.bg-selected-hover");
    let ring = tokens.color("tinto.tree.ring");
    let ring_width = tokens.number("tinto.tree.ring-width");

    let sizes = ComponentSize::ALL.map(|sz| {
        let s = sz.name();
        (
            tokens.number(&format!("tinto.tree.{s}.row-height")),
            tokens.number(&format!("tinto.tree.{s}.inset-x")),
            tokens.number(&format!("tinto.tree.{s}.gap")),
            tokens.number(&format!("tinto.tree.{s}.indent")),
            tokens.number(&format!("tinto.tree.{s}.chevron-size")),
            tokens.number(&format!("tinto.tree.{s}.radius")),
            tokens.typography(&format!("tinto.tree.{s}.text")).cloned(),
        )
    });

    std::array::from_fn(|idx| {
        let q = TreeQuery::from_index(idx);
        let mut look = TreeLook::neutral_default(q);
        if let Some(c) = fg {
            look.fg = c;
        }
        if let Some(c) = fg_muted {
            look.fg_muted = c;
        }
        if let Some(c) = fg_disabled {
            look.fg_disabled = c;
        }
        if let Some(c) = bg_hover {
            look.bg_hover = c;
        }
        if let Some(c) = bg_selected {
            look.bg_selected = c;
        }
        if let Some(c) = bg_selected_hover {
            look.bg_selected_hover = c;
        }
        if let Some(c) = ring {
            look.ring = c;
        }
        if let Some(n) = ring_width {
            look.ring_width = n;
        }

        let (rh, ix, gap, indent, chev, rad, txt) = &sizes[q.size.index()];
        if let Some(n) = rh {
            look.row_height = *n;
        }
        if let Some(n) = ix {
            look.inset_x = *n;
        }
        if let Some(n) = gap {
            look.gap = *n;
        }
        if let Some(n) = indent {
            look.indent = *n;
        }
        if let Some(n) = chev {
            look.chevron_size = *n;
        }
        if let Some(n) = rad {
            look.radius = *n;
        }
        if let Some(t) = txt {
            look.text = t.clone();
        }
        look
    })
}

fn bake_keymap_editor(tokens: &Tokens) -> KeymapEditorLook {
    let mut look = KeymapEditorLook::default();
    if let Some(c) = tokens.color("tinto.keymap-editor.surface-app") {
        look.surface_app = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.surface-panel1") {
        look.surface_panel1 = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.surface-panel2") {
        look.surface_panel2 = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.surface-overlay") {
        look.surface_overlay = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.alternate-row") {
        look.alternate_row = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.scrim") {
        look.scrim = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.border") {
        look.border = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.border-muted") {
        look.border_muted = c;
    }
    if let Some(n) = tokens.number("tinto.keymap-editor.outline-width") {
        look.outline_width = n.max(1.0);
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.text") {
        look.text = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.text-muted") {
        look.text_muted = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.text-subtle") {
        look.text_subtle = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.text-danger") {
        look.text_danger = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.text-warning") {
        look.text_warning = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.neutral-bg") {
        look.neutral_bg = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.neutral-hover") {
        look.neutral_hover = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.primary-accent") {
        look.primary_accent = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.primary-translucent") {
        look.primary_translucent = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.danger-bg") {
        look.danger_bg = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.danger-translucent") {
        look.danger_translucent = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.warning-accent") {
        look.warning_accent = c;
    }
    if let Some(c) = tokens.color("tinto.keymap-editor.warning-translucent") {
        look.warning_translucent = c;
    }
    if let Some(n) = tokens.number("tinto.keymap-editor.gap1") {
        look.gap1 = n;
    }
    if let Some(n) = tokens.number("tinto.keymap-editor.gap2") {
        look.gap2 = n;
    }
    if let Some(n) = tokens.number("tinto.keymap-editor.gap3") {
        look.gap3 = n;
    }
    if let Some(n) = tokens.number("tinto.keymap-editor.inset1") {
        look.inset1 = n;
    }
    if let Some(n) = tokens.number("tinto.keymap-editor.inset2") {
        look.inset2 = n;
    }
    if let Some(n) = tokens.number("tinto.keymap-editor.inset3") {
        look.inset3 = n;
    }
    if let Some(n) = tokens.number("tinto.keymap-editor.inset4") {
        look.inset4 = n;
    }
    if let Some(n) = tokens.number("tinto.keymap-editor.inset6") {
        look.inset6 = n;
    }
    if let Some(n) = tokens.number("tinto.keymap-editor.control-height") {
        look.control_height = n.max(24.0);
    }
    if let Some(n) = tokens.number("tinto.keymap-editor.row-height") {
        look.row_height = n.max(28.0);
    }
    if let Some(n) = tokens.number("tinto.keymap-editor.radius-small") {
        look.radius_small = n;
    }
    if let Some(n) = tokens.number("tinto.keymap-editor.radius-small-inner") {
        look.radius_small_inner = n;
    }
    if let Some(n) = tokens.number("tinto.keymap-editor.radius-default") {
        look.radius_default = n;
    }
    if let Some(t) = tokens.typography("tinto.keymap-editor.text-small") {
        look.text_small = t.clone();
    }
    if let Some(t) = tokens.typography("tinto.keymap-editor.text-small-bold") {
        look.text_small_bold = t.clone();
    }
    if let Some(t) = tokens.typography("tinto.keymap-editor.text-small-code") {
        look.text_small_code = t.clone();
    }
    if let Some(t) = tokens.typography("tinto.keymap-editor.text-default-bold") {
        look.text_default_bold = t.clone();
    }
    if let Some(t) = tokens.typography("tinto.keymap-editor.text-default-code") {
        look.text_default_code = t.clone();
    }
    look
}

fn bake_slot(tokens: &Tokens) -> SlotLook {
    let mut look = SlotLook::default();
    if let Some(c) = tokens.color("tinto.slot.fill") {
        look.fill = c;
    }
    if let Some(c) = tokens.color("tinto.slot.border") {
        look.border = c;
    }
    if let Some(n) = tokens.number("tinto.slot.border-width") {
        look.border_width = n;
    }
    if let Some(n) = tokens.number("tinto.slot.radius") {
        look.radius = n;
    }
    if let Some(n) = tokens.number("tinto.slot.size") {
        look.size = n;
    }
    if let Some(n) = tokens.number("tinto.slot.inset") {
        look.inset = n;
    }
    if let Some(t) = tokens.typography("tinto.slot.text") {
        look.text = t.clone();
    }
    if let Some(c) = tokens.color("tinto.slot.label") {
        look.label = c;
    }
    look
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_theme_document_is_valid_hidden_and_resolves_light_and_dark() {
        let doc = default_theme_document();
        let diags = nsh_theme::check(doc);
        assert!(diags.is_empty(), "default theme diagnostics: {diags:#?}");
        assert!(doc.tokens.len() > 150, "expected full tinto.* token set");
        for (name, tok) in doc.tokens.iter() {
            assert!(name.starts_with("tinto."), "unexpected token `{name}`");
            assert!(tok.hidden, "module default token `{name}` must be hidden");
        }

        // Round-trip through JSON with zero diagnostics.
        let read = nsh_theme::read(default_theme_json());
        assert!(read.diagnostics.is_empty(), "{:#?}", read.diagnostics);

        let light = Tokens::resolve(
            Arc::new(doc.clone()),
            nsh_theme::Selection::new().with("colorMode", "light"),
            Vec::new(),
        )
        .0;
        let dark = Tokens::resolve(
            Arc::new(doc.clone()),
            nsh_theme::Selection::new().with("colorMode", "dark"),
            Vec::new(),
        )
        .0;

        let light_looks = CompiledTintoLooks::from_tokens(&light);
        let dark_looks = CompiledTintoLooks::from_tokens(&dark);
        let q = ButtonQuery {
            variant: ButtonVariant::Neutral,
            size: ComponentSize::Default,
            outlined: false,
            disabled: false,
        };
        assert_ne!(
            light_looks.button[q.index()].bg,
            dark_looks.button[q.index()].bg
        );
        assert_ne!(light_looks.dialog.surface, dark_looks.dialog.surface);
    }
}
