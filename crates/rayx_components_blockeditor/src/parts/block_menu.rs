//! Anchored block context menu ([`BlockMenu`]): `TURN INTO`, `Move up`, `Move down`, `Duplicate`,
//! and destructive `Delete`.

use nsh_core::element::overlay;
use nsh_core::prelude::*;

use crate::icons::EditorIcon;
use crate::parts::{BlockEditorContext, menu_action_row, menu_separator, popup_card};
use crate::schema::blocks::{TURN_INTO_BLOCKS, block_descriptor};

const BLOCK_MENU_WIDTH: f32 = 220.0;

/// Props for [`BlockMenu`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct BlockMenuProps {}

/// Overlay menu anchored to the clicked block handle grip, offering `TURN INTO` block conversions
/// and block-level move/duplicate/delete actions.
#[component]
pub fn BlockMenu(_props: BlockMenuProps) -> impl IntoElement {
    let Some(ctx) = use_context::<BlockEditorContext>() else {
        return view().into_element();
    };
    let ctrl = ctx.ctrl;
    let look = ctx.look;

    when(
        {
            let ctrl = ctrl.clone();
            move || ctrl.block_menu.get().is_some()
        },
        move || {
            let ctrl_anchor = ctrl.clone();
            let ctrl_outside = ctrl.clone();
            let ctrl_cancel = ctrl.clone();

            let mut menu_box = popup_card(look)
                .test_id("block-menu")
                .role(AccessibilityRole::Menu)
                .label("Block")
                .w(px(BLOCK_MENU_WIDTH))
                .p(move || px(look.with(|l| l.inset1)))
                .child(
                    text("TURN INTO")
                        .px(move || px(look.with(|l| l.inset2)))
                        .py(move || px(look.with(|l| l.inset1)))
                        .typography(move || look.with(|l| l.text_label_bold.clone()))
                        .text_color(move || look.with(|l| l.text_muted)),
                );

            for &kind in TURN_INTO_BLOCKS {
                let desc = block_descriptor(kind);
                let ctrl_turn = ctrl.clone();
                menu_box = menu_box.child(menu_action_row(
                    desc.icon,
                    desc.title,
                    false,
                    false,
                    look,
                    move || {
                        if let Some(target) = ctrl_turn.block_menu.get_untracked() {
                            ctrl_turn.turn_into(target.start, kind);
                        }
                    },
                ));
            }

            let ctrl_up = ctrl.clone();
            let ctrl_down = ctrl.clone();
            let ctrl_dup = ctrl.clone();
            let ctrl_del = ctrl.clone();

            menu_box = menu_box
                .child(menu_separator(look))
                .child(menu_action_row(
                    EditorIcon::MoveUp,
                    "Move up",
                    false,
                    false,
                    look,
                    move || {
                        if let Some(target) = ctrl_up.block_menu.get_untracked() {
                            ctrl_up.move_block(target.start, -1);
                        }
                    },
                ))
                .child(menu_action_row(
                    EditorIcon::MoveDown,
                    "Move down",
                    false,
                    false,
                    look,
                    move || {
                        if let Some(target) = ctrl_down.block_menu.get_untracked() {
                            ctrl_down.move_block(target.start, 1);
                        }
                    },
                ))
                .child(menu_action_row(
                    EditorIcon::Copy,
                    "Duplicate",
                    false,
                    false,
                    look,
                    move || {
                        if let Some(target) = ctrl_dup.block_menu.get_untracked() {
                            ctrl_dup.duplicate_block(target.start);
                        }
                    },
                ))
                .child(menu_action_row(
                    EditorIcon::Trash,
                    "Delete",
                    true,
                    false,
                    look,
                    move || {
                        if let Some(target) = ctrl_del.block_menu.get_untracked() {
                            ctrl_del.delete_block(target.start);
                        }
                    },
                ));

            overlay()
                .anchor_point(move || {
                    ctrl_anchor.block_menu.get().map_or_else(
                        || point(px(0.0), px(0.0)),
                        |m| point(px(m.x), px(m.y + 28.0)),
                    )
                })
                .placement(Placement::Bottom)
                .align(Align::Start)
                .offset(px(4.0))
                .margin(px(8.0))
                .on_press_outside(move |_: &Point<Points>| ctrl_outside.close_block_menu())
                .on_cancel(move || ctrl_cancel.close_block_menu())
                .child(menu_box)
        },
    )
    .into_element()
}
