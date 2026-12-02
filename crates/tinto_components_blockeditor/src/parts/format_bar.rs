//! Floating selection formatting toolbar ([`FormatBar`]) with responsive block toggles, inline
//! marks, link trigger, and Tinto semantic text-color picker.

use nsh_core::element::window;
use nsh_core::prelude::*;

use crate::icons::EditorIcon;
use crate::parts::{BlockEditorContext, bar_icon_button, bar_rule, popup_card};
use crate::schema::blocks::{BAR_BLOCKS, MarkKind, TextColorKind, block_descriptor};
use crate::theme::BlockEditorLook;

const ROOMY_VIEWPORT_WIDTH: f32 = 640.0;

fn semantic_swatch_color(kind: TextColorKind, look: &BlockEditorLook) -> Hsla {
    match kind {
        TextColorKind::Muted => look.text_muted,
        TextColorKind::Danger => look.text_danger,
        TextColorKind::Warning => look.text_warning,
        TextColorKind::Success => look.text_success,
        TextColorKind::Info => look.text_info,
        TextColorKind::Primary => look.primary_accent,
    }
}

/// Props for [`FormatBar`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct FormatBarProps {}

/// Floating text selection toolbar rendered inside the editor's bubble menu.
///
/// On roomy viewports (`>= 640pt`), shows compact block-type toggles beside inline marks (`Bold`,
/// `Italic`, `Underline`, `Strike`, `Code`, `Highlight`), `Link`, and a Tinto semantic text color
/// picker mode.
#[component]
pub fn FormatBar(_props: FormatBarProps) -> impl IntoElement {
    let Some(ctx) = use_context::<BlockEditorContext>() else {
        return view().into_element();
    };
    let ctrl = ctx.ctrl;
    let look = ctx.look;

    let roomy = computed(|| window().width.0 >= ROOMY_VIEWPORT_WIDTH);

    let main_buttons = {
        let ctrl = ctrl.clone();
        move || {
            let mut row = view().flex_row().items_center().gap(px(1.0));

            let ctrl_blocks = ctrl.clone();
            row = row.child(when(
                move || roomy.get(),
                move || {
                    let mut group = view().flex_row().items_center().gap(px(1.0));
                    for &kind in BAR_BLOCKS {
                        let desc = block_descriptor(kind);
                        let ctrl_active = ctrl_blocks.clone();
                        let ctrl_press = ctrl_blocks.clone();
                        group = group.child(bar_icon_button(
                            desc.icon,
                            desc.title,
                            move || ctrl_active.is_block_active(kind),
                            look,
                            move || {
                                ctrl_press.toggle_bar_block(kind);
                            },
                        ));
                    }
                    group.child(bar_rule(look))
                },
            ));

            for mark in MarkKind::ALL {
                let ctrl_active = ctrl.clone();
                let ctrl_press = ctrl.clone();
                row = row.child(bar_icon_button(
                    mark.icon(),
                    mark.label(),
                    move || ctrl_active.is_mark_active(mark),
                    look,
                    move || {
                        ctrl_press.toggle_mark(mark);
                    },
                ));
            }

            let ctrl_link = ctrl.clone();
            let ctrl_link_active = ctrl.clone();
            row = row.child(bar_icon_button(
                EditorIcon::Link,
                "Link",
                move || ctrl_link_active.is_active("link", None),
                look,
                move || ctrl_link.edit_link(),
            ));

            let ctrl_color = ctrl.clone();
            row = row.child(bar_icon_button(
                EditorIcon::TextColor,
                "Text color",
                move || ctrl_color.coloring.get(),
                look,
                move || ctrl.coloring.set(true),
            ));

            row
        }
    };

    let color_picker = {
        let ctrl = ctrl.clone();
        move || {
            let ctrl_back = ctrl.clone();
            let mut row = view()
                .flex_row()
                .items_center()
                .gap(px(1.0))
                .child(bar_icon_button(
                    EditorIcon::ChevronLeft,
                    "Back",
                    || false,
                    look,
                    move || ctrl_back.coloring.set(false),
                ))
                .child(bar_rule(look));

            for color_kind in TextColorKind::ALL {
                let ctrl_set = ctrl.clone();
                row = row.child(
                    nsh_base::button()
                        .accessibility_label(color_kind.label())
                        .on_press(move || {
                            ctrl_set.set_text_color(color_kind);
                        })
                        .size(px(30.0))
                        .rounded(move || px(look.with(|l| l.radius_small)))
                        .items_center()
                        .justify_center()
                        .hover(move |s| s.bg(move || look.with(|l| l.neutral_bg_hover)))
                        .active(move |s| s.bg(move || look.with(|l| l.neutral_bg_active)))
                        .focus_visible(move |s| {
                            s.outline(move || px(look.with(|l| l.border_width_focus_ring)))
                                .outline_color(move || look.with(|l| l.focus_ring))
                        })
                        .child(
                            text("A")
                                .typography(move || look.with(|l| l.text_title_bold.clone()))
                                .text_color(move || {
                                    look.with(|l| semantic_swatch_color(color_kind, l))
                                }),
                        ),
                );
            }

            let ctrl_unset = ctrl.clone();
            row.child(
                nsh_base::button()
                    .accessibility_label("Default color")
                    .on_press(move || {
                        ctrl_unset.unset_text_color();
                    })
                    .h(px(30.0))
                    .px(move || px(look.with(|l| l.inset2)))
                    .rounded(move || px(look.with(|l| l.radius_small)))
                    .items_center()
                    .justify_center()
                    .hover(move |s| s.bg(move || look.with(|l| l.neutral_bg_hover)))
                    .active(move |s| s.bg(move || look.with(|l| l.neutral_bg_active)))
                    .focus_visible(move |s| {
                        s.outline(move || px(look.with(|l| l.border_width_focus_ring)))
                            .outline_color(move || look.with(|l| l.focus_ring))
                    })
                    .child(
                        text("Default")
                            .typography(move || look.with(|l| l.text_small.clone()))
                            .text_color(move || look.with(|l| l.text_muted)),
                    ),
            )
        }
    };

    popup_card(look)
        .test_id("format-bar")
        .role(AccessibilityRole::Toolbar)
        .label("Format")
        .flex_row()
        .items_center()
        .p(px(3.0))
        .gap(px(1.0))
        .child(when(move || ctrl.coloring.get(), color_picker).otherwise(main_buttons))
        .into_element()
}
