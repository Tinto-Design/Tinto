//! Pointer-following block drag preview ghost ([`BlockGhost`]) with list indent/outdent hint.

use nsh_core::element::overlay;
use nsh_core::prelude::*;

use crate::icons::EditorIcon;
use crate::parts::{BlockEditorContext, glyph, popup_card};

/// Props for [`BlockGhost`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct BlockGhostProps {}

/// Pointer-following `Overlay` shown while dragging a block via [`BlockHandle`](crate::parts::BlockHandle),
/// displaying a snippet of the dragged block and a `Drop to indent` / `Drop to outdent` indicator
/// for list items dragged past the horizontal threshold.
#[component]
pub fn BlockGhost(_props: BlockGhostProps) -> impl IntoElement {
    let Some(ctx) = use_context::<BlockEditorContext>() else {
        return view().into_element();
    };
    let ctrl = ctx.ctrl;
    let look = ctx.look;

    when(
        {
            let ctrl = ctrl.clone();
            move || ctrl.ghost.get().is_some()
        },
        move || {
            let ctrl_anchor = ctrl.clone();
            let ctrl_text = ctrl.clone();
            let ctrl_nest_vis = ctrl.clone();
            let ctrl_nest_dir = ctrl.clone();
            let ctrl_nest_label = ctrl.clone();

            overlay()
                .anchor_point(move || {
                    ctrl_anchor
                        .ghost
                        .get()
                        .map_or_else(|| point(px(0.0), px(0.0)), |g| point(px(g.x), px(g.y)))
                })
                .placement(Placement::Right)
                .align(Align::Start)
                .offset(px(14.0))
                .pointer_events(PointerEvents::None)
                .child(
                    popup_card(look)
                        .test_id("block-ghost")
                        .max_w(px(360.0))
                        .px(move || px(look.with(|l| l.inset3)))
                        .py(move || px(look.with(|l| l.inset2)))
                        .opacity(0.92_f32)
                        .child(
                            text(move || {
                                ctrl_text
                                    .ghost
                                    .get()
                                    .map(|g| {
                                        if g.text.is_empty() {
                                            "Block".to_owned()
                                        } else {
                                            g.text
                                        }
                                    })
                                    .unwrap_or_else(|| "Block".to_owned())
                            })
                            .typography(move || look.with(|l| l.text_regular.clone()))
                            .text_color(move || look.with(|l| l.text))
                            .number_of_lines(2u32),
                        )
                        .child(when(
                            move || ctrl_nest_vis.ghost.get().is_some_and(|g| g.nest != 0),
                            move || {
                                let ctrl_icon = ctrl_nest_dir.clone();
                                let ctrl_txt = ctrl_nest_label.clone();
                                view()
                                    .test_id("block-ghost-nest")
                                    .flex_row()
                                    .items_center()
                                    .gap(move || px(look.with(|l| l.gap2)))
                                    .mt(move || px(look.with(|l| l.gap2)))
                                    .child(
                                        when(
                                            move || {
                                                ctrl_icon.ghost.get().is_some_and(|g| g.nest > 0)
                                            },
                                            move || {
                                                glyph(EditorIcon::Indent, 14.0, move || {
                                                    look.with(|l| l.primary_accent)
                                                })
                                            },
                                        )
                                        .otherwise(
                                            move || {
                                                glyph(EditorIcon::Outdent, 14.0, move || {
                                                    look.with(|l| l.primary_accent)
                                                })
                                            },
                                        ),
                                    )
                                    .child(
                                        text(move || {
                                            if ctrl_txt.ghost.get().is_some_and(|g| g.nest > 0) {
                                                "Drop to indent"
                                            } else {
                                                "Drop to outdent"
                                            }
                                        })
                                        .typography(move || {
                                            look.with(|l| l.text_label_bold.clone())
                                        })
                                        .text_color(move || look.with(|l| l.primary_accent)),
                                    )
                            },
                        )),
                )
        },
    )
    .into_element()
}
