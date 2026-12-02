//! Component look providers, size presets, and machine-readable look schemas for
//! `tinto/components`.
//!
//! `tinto_components` defines only component props, typed `*Look` structs with sensible neutral
//! Rust `Default` implementations, a [`TintoLookProvider`] trait, and [`look_schemas`]. It embeds
//! no theme document and hardcodes no role names.
//!
//! Workspaces bind their own design tokens onto component looks by installing a
//! [`TintoLookProvider`] via [`nsh_core::element::provide_look_provider`] (or through
//! `tinto_services_theme`'s `*.look.json` runtime).

use std::sync::{Arc, LazyLock};

use nsh_core::color::{Hsla, rgb, rgba};
use nsh_core::element::{
    ComponentLookSchema, LookAxisSchema, LookFieldSchema, LookFieldType, Typography,
    use_look_provider,
};
use nsh_core::prelude::*;
use nsh_core::{BoxShadow, Color, LineHeight};

use crate::SPECIFIER;
use crate::button::{ButtonLook, ButtonQuery, ButtonVariant};
use crate::combobox::{ComboboxLook, ComboboxQuery};
use crate::dialog::DialogLook;
use crate::hover_card::HoverCardLook;
use crate::keymap_editor::KeymapEditorLook;
use crate::menu::{
    MenuItemLook, MenuItemQuery, MenuItemVariant, MenuPopupLook, MenuSeparatorLook,
};
use crate::segmented_control::{SegmentedControlLook, SegmentedControlQuery};
use crate::select::{SelectLook, SelectQuery};
use crate::slot::SlotLook;
use crate::tree::{TreeLook, TreeQuery};

/// A component's size preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PropEnum)]
pub enum ComponentSize {
    /// Dense toolbars, tables and inspectors.
    Small,
    /// Most forms and dialogs.
    #[default]
    Default,
    /// Touch layouts and prominent calls to action.
    Large,
}

impl ComponentSize {
    /// Every size, smallest first.
    pub const ALL: [ComponentSize; 3] = [
        ComponentSize::Small,
        ComponentSize::Default,
        ComponentSize::Large,
    ];

    /// Its canonical name in TSX and `*.look.json` (`"small"`, `"default"`, `"large"`).
    pub const fn name(self) -> &'static str {
        match self {
            ComponentSize::Small => "small",
            ComponentSize::Default => "default",
            ComponentSize::Large => "large",
        }
    }

    /// Zero-based index into flat lookup tables (`0..3`).
    pub const fn index(self) -> usize {
        match self {
            ComponentSize::Small => 0,
            ComponentSize::Default => 1,
            ComponentSize::Large => 2,
        }
    }

    /// Reconstructs a size from its table index (`0..3`, clamping out-of-range to `Default`).
    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => ComponentSize::Small,
            2 => ComponentSize::Large,
            _ => ComponentSize::Default,
        }
    }
}

/// Provider trait supplying typed `*Look` values for every styled component in `tinto/components`.
///
/// Every method defaults to the component's sensible neutral look so partial overrides only need
/// to implement the components they customize.
pub trait TintoLookProvider: Send + Sync + 'static {
    /// Look for a [`Button`](crate::button::Button) at `query`.
    fn button(&self, query: ButtonQuery) -> ButtonLook {
        ButtonLook::neutral_default(query)
    }

    /// Look for a [`Select`](crate::select::Select) at `query`.
    fn select(&self, query: SelectQuery) -> SelectLook {
        SelectLook::neutral_default(query)
    }

    /// Look for a [`Combobox`](crate::combobox::Combobox) at `query`.
    fn combobox(&self, query: ComboboxQuery) -> ComboboxLook {
        ComboboxLook::neutral_default(query)
    }

    /// Look for a [`Dialog`](crate::dialog::Dialog).
    fn dialog(&self) -> DialogLook {
        DialogLook::default()
    }

    /// Look for a [`HoverCard`](crate::hover_card::HoverCard).
    fn hover_card(&self) -> HoverCardLook {
        HoverCardLook::default()
    }

    /// Look for a [`Menu`](crate::menu::Menu) / [`ContextMenu`](crate::menu::ContextMenu) popup.
    fn menu(&self) -> MenuPopupLook {
        MenuPopupLook::default()
    }

    /// Look for a [`MenuItem`](crate::menu::MenuItem) at `query`.
    fn menu_item(&self, query: MenuItemQuery) -> MenuItemLook {
        MenuItemLook::neutral_default(query)
    }

    /// Look for a [`MenuSeparator`](crate::menu::MenuSeparator).
    fn menu_separator(&self) -> MenuSeparatorLook {
        MenuSeparatorLook::default()
    }

    /// Look for a [`SegmentedControl`](crate::segmented_control::SegmentedControl) at `query`.
    fn segmented_control(&self, query: SegmentedControlQuery) -> SegmentedControlLook {
        SegmentedControlLook::neutral_default(query)
    }

    /// Look for a [`Tree`](crate::tree::Tree) at `query`.
    fn tree(&self, query: TreeQuery) -> TreeLook {
        TreeLook::neutral_default(query)
    }

    /// Look for a [`KeymapEditor`](crate::keymap_editor::KeymapEditor).
    fn keymap_editor(&self) -> KeymapEditorLook {
        KeymapEditorLook::default()
    }

    /// Look for a design-mode empty [`Slot`](crate::slot::Slot).
    fn slot(&self) -> SlotLook {
        SlotLook::default()
    }
}

/// Default provider returning clean, legible neutral looks for all `tinto/components` components.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultTintoLookProvider;

impl TintoLookProvider for DefaultTintoLookProvider {}

static DEFAULT_PROVIDER: LazyLock<Arc<dyn TintoLookProvider>> =
    LazyLock::new(|| Arc::new(DefaultTintoLookProvider));

/// Reads the active [`TintoLookProvider`] from NSH's reactive look provider chain
/// (`use_look_provider::<dyn TintoLookProvider>()`), falling back to [`DefaultTintoLookProvider`].
pub fn use_tinto_look() -> Arc<dyn TintoLookProvider> {
    use_look_provider::<dyn TintoLookProvider>().unwrap_or_else(|| Arc::clone(&DEFAULT_PROVIDER))
}

/// Alias for [`use_tinto_look`].
pub fn use_tinto_look_provider() -> Arc<dyn TintoLookProvider> {
    use_tinto_look()
}

// ---------------------------------------------------------------------------
// Shared neutral palette & typography helpers for `*Look::default()` impls

pub(crate) mod neutral {
    use super::*;

    pub(crate) fn surface_app() -> Hsla {
        rgb(0x14171d).into()
    }
    pub(crate) fn surface_panel1() -> Hsla {
        rgb(0x1c2028).into()
    }
    pub(crate) fn surface_panel2() -> Hsla {
        rgb(0x242934).into()
    }
    pub(crate) fn surface_overlay() -> Hsla {
        rgb(0x222731).into()
    }
    pub(crate) fn alternate_row() -> Hsla {
        rgba(0xffffff08).into()
    }
    pub(crate) fn scrim() -> Hsla {
        rgba(0x00000080).into()
    }
    pub(crate) fn border() -> Hsla {
        rgb(0x3a4150).into()
    }
    pub(crate) fn border_muted() -> Hsla {
        rgb(0x2d3340).into()
    }
    pub(crate) fn text() -> Hsla {
        rgb(0xf3f4f6).into()
    }
    pub(crate) fn text_muted() -> Hsla {
        rgb(0xa3acb9).into()
    }
    pub(crate) fn text_subtle() -> Hsla {
        rgb(0x7c8594).into()
    }
    pub(crate) fn link() -> Hsla {
        rgb(0x60a5fa).into()
    }
    pub(crate) fn link_hover() -> Hsla {
        rgb(0x93c5fd).into()
    }
    pub(crate) fn neutral_bg() -> Hsla {
        rgb(0x2b313d).into()
    }
    pub(crate) fn neutral_bg_hover() -> Hsla {
        rgb(0x363e4d).into()
    }
    pub(crate) fn neutral_bg_active() -> Hsla {
        rgb(0x222732).into()
    }
    pub(crate) fn neutral_bg_strong() -> Hsla {
        rgb(0x232833).into()
    }
    pub(crate) fn primary_bg() -> Hsla {
        rgb(0x2563eb).into()
    }
    pub(crate) fn primary_bg_hover() -> Hsla {
        rgb(0x1d4ed8).into()
    }
    pub(crate) fn primary_bg_active() -> Hsla {
        rgb(0x1e40af).into()
    }
    pub(crate) fn primary_fg() -> Hsla {
        rgb(0xffffff).into()
    }
    pub(crate) fn primary_accent() -> Hsla {
        rgb(0x3b82f6).into()
    }
    pub(crate) fn primary_translucent() -> Hsla {
        rgba(0x3b82f62e).into()
    }
    pub(crate) fn primary_selected() -> Hsla {
        rgba(0x3b82f638).into()
    }
    pub(crate) fn primary_selected_hover() -> Hsla {
        rgba(0x3b82f64d).into()
    }
    pub(crate) fn danger_bg() -> Hsla {
        rgb(0xdc2626).into()
    }
    pub(crate) fn danger_bg_hover() -> Hsla {
        rgb(0xb91c1c).into()
    }
    pub(crate) fn danger_bg_active() -> Hsla {
        rgb(0x991b1b).into()
    }
    pub(crate) fn danger_text() -> Hsla {
        rgb(0xf87171).into()
    }
    pub(crate) fn danger_translucent() -> Hsla {
        rgba(0xef444429).into()
    }
    pub(crate) fn success_bg() -> Hsla {
        rgb(0x16a34a).into()
    }
    pub(crate) fn success_bg_hover() -> Hsla {
        rgb(0x15803d).into()
    }
    pub(crate) fn success_bg_active() -> Hsla {
        rgb(0x166534).into()
    }
    pub(crate) fn warning_accent() -> Hsla {
        rgb(0xf59e0b).into()
    }
    pub(crate) fn warning_text() -> Hsla {
        rgb(0xfbbf24).into()
    }
    pub(crate) fn warning_translucent() -> Hsla {
        rgba(0xf59e0b29).into()
    }
    pub(crate) fn disabled_bg() -> Hsla {
        rgb(0x232730).into()
    }
    pub(crate) fn disabled_fg() -> Hsla {
        rgb(0x6b7280).into()
    }
    pub(crate) fn disabled_border() -> Hsla {
        rgb(0x2d323d).into()
    }
    pub(crate) fn focus_ring() -> Hsla {
        rgb(0x3b82f6).into()
    }
    pub(crate) fn focus_ring_danger() -> Hsla {
        rgb(0xef4444).into()
    }
    pub(crate) fn focus_ring_success() -> Hsla {
        rgb(0x22c55e).into()
    }

    pub(crate) fn typo(size: f32, line_height: f32, weight: f32) -> Typography {
        Typography::new(px(size))
            .with_line_height(LineHeight::Points(px(line_height)))
            .with_font_weight(weight)
    }

    pub(crate) fn shadow_md() -> Arc<[BoxShadow]> {
        Arc::from([BoxShadow {
            offset_x: px(0.0),
            offset_y: px(4.0),
            blur: px(12.0),
            spread: px(0.0),
            color: Color::rgba(0, 0, 0, 72),
            inset: false,
        }])
    }

    pub(crate) fn shadow_lg() -> Arc<[BoxShadow]> {
        Arc::from([BoxShadow {
            offset_x: px(0.0),
            offset_y: px(10.0),
            blur: px(24.0),
            spread: px(0.0),
            color: Color::rgba(0, 0, 0, 96),
            inset: false,
        }])
    }
}

// ---------------------------------------------------------------------------
// Machine-readable look schemas (`tinto/components`)

fn size_axis() -> LookAxisSchema {
    LookAxisSchema::new("size", ComponentSize::ALL.iter().map(|s| s.name()))
}

fn bool_axis(name: &str) -> LookAxisSchema {
    LookAxisSchema::new(name, ["false", "true"])
}

fn field(name: &str, field_type: LookFieldType) -> LookFieldSchema {
    LookFieldSchema::new(name, field_type)
}

/// Machine-readable look schemas for all styled components in `tinto/components`.
pub fn look_schemas() -> Vec<ComponentLookSchema> {
    use LookFieldType::*;

    vec![
        ComponentLookSchema::new(
            SPECIFIER,
            "Button",
            vec![
                LookAxisSchema::new("variant", ButtonVariant::ALL.iter().map(|v| v.name())),
                size_axis(),
                bool_axis("outlined"),
                bool_axis("disabled"),
            ],
            vec![
                field("bg", Color),
                field("bgHover", Color),
                field("bgActive", Color),
                field("fg", Color),
                field("fgHover", Color),
                field("border", Color),
                field("borderWidth", Number),
                field("ring", Color),
                field("ringWidth", Number),
                field("height", Number),
                field("inset", Number),
                field("gap", Number),
                field("radius", Number),
                field("adornment", Number),
                field("text", Typography),
            ],
        ),
        ComponentLookSchema::new(
            SPECIFIER,
            "Select",
            vec![size_axis(), bool_axis("disabled")],
            vec![
                field("bg", Color),
                field("bgHover", Color),
                field("border", Color),
                field("popupBg", Color),
                field("popupBorder", Color),
                field("fg", Color),
                field("fgMuted", Color),
                field("fgDisabled", Color),
                field("borderWidth", Number),
                field("ring", Color),
                field("ringWidth", Number),
                field("height", Number),
                field("inset", Number),
                field("itemPy", Number),
                field("gap", Number),
                field("radius", Number),
                field("innerRadius", Number),
                field("text", Typography),
                field("textGroup", Typography),
            ],
        ),
        ComponentLookSchema::new(
            SPECIFIER,
            "Combobox",
            vec![size_axis(), bool_axis("disabled")],
            vec![
                field("bg", Color),
                field("border", Color),
                field("popupBg", Color),
                field("popupBorder", Color),
                field("fg", Color),
                field("fgMuted", Color),
                field("fgDisabled", Color),
                field("borderWidth", Number),
                field("ring", Color),
                field("ringWidth", Number),
                field("height", Number),
                field("inset", Number),
                field("itemPy", Number),
                field("gap", Number),
                field("radius", Number),
                field("innerRadius", Number),
                field("text", Typography),
                field("textGroup", Typography),
            ],
        ),
        ComponentLookSchema::new(
            SPECIFIER,
            "Dialog",
            Vec::new(),
            vec![
                field("scrim", Color),
                field("surface", Color),
                field("border", Color),
                field("borderWidth", Number),
                field("radius", Number),
                field("inset", Number),
                field("headerGap", Number),
                field("bodyGap", Number),
                field("footerGap", Number),
                field("text", Color),
                field("textMuted", Color),
                field("titleText", Typography),
                field("descriptionText", Typography),
                field("shadow", Shadow),
            ],
        ),
        ComponentLookSchema::new(
            SPECIFIER,
            "HoverCard",
            Vec::new(),
            vec![
                field("bg", Color),
                field("border", Color),
                field("borderWidth", Number),
                field("radius", Number),
                field("inset", Number),
                field("shadow", Shadow),
            ],
        ),
        ComponentLookSchema::new(
            SPECIFIER,
            "Menu",
            Vec::new(),
            vec![
                field("bg", Color),
                field("border", Color),
                field("borderWidth", Number),
                field("radius", Number),
                field("insetY", Number),
                field("scrim", Color),
                field("shadow", Shadow),
            ],
        ),
        ComponentLookSchema::new(
            SPECIFIER,
            "MenuItem",
            vec![
                LookAxisSchema::new("variant", MenuItemVariant::ALL.iter().map(|v| v.name())),
                bool_axis("disabled"),
            ],
            vec![
                field("bg", Color),
                field("bgHover", Color),
                field("bgActive", Color),
                field("fg", Color),
                field("fgHover", Color),
                field("shortcutFg", Color),
                field("ring", Color),
                field("ringWidth", Number),
                field("height", Number),
                field("outerInset", Number),
                field("insetX", Number),
                field("gap", Number),
                field("radius", Number),
                field("adornment", Number),
                field("text", Typography),
                field("shortcutText", Typography),
            ],
        ),
        ComponentLookSchema::new(
            SPECIFIER,
            "MenuSeparator",
            Vec::new(),
            vec![
                field("color", Color),
                field("thickness", Number),
                field("marginY", Number),
            ],
        ),
        ComponentLookSchema::new(
            SPECIFIER,
            "SegmentedControl",
            vec![size_axis(), bool_axis("disabled")],
            vec![
                field("trackBg", Color),
                field("trackBorder", Color),
                field("indicatorBg", Color),
                field("indicatorBorder", Color),
                field("fg", Color),
                field("fgSelected", Color),
                field("fgMuted", Color),
                field("fgDisabled", Color),
                field("borderWidth", Number),
                field("ring", Color),
                field("ringWidth", Number),
                field("height", Number),
                field("innerHeight", Number),
                field("innerInset", Number),
                field("inset", Number),
                field("contentGap", Number),
                field("itemGap", Number),
                field("radius", Number),
                field("innerRadius", Number),
                field("text", Typography),
                field("textSelected", Typography),
            ],
        ),
        ComponentLookSchema::new(
            SPECIFIER,
            "Tree",
            vec![size_axis()],
            vec![
                field("fg", Color),
                field("fgMuted", Color),
                field("fgDisabled", Color),
                field("bgHover", Color),
                field("bgSelected", Color),
                field("bgSelectedHover", Color),
                field("ring", Color),
                field("ringWidth", Number),
                field("rowHeight", Number),
                field("insetX", Number),
                field("gap", Number),
                field("indent", Number),
                field("chevronSize", Number),
                field("radius", Number),
                field("text", Typography),
            ],
        ),
        ComponentLookSchema::new(
            SPECIFIER,
            "KeymapEditor",
            Vec::new(),
            vec![
                field("surfaceApp", Color),
                field("surfacePanel1", Color),
                field("surfacePanel2", Color),
                field("surfaceOverlay", Color),
                field("alternateRow", Color),
                field("scrim", Color),
                field("border", Color),
                field("borderMuted", Color),
                field("outlineWidth", Number),
                field("text", Color),
                field("textMuted", Color),
                field("textSubtle", Color),
                field("textDanger", Color),
                field("textWarning", Color),
                field("neutralBg", Color),
                field("neutralHover", Color),
                field("primaryAccent", Color),
                field("primaryTranslucent", Color),
                field("dangerBg", Color),
                field("dangerTranslucent", Color),
                field("warningAccent", Color),
                field("warningTranslucent", Color),
                field("gap1", Number),
                field("gap2", Number),
                field("gap3", Number),
                field("inset1", Number),
                field("inset2", Number),
                field("inset3", Number),
                field("inset4", Number),
                field("inset6", Number),
                field("controlHeight", Number),
                field("rowHeight", Number),
                field("radiusSmall", Number),
                field("radiusSmallInner", Number),
                field("radiusDefault", Number),
                field("textSmall", Typography),
                field("textSmallBold", Typography),
                field("textSmallCode", Typography),
                field("textDefaultBold", Typography),
                field("textDefaultCode", Typography),
            ],
        ),
        ComponentLookSchema::new(
            SPECIFIER,
            "Slot",
            Vec::new(),
            vec![
                field("fill", Color),
                field("border", Color),
                field("borderWidth", Number),
                field("radius", Number),
                field("size", Number),
                field("inset", Number),
                field("text", Typography),
                field("label", Color),
            ],
        ),
    ]
}
