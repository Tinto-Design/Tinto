//! Menus: [`Menu`], [`ContextMenu`], [`MenuItem`], and [`MenuSeparator`], built on `nsh/base`'s
//! menu primitives.
//!
//! `nsh/base` owns the behavior: anchored popup positioning, viewport clamping and scrolling,
//! desktop right-click / touch long-press / keyboard Shift+F10 and accessibility triggers, roving
//! arrow-key and typeahead focus, focus restoration, Escape/outside dismissal, and checkable
//! accessibility roles. This module gives them Tinto's look from Tinto's theme roles only, so
//! light/dark modes, accents, density, and custom themes apply automatically.

use std::sync::Arc;

pub use nsh_base::OpenChangeReason;
use nsh_core::BoxShadow;
use nsh_core::element::Typography;
use nsh_core::keymap::Modifiers;
use nsh_core::prelude::*;

use crate::theme::{neutral, use_tinto_look};

/// The props of [`Menu`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct MenuProps {
    /// Open (controlled): the app owns the open state and updates it in `onOpenChange`.
    /// Without it the menu manages its own open state.
    pub open: Prop<Option<bool>>,
    /// Open initially while `open` is uncontrolled.
    #[prop(default)]
    pub default_open: Prop<bool>,
    /// Side of the trigger the popup appears on (default `"bottom"`).
    #[prop(default)]
    pub placement: Prop<Placement>,
    /// Alignment of the popup relative to the trigger (default `"start"`).
    #[prop(default = Align::Start)]
    pub align: Prop<Align>,
    /// Gap in points between the trigger and the popup (default `4`).
    #[prop(default = Points(4.0))]
    pub offset: Prop<Points>,
    /// Minimum margin in points kept from the viewport safe area edges (default `8`).
    #[prop(default = Points(8.0))]
    pub margin: Prop<Points>,
    /// Element that opens the menu when pressed.
    pub trigger: Prop<Option<Slot>>,
    /// Accessible name for the menu container when its trigger content is not enough.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Menu contents (`MenuItem`, `MenuSeparator`, and custom elements), created when opened.
    #[prop(lazy)]
    pub children: Prop<Children>,
}

/// The events of [`Menu`].
#[derive(Debug, Clone, PartialEq, Event)]
pub enum MenuEvent {
    /// The menu opened or closed, with the reason it changed.
    #[args(open, reason)]
    OpenChange(bool, OpenChangeReason),
    /// The menu is now shown.
    Open,
    /// The menu has closed.
    Close,
    /// The user dismissed the menu without choosing an item (Escape, outside press, or backdrop).
    Cancel,
}

/// A themed dropdown menu opened by pressing its `trigger`, built on `nsh/base`'s `Menu`.
///
/// Renders a floating popup styled with Tinto's surface, border, radius, spacing, and shadow roles
/// (or a bottom sheet over `surface-scrim` on compact touch screens).
#[component]
pub fn Menu(props: MenuProps, cx: Scope<MenuEvent>) -> impl IntoElement {
    let look = computed(PopupLook::of);

    let menu_el = nsh_base::menu()
        .open(props.open)
        .default_open(props.default_open)
        .placement(props.placement)
        .align(props.align)
        .offset(props.offset)
        .margin(props.margin)
        .popup_style(move |s| {
            let l = look.get();
            s.min_w(px(180.0))
                .py(px(l.inset_y))
                .rounded(px(l.radius))
                .bg(l.bg)
                .border(px(l.border_width))
                .border_color(l.border)
                .shadow(l.shadow.iter().copied())
                .transition_all()
                .duration(120.0_f32)
                .ease_out()
        })
        .popup_starting_style(|s| s.opacity(0.0_f32).translate_y(px(-4.0)))
        .popup_ending_style(|s| s.opacity(0.0_f32))
        .backdrop_style(move |s| s.bg(look.with(|l| l.scrim)))
        .on_open_change(move |e: &nsh_base::MenuEvent| {
            if let nsh_base::MenuEvent::OpenChange(open, reason) = *e {
                cx.emit(MenuEvent::OpenChange(open, reason));
            }
        })
        .on_open(move || cx.emit(MenuEvent::Open))
        .on_close(move || cx.emit(MenuEvent::Close))
        .on_cancel(move || cx.emit(MenuEvent::Cancel))
        .trigger(props.trigger.place(|t| t))
        .child(props.children);

    view()
        .optional_label(props.accessibility_label)
        .child(menu_el)
}

/// The props of [`ContextMenu`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct ContextMenuProps {
    /// Open (controlled): the app owns the open state and updates it in `onOpenChange`.
    /// Without it the context menu manages its own open state.
    pub open: Prop<Option<bool>>,
    /// Disables opening the context menu via secondary click, long press, or keyboard trigger.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Gap in points between the pointer location and the popup (default `0`).
    #[prop(default)]
    pub offset: Prop<Points>,
    /// Minimum margin in points kept from the viewport safe area edges (default `8`).
    #[prop(default = Points(8.0))]
    pub margin: Prop<Points>,
    /// Target element that opens the context menu on secondary click, touch hold, Shift+F10, or
    /// assistive-technology context menu action.
    pub trigger: Prop<Option<Slot>>,
    /// Menu contents (`MenuItem`, `MenuSeparator`, and custom elements), created when opened.
    #[prop(lazy)]
    pub children: Prop<Children>,
}

/// The events of [`ContextMenu`].
#[derive(Debug, Clone, PartialEq, Event)]
pub enum ContextMenuEvent {
    /// The context menu opened or closed, with the reason it changed.
    #[args(open, reason)]
    OpenChange(bool, OpenChangeReason),
    /// The context menu is now shown.
    Open,
    /// The context menu has closed.
    Close,
    /// The user dismissed the context menu without choosing an item.
    Cancel,
}

/// A themed context menu opened on secondary click, long press, or keyboard menu trigger, built on
/// `nsh/base`'s `ContextMenu`.
///
/// Shares the exact same Tinto popup surface styling as [`Menu`].
#[component]
pub fn ContextMenu(props: ContextMenuProps, cx: Scope<ContextMenuEvent>) -> impl IntoElement {
    let look = computed(PopupLook::of);

    nsh_base::context_menu()
        .open(props.open)
        .disabled(props.disabled)
        .offset(props.offset)
        .margin(props.margin)
        .popup_style(move |s| {
            let l = look.get();
            s.min_w(px(180.0))
                .py(px(l.inset_y))
                .rounded(px(l.radius))
                .bg(l.bg)
                .border(px(l.border_width))
                .border_color(l.border)
                .shadow(l.shadow.iter().copied())
                .transition_all()
                .duration(120.0_f32)
                .ease_out()
        })
        .popup_starting_style(|s| s.opacity(0.0_f32).translate_y(px(-4.0)))
        .popup_ending_style(|s| s.opacity(0.0_f32))
        .backdrop_style(move |s| s.bg(look.with(|l| l.scrim)))
        .on_open_change(move |e: &nsh_base::ContextMenuEvents| {
            if let nsh_base::ContextMenuEvents::OpenChange(open, reason) = *e {
                cx.emit(ContextMenuEvent::OpenChange(open, reason));
            }
        })
        .on_open(move || cx.emit(ContextMenuEvent::Open))
        .on_close(move || cx.emit(ContextMenuEvent::Close))
        .on_cancel(move || cx.emit(ContextMenuEvent::Cancel))
        .trigger(props.trigger.place(|t| t))
        .child(props.children)
}

/// Visual emphasis of a [`MenuItem`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PropEnum)]
pub enum MenuItemVariant {
    /// A standard menu action (the default).
    #[default]
    Default,
    /// A destructive action (such as deleting an item), styled with danger theme roles.
    Danger,
}

impl MenuItemVariant {
    /// Every menu item variant.
    pub const ALL: [MenuItemVariant; 2] = [MenuItemVariant::Default, MenuItemVariant::Danger];

    /// Its canonical name in TSX and `*.look.json`.
    pub const fn name(self) -> &'static str {
        match self {
            MenuItemVariant::Default => "default",
            MenuItemVariant::Danger => "danger",
        }
    }

    /// Zero-based index into flat lookup tables (`0..2`).
    pub const fn index(self) -> usize {
        match self {
            MenuItemVariant::Default => 0,
            MenuItemVariant::Danger => 1,
        }
    }

    /// Reconstructs a variant from its table index (`0..2`).
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => MenuItemVariant::Danger,
            _ => MenuItemVariant::Default,
        }
    }
}

/// The props of [`MenuItem`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct MenuItemProps {
    /// Primary text label shown in the row. When empty, `children` are rendered instead.
    #[prop(default)]
    pub label: Prop<SharedString>,
    /// Optional keyboard shortcut hint displayed at the trailing edge of the row.
    pub shortcut: Prop<Option<SharedString>>,
    /// Optional leading icon rendered at the row's adornment size in the item's text color.
    pub icon: Prop<Option<Slot>>,
    /// Visual emphasis: `"default"` or `"danger"`.
    #[prop(default)]
    pub variant: Prop<MenuItemVariant>,
    /// When `Some`, marks the item as checkable (`menuitemcheckbox`, or `role`) and shows a
    /// checkmark when `Some(true)`.
    pub checked: Prop<Option<bool>>,
    /// Disables the item so it cannot be chosen and renders with disabled theme roles.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Whether choosing this item closes the enclosing menu (default `true`).
    #[prop(default = true)]
    pub close_on_select: Prop<bool>,
    /// Optional accessibility role override (for example `"menuitemradio"`).
    pub role: Prop<Option<AccessibilityRole>>,
    /// Explicit accessible name read by screen readers when different from `label`.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Secondary accessible description read by screen readers.
    pub accessibility_description: Prop<Option<SharedString>>,
    /// Optional custom content rendered when `label` is empty.
    pub children: Prop<Children>,
}

/// The events of [`MenuItem`].
#[derive(Debug, Clone, PartialEq, Event)]
pub enum MenuItemEvent {
    /// The item was selected, carrying the keyboard modifiers active at selection time
    /// (such as `alt` for Alt+Click).
    #[args(modifiers)]
    Select(Modifiers),
}

/// One selectable action inside a [`Menu`] or [`ContextMenu`], built on `nsh/base`'s `MenuItem`.
///
/// Styled strictly through Tinto theme roles, supporting optional icons, right-aligned shortcut
/// labels, checkable state, disabled state, `danger` emphasis, and modifier forwarding on
/// `onSelect`.
#[component]
pub fn MenuItem(props: MenuItemProps, cx: Scope<MenuItemEvent>) -> impl IntoElement {
    let look = computed(move || MenuItemLook::of(props.variant.get(), props.disabled.get()));

    let check_mark = when(
        move || props.checked.get().is_some(),
        move || {
            view()
                .w(move || px(look.with(|l| l.adornment)))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .child(
                    text(move || {
                        if props.checked.get() == Some(true) {
                            "✓"
                        } else {
                            ""
                        }
                    })
                    .number_of_lines(1u32),
                )
        },
    );

    let leading_icon = when(
        move || props.icon.get().is_some(),
        move || {
            view()
                .size(move || px(look.with(|l| l.adornment)))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .child(props.icon.place(|s| s))
        },
    );

    let main_content = when(
        move || props.label.with(|l| !l.is_empty()),
        move || text(props.label).flex_1().number_of_lines(1u32),
    )
    .otherwise(move || view().flex_1().child(props.children));

    let trailing_shortcut = when(
        move || {
            props
                .shortcut
                .with(|s| s.as_ref().is_some_and(|v| !v.is_empty()))
        },
        move || {
            text(move || props.shortcut.get().unwrap_or_default())
                .flex_shrink_0()
                .number_of_lines(1u32)
                .typography(move || look.with(|l| l.shortcut_text.clone()))
                .text_color(move || look.with(|l| l.shortcut_fg))
                .group_hover(|s| s.text_color(move || look.with(|l| l.fg_hover)))
                .group_focus_within(|s| s.text_color(move || look.with(|l| l.fg_hover)))
                .group_active(|s| s.text_color(move || look.with(|l| l.fg_hover)))
        },
    );

    nsh_base::menu_item()
        .disabled(props.disabled)
        .checked(props.checked)
        .role(props.role)
        .close_on_select(props.close_on_select)
        .accessibility_label(props.accessibility_label)
        .accessibility_description(props.accessibility_description)
        .on_select(move |modifiers: &Modifiers| {
            if !props.disabled.get_untracked() {
                cx.emit(MenuItemEvent::Select(*modifiers));
            }
        })
        .group()
        .flex_row()
        .items_center()
        .h(move || px(look.with(|l| l.height)))
        .mx(move || px(look.with(|l| l.outer_inset)))
        .px(move || px(look.with(|l| l.inset_x)))
        .gap(move || px(look.with(|l| l.gap)))
        .rounded(move || px(look.with(|l| l.radius)))
        .bg(move || look.with(|l| l.bg))
        .text_color(move || look.with(|l| l.fg))
        .typography(move || look.with(|l| l.text.clone()))
        .transition_colors()
        .duration(100.0_f32)
        .ease_out()
        .hover(|s| {
            s.bg(move || look.with(|l| l.bg_hover))
                .text_color(move || look.with(|l| l.fg_hover))
        })
        .focus(|s| {
            s.bg(move || look.with(|l| l.bg_hover))
                .text_color(move || look.with(|l| l.fg_hover))
        })
        .active(|s| {
            s.bg(move || look.with(|l| l.bg_active))
                .text_color(move || look.with(|l| l.fg_hover))
        })
        .focus_visible(|s| {
            s.outline(move || px(look.with(|l| l.ring_width)))
                .outline_color(move || look.with(|l| l.ring))
        })
        .child(check_mark)
        .child(leading_icon)
        .child(main_content)
        .child(trailing_shortcut)
}

/// The props of [`MenuSeparator`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct MenuSeparatorProps {}

/// A horizontal divider separating groups of items in a [`Menu`] or [`ContextMenu`], built on
/// `nsh/base`'s `MenuSeparator`.
#[component]
pub fn MenuSeparator(_props: MenuSeparatorProps, cx: Scope<NoEvent>) -> impl IntoElement {
    let _ = cx;
    let look = computed(SeparatorLook::of);

    nsh_base::menu_separator()
        .h(move || px(look.with(|l| l.thickness)))
        .my(move || px(look.with(|l| l.margin_y)))
        .bg(move || look.with(|l| l.color))
}

/// Concrete visual values for a [`Menu`] / [`ContextMenu`] popup surface.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuPopupLook {
    pub bg: Hsla,
    pub border: Hsla,
    pub border_width: f32,
    pub radius: f32,
    pub inset_y: f32,
    pub scrim: Hsla,
    pub shadow: Arc<[BoxShadow]>,
}

/// Compatibility alias for [`MenuPopupLook`].
pub type PopupLook = MenuPopupLook;

impl Default for MenuPopupLook {
    fn default() -> Self {
        Self {
            bg: neutral::surface_panel1(),
            border: neutral::border_muted(),
            border_width: 1.0,
            radius: 6.0,
            inset_y: 4.0,
            scrim: neutral::scrim(),
            shadow: neutral::shadow_md(),
        }
    }
}

impl MenuPopupLook {
    /// Reads the active [`TintoLookProvider`](crate::theme::TintoLookProvider).
    pub fn of() -> Self {
        use_tinto_look().menu()
    }
}

/// Style query passed to [`TintoLookProvider::menu_item`](crate::theme::TintoLookProvider::menu_item).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct MenuItemQuery {
    pub variant: MenuItemVariant,
    pub disabled: bool,
}

impl MenuItemQuery {
    /// Total number of finite combinations (`2 variants * 2 disabled`).
    pub const COUNT: usize = 4;

    /// Flat `O(1)` lookup table index (`0..4`).
    pub const fn index(self) -> usize {
        self.variant.index() * 2 + self.disabled as usize
    }

    /// Reconstructs a query from its table index (`0..4`).
    pub const fn from_index(index: usize) -> Self {
        Self {
            variant: MenuItemVariant::from_index(index / 2),
            disabled: !index.is_multiple_of(2),
        }
    }
}

/// Concrete visual values for a [`MenuItem`].
#[derive(Debug, Clone, PartialEq)]
pub struct MenuItemLook {
    pub bg: Hsla,
    pub bg_hover: Hsla,
    pub bg_active: Hsla,
    pub fg: Hsla,
    pub fg_hover: Hsla,
    pub shortcut_fg: Hsla,
    pub ring: Hsla,
    pub ring_width: f32,
    pub height: f32,
    pub outer_inset: f32,
    pub inset_x: f32,
    pub gap: f32,
    pub radius: f32,
    pub adornment: f32,
    pub text: Typography,
    pub shortcut_text: Typography,
}

impl Default for MenuItemLook {
    fn default() -> Self {
        Self::neutral_default(MenuItemQuery::default())
    }
}

impl MenuItemLook {
    /// Sensible neutral default look for `query` when no workspace look provider is installed.
    pub fn neutral_default(query: MenuItemQuery) -> Self {
        let none = Hsla::default();
        let (fg, bg_hover, bg_active, fg_hover, shortcut_fg, ring) = match query.variant {
            MenuItemVariant::Default => (
                neutral::text(),
                neutral::primary_bg(),
                neutral::primary_bg_active(),
                neutral::primary_fg(),
                neutral::text_subtle(),
                neutral::focus_ring(),
            ),
            MenuItemVariant::Danger => (
                neutral::danger_text(),
                neutral::danger_bg(),
                neutral::danger_bg_active(),
                neutral::primary_fg(),
                neutral::danger_text(),
                neutral::focus_ring_danger(),
            ),
        };
        let mut look = Self {
            bg: none,
            bg_hover,
            bg_active,
            fg,
            fg_hover,
            shortcut_fg,
            ring,
            ring_width: 2.0,
            height: 28.0,
            outer_inset: 4.0,
            inset_x: 10.0,
            gap: 8.0,
            radius: 5.0,
            adornment: 14.0,
            text: neutral::typo(13.0, 18.0, 400.0),
            shortcut_text: neutral::typo(12.0, 16.0, 400.0),
        };
        if query.disabled {
            let disabled_fg = neutral::disabled_fg();
            look.bg = none;
            look.bg_hover = none;
            look.bg_active = none;
            look.fg = disabled_fg;
            look.fg_hover = disabled_fg;
            look.shortcut_fg = disabled_fg;
        }
        look
    }

    /// Reads the active [`TintoLookProvider`](crate::theme::TintoLookProvider) for these props.
    pub fn of(variant: MenuItemVariant, disabled: bool) -> Self {
        use_tinto_look().menu_item(MenuItemQuery { variant, disabled })
    }
}

/// Concrete visual values for a [`MenuSeparator`].
#[derive(Debug, Clone, PartialEq)]
pub struct MenuSeparatorLook {
    pub color: Hsla,
    pub thickness: f32,
    pub margin_y: f32,
}

/// Compatibility alias for [`MenuSeparatorLook`].
pub type SeparatorLook = MenuSeparatorLook;

impl Default for MenuSeparatorLook {
    fn default() -> Self {
        Self {
            color: neutral::border_muted(),
            thickness: 1.0,
            margin_y: 4.0,
        }
    }
}

impl MenuSeparatorLook {
    /// Reads the active [`TintoLookProvider`](crate::theme::TintoLookProvider).
    pub fn of() -> Self {
        use_tinto_look().menu_separator()
    }
}
