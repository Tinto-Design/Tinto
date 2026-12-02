//! Modular native Rust UI `#[component]` parts of [`BlockEditor`](crate::block_editor::BlockEditor).
//!
//! Every part reads shared reactive state via [`BlockEditorContext`] (`use_context`), styles itself
//! strictly through [`BlockEditorLook`] (via [`BlockEditorLookProvider`](crate::theme::BlockEditorLookProvider)), and renders icons via
//! [`tinto_components::icon::icon`] with [`EditorIcon`] Phosphor glyphs.

pub mod block_ghost;
pub mod block_handle;
pub mod block_menu;
pub mod column_chrome;
pub mod format_bar;
pub mod link_bubble;
pub mod mention_menu;
pub mod slash_menu;
pub mod touch_bar;

use nsh_core::prelude::*;
use tinto_components::icon::{IconSize, icon};

pub use self::block_ghost::{BlockGhost, BlockGhostProps, block_ghost};
pub use self::block_handle::{
    BlockHandle, BlockHandleProps, ToggleChevrons, ToggleChevronsProps, block_handle,
    toggle_chevrons,
};
pub use self::block_menu::{BlockMenu, BlockMenuProps, block_menu};
pub use self::column_chrome::{
    ColumnChrome, ColumnChromeProps, ColumnMenu, ColumnMenuProps, column_chrome, column_menu,
};
pub use self::format_bar::{FormatBar, FormatBarProps, format_bar};
pub use self::link_bubble::{LinkBubble, LinkBubbleProps, link_bubble};
pub use self::mention_menu::{MentionMenu, MentionMenuProps, mention_menu};
pub use self::slash_menu::{
    BlockSample, BlockSampleProps, IconTile, IconTileProps, SlashMenu, SlashMenuProps,
    block_sample, icon_tile, slash_menu,
};
pub use self::touch_bar::{TouchActionBar, TouchActionBarProps, touch_action_bar};
use crate::controller::BlockEditorController;
use crate::icons::EditorIcon;
use crate::theme::BlockEditorLook;

/// Shared reactive context provided by [`BlockEditor`](crate::block_editor::BlockEditor) to all
/// modular UI parts under [`crate::parts`].
#[derive(Clone)]
pub struct BlockEditorContext {
    /// Central reactive controller owning the `EditorSession` and editing commands.
    pub ctrl: BlockEditorController,
    /// Reactive snapshot of Tinto semantic theme roles.
    pub look: Memo<BlockEditorLook>,
    /// Whether the editor is currently editable.
    pub editable: Signal<bool>,
}

/// Renders one Phosphor [`EditorIcon`] via Tinto's [`icon`] primitive at `size_pt` points.
pub(crate) fn glyph(
    editor_icon: EditorIcon,
    size_pt: f32,
    tint: impl Fn() -> Hsla + 'static,
) -> impl IntoElement {
    view()
        .text_color(tint)
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .child(
            icon()
                .icon(editor_icon.shared_uri())
                .size(IconSize::Custom)
                .custom_size(Some(size_pt)),
        )
}

/// Styles a floating popup surface (`SlashMenu`, `MentionMenu`, `FormatBar`, `LinkBubble`,
/// `BlockMenu`, `ColumnMenu`, `BlockGhost`) using Tinto overlay/border/radius/shadow roles.
pub(crate) fn popup_card(look: Memo<BlockEditorLook>) -> View {
    let shadow: Vec<_> = look.with_untracked(|l| l.shadow_popup.to_vec());
    view()
        .bg(move || look.with(|l| l.surface_overlay))
        .border(move || px(look.with(|l| l.border_width_outline)))
        .border_color(move || look.with(|l| l.border_muted))
        .rounded(move || px(look.with(|l| l.radius_popup)))
        .shadow(shadow)
}

/// Compact square icon button used in floating bars (`FormatBar`, `LinkBubble`, `BlockHandle`).
pub(crate) fn bar_icon_button(
    editor_icon: EditorIcon,
    a11y_label: &'static str,
    active: impl Fn() -> bool + 'static,
    look: Memo<BlockEditorLook>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let active = computed(active);
    nsh_base::button()
        .accessibility_label(a11y_label)
        .on_press(on_press)
        .size(px(30.0))
        .rounded(move || px(look.with(|l| l.radius_small)))
        .items_center()
        .justify_center()
        .bg(move || {
            if active.get() {
                look.with(|l| l.neutral_bg_selected)
            } else {
                Hsla::default()
            }
        })
        .hover(move |s| s.bg(move || look.with(|l| l.neutral_bg_hover)))
        .active(move |s| s.bg(move || look.with(|l| l.neutral_bg_active)))
        .focus_visible(move |s| {
            s.outline(move || px(look.with(|l| l.border_width_focus_ring)))
                .outline_color(move || look.with(|l| l.focus_ring))
        })
        .child(glyph(editor_icon, 16.0, move || {
            if active.get() {
                look.with(|l| l.text)
            } else {
                look.with(|l| l.text_muted)
            }
        }))
}

/// Vertical hairline rule between groups inside a floating horizontal bar.
pub(crate) fn bar_rule(look: Memo<BlockEditorLook>) -> impl IntoElement {
    view()
        .w(move || px(look.with(|l| l.border_width_separator)))
        .h(px(16.0))
        .mx(move || px(look.with(|l| l.gap1)))
        .bg(move || look.with(|l| l.border_muted))
}

/// Horizontal hairline separator inside a vertical popup menu.
pub(crate) fn menu_separator(look: Memo<BlockEditorLook>) -> impl IntoElement {
    view()
        .h(move || px(look.with(|l| l.border_width_separator)))
        .my(move || px(look.with(|l| l.inset1)))
        .bg(move || look.with(|l| l.border_muted))
}

/// One interactive action row inside `BlockMenu` or `ColumnMenu`.
pub(crate) fn menu_action_row(
    editor_icon: EditorIcon,
    label_text: &'static str,
    danger: bool,
    disabled: bool,
    look: Memo<BlockEditorLook>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    nsh_base::button()
        .disabled(disabled)
        .role(AccessibilityRole::Menuitem)
        .accessibility_label(label_text)
        .on_press(move || {
            if !disabled {
                on_press();
            }
        })
        .flex_row()
        .items_center()
        .gap(move || px(look.with(|l| l.gap3)))
        .px(move || px(look.with(|l| l.inset2)))
        .py(move || px(look.with(|l| l.inset1)))
        .min_h(move || px(look.with(|l| l.control_height_sm)))
        .rounded(move || px(look.with(|l| l.radius_small)))
        .opacity(if disabled { 0.45_f32 } else { 1.0_f32 })
        .hover(move |s| {
            s.bg(move || {
                if disabled {
                    Hsla::default()
                } else if danger {
                    look.with(|l| l.danger_bg_translucent)
                } else {
                    look.with(|l| l.neutral_bg_hover)
                }
            })
        })
        .active(move |s| {
            s.bg(move || {
                if disabled {
                    Hsla::default()
                } else if danger {
                    look.with(|l| l.danger_bg_translucent)
                } else {
                    look.with(|l| l.neutral_bg_active)
                }
            })
        })
        .focus_visible(move |s| {
            s.outline(move || px(look.with(|l| l.border_width_focus_ring)))
                .outline_color(move || look.with(|l| l.focus_ring))
        })
        .child(glyph(editor_icon, 16.0, move || {
            if danger {
                look.with(|l| l.text_danger)
            } else {
                look.with(|l| l.text_muted)
            }
        }))
        .child(
            text(label_text)
                .typography(move || look.with(|l| l.text_regular.clone()))
                .text_color(move || {
                    if danger {
                        look.with(|l| l.text_danger)
                    } else {
                        look.with(|l| l.text)
                    }
                })
                .number_of_lines(1u32),
        )
}
