//! ClickUp-style 12-column chrome ([`ColumnChrome`] and [`ColumnMenu`]):
//!
//! - Snapping vertical resize dividers between adjacent columns (`Cursor::ColResize`, hover/active
//!   accent bar, snap highlight & live percentage readout).
//! - Per-column hover outline box + top grip pill: click opens [`ColumnMenu`]; horizontal drag
//!   reorders the column with a vertical drop-target line between sibling columns.

use nsh_core::element::{ClaimRequest, ResponderEvent, TouchClaim, each, is_desktop, overlay};
use nsh_core::prelude::*;

use crate::icons::EditorIcon;
use crate::parts::{BlockEditorContext, glyph, menu_action_row, menu_separator, popup_card};
use crate::schema::positions::{COLUMN_SNAP_STOPS, MAX_COLUMNS};

const COLUMN_MENU_WIDTH: f32 = 224.0;
const DIVIDER_HIT_WIDTH: f32 = 12.0;
const COLUMN_DRAG_THRESHOLD_PT: f32 = 4.0;

fn is_snapped_width(left_pct: u32, right_pct: u32) -> bool {
    left_pct == right_pct || COLUMN_SNAP_STOPS.contains(&left_pct)
}

/// Props for [`ColumnChrome`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct ColumnChromeProps {}

/// Column layout chrome rendered in the editor's `contentLayer` on desktop:
/// snapping adjacent-column resize dividers, per-column hover box with draggable grip handle,
/// and horizontal column reorder drop indicator.
#[component]
pub fn ColumnChrome(_props: ColumnChromeProps) -> impl IntoElement {
    let Some(ctx) = use_context::<BlockEditorContext>() else {
        return view().into_element();
    };
    let ctrl = ctx.ctrl;
    let look = ctx.look;
    let editable = ctx.editable;
    let desktop = is_desktop();

    let enabled = computed(move || desktop && editable.get());

    // 1. Draggable vertical resize dividers between every adjacent column pair.
    let dividers = {
        let ctrl = ctrl.clone();
        each(
            {
                let ctrl = ctrl.clone();
                move || {
                    if enabled.get() {
                        ctrl.column_dividers.get()
                    } else {
                        Vec::new()
                    }
                }
            },
            |d| (d.columns_pos, d.left_index),
            move |div, _| {
                let ctrl_grant = ctrl.clone();
                let ctrl_move = ctrl.clone();
                let ctrl_release = ctrl.clone();
                let ctrl_term = ctrl.clone();
                let ctrl_active = ctrl.clone();

                let is_active = computed(move || {
                    let cur = div.get();
                    ctrl_active.column_resize.get().is_some_and(|r| {
                        r.columns_pos == cur.columns_pos && r.left_index == cur.left_index
                    })
                });

                view()
                    .test_id("column-divider")
                    .group()
                    .role(AccessibilityRole::Adjustable)
                    .label("Resize columns")
                    .cursor(Cursor::ColResize)
                    .absolute()
                    .left(move || px(div.get().x - DIVIDER_HIT_WIDTH * 0.5))
                    .top(move || px(div.get().y))
                    .w(px(DIVIDER_HIT_WIDTH))
                    .h(move || px(div.get().height.max(24.0)))
                    .items_center()
                    .justify_center()
                    .claim_touches(TouchClaim::on_start())
                    .keep_touches(true)
                    .on_responder_grant(move |e: &ResponderEvent| {
                        ctrl_grant.start_column_resize(div.get_untracked(), e.page.x.0);
                    })
                    .on_responder_move(move |e: &ResponderEvent| {
                        ctrl_move.move_column_resize(e.page.x.0);
                    })
                    .on_responder_release(move |_: &ResponderEvent| {
                        ctrl_release.end_column_resize();
                    })
                    .on_responder_terminate(move |_: &ResponderEvent| {
                        ctrl_term.cancel_column_resize();
                    })
                    .child(
                        view()
                            .w(px(2.0))
                            .h_full()
                            .rounded(move || px(look.with(|l| l.radius_full)))
                            .bg(move || {
                                if is_active.get() {
                                    look.with(|l| l.primary_accent)
                                } else {
                                    Hsla::default()
                                }
                            })
                            .group_hover(move |s| s.bg(move || look.with(|l| l.primary_accent))),
                    )
            },
        )
    };

    // 2. Active snapped resize guide & percentage badge while dragging a column divider.
    let resize_guide = when(
        {
            let ctrl = ctrl.clone();
            move || enabled.get() && ctrl.column_resize.get().is_some()
        },
        {
            let ctrl = ctrl.clone();
            move || {
                let ctrl_pos = ctrl.clone();
                let ctrl_snap = ctrl.clone();
                let ctrl_label = ctrl.clone();
                let snapped = computed(move || {
                    ctrl_snap
                        .column_resize
                        .get()
                        .is_some_and(|r| is_snapped_width(r.current_left_pct, r.current_right_pct))
                });

                view()
                    .test_id("column-resize-guide")
                    .pointer_events(PointerEvents::None)
                    .absolute()
                    .left(move || {
                        px(ctrl_pos
                            .column_resize
                            .get()
                            .map_or(0.0, |r| r.divider_x - 1.5))
                    })
                    .top(move || px(ctrl_pos.column_resize.get().map_or(0.0, |r| r.y)))
                    .h(move || {
                        px(ctrl_pos
                            .column_resize
                            .get()
                            .map_or(24.0, |r| r.height.max(24.0)))
                    })
                    .items_center()
                    .child(
                        view()
                            .w(px(3.0))
                            .flex_1()
                            .rounded(move || px(look.with(|l| l.radius_full)))
                            .bg(move || {
                                if snapped.get() {
                                    look.with(|l| l.primary_accent)
                                } else {
                                    look.with(|l| l.drag_border)
                                }
                            }),
                    )
                    .child(
                        view()
                            .absolute()
                            .top(px(-22.0))
                            .px(move || px(look.with(|l| l.inset2)))
                            .py(px(2.0))
                            .rounded(move || px(look.with(|l| l.radius_small)))
                            .bg(move || {
                                if snapped.get() {
                                    look.with(|l| l.primary_bg)
                                } else {
                                    look.with(|l| l.surface_overlay)
                                }
                            })
                            .border(move || px(look.with(|l| l.border_width_outline)))
                            .border_color(move || {
                                if snapped.get() {
                                    look.with(|l| l.primary_accent)
                                } else {
                                    look.with(|l| l.border)
                                }
                            })
                            .child(
                                text(move || {
                                    ctrl_label
                                        .column_resize
                                        .get()
                                        .map_or_else(String::new, |r| {
                                            format!(
                                                "{}% / {}%",
                                                r.current_left_pct, r.current_right_pct
                                            )
                                        })
                                })
                                .typography(move || look.with(|l| l.text_label_bold.clone()))
                                .text_color(move || {
                                    if snapped.get() {
                                        look.with(|l| l.primary_text)
                                    } else {
                                        look.with(|l| l.text)
                                    }
                                })
                                .number_of_lines(1u32),
                            ),
                    )
            }
        },
    );

    // 3. Per-column hover outline box + top grip pill (click -> ColumnMenu, drag -> reorder).
    let hover_box = when(
        {
            let ctrl = ctrl.clone();
            move || {
                enabled.get()
                    && ctrl.column_resize.get().is_none()
                    && ctrl.column_drag.get().is_none()
                    && !ctrl.slash.open.get()
                    && !ctrl.mention.open.get()
                    && (ctrl.column_menu.get().is_some() || ctrl.column_hover.get().is_some())
            }
        },
        {
            let ctrl = ctrl.clone();
            move || {
                let target_sig = computed({
                    let ctrl = ctrl.clone();
                    move || ctrl.column_hover.get().or_else(|| ctrl.column_menu.get())
                });
                let ctrl_menu = ctrl.clone();
                let ctrl_grant = ctrl.clone();
                let ctrl_move = ctrl.clone();
                let ctrl_release = ctrl.clone();
                let ctrl_term = ctrl.clone();

                let outline = view()
                    .test_id("column-hover-outline")
                    .pointer_events(PointerEvents::None)
                    .absolute()
                    .left(move || px(target_sig.get().map_or(0.0, |t| t.x - 4.0)))
                    .top(move || px(target_sig.get().map_or(0.0, |t| t.y - 4.0)))
                    .w(move || px(target_sig.get().map_or(0.0, |t| t.width + 8.0)))
                    .h(move || px(target_sig.get().map_or(0.0, |t| t.height + 8.0)))
                    .rounded(move || px(look.with(|l| l.radius_default)))
                    .border(move || px(look.with(|l| l.border_width_outline)))
                    .border_color(move || look.with(|l| l.border_muted));

                let pill_shadow: Vec<_> = look.with_untracked(|l| l.shadow_sm.to_vec());
                let handle_pill = view()
                    .test_id("column-handle")
                    .role(AccessibilityRole::Button)
                    .label("Drag to reorder column, press for column menu")
                    .cursor(Cursor::Grab)
                    .absolute()
                    .left(move || {
                        px(target_sig
                            .get()
                            .map_or(0.0, |t| t.x + (t.width * 0.5) - 16.0))
                    })
                    .top(move || px(target_sig.get().map_or(0.0, |t| t.y - 12.0)))
                    .w(px(32.0))
                    .h(px(18.0))
                    .rounded(move || px(look.with(|l| l.radius_small)))
                    .bg(move || look.with(|l| l.surface_overlay))
                    .border(move || px(look.with(|l| l.border_width_outline)))
                    .border_color(move || look.with(|l| l.border))
                    .shadow(pill_shadow)
                    .items_center()
                    .justify_center()
                    .hover(move |s| {
                        s.bg(move || look.with(|l| l.neutral_bg_hover))
                            .border_color(move || look.with(|l| l.primary_accent))
                    })
                    .active(move |s| s.bg(move || look.with(|l| l.neutral_bg_active)))
                    .focus_visible(move |s| {
                        s.outline(move || px(look.with(|l| l.border_width_focus_ring)))
                            .outline_color(move || look.with(|l| l.focus_ring))
                    })
                    .on_press(move || {
                        if let Some(t) = target_sig.get_untracked() {
                            ctrl_menu.open_column_menu(t);
                        }
                    })
                    .claim_touches(TouchClaim::on_move().ask(|req: &ClaimRequest| {
                        let dx = req.event.gesture.delta.x.0;
                        let dy = req.event.gesture.delta.y.0;
                        if dx.hypot(dy) > COLUMN_DRAG_THRESHOLD_PT {
                            req.claim();
                        }
                    }))
                    .keep_touches(true)
                    .on_responder_grant(move |e: &ResponderEvent| {
                        if let Some(t) = target_sig.get_untracked() {
                            ctrl_grant.start_column_drag(t, e.page);
                        }
                    })
                    .on_responder_move(move |e: &ResponderEvent| {
                        ctrl_move.move_column_drag(e.page);
                    })
                    .on_responder_release(move |_: &ResponderEvent| {
                        ctrl_release.end_column_drag();
                    })
                    .on_responder_terminate(move |_: &ResponderEvent| {
                        ctrl_term.cancel_column_drag();
                    })
                    .child(glyph(EditorIcon::GripHorizontal, 14.0, move || {
                        look.with(|l| l.text_muted)
                    }));

                view()
                    .pointer_events(PointerEvents::BoxNone)
                    .child(outline)
                    .child(handle_pill)
            }
        },
    );

    // 4. Vertical drop-target line while horizontally dragging a column to reorder it.
    let drop_indicator = when(
        {
            let ctrl = ctrl.clone();
            move || enabled.get() && ctrl.column_drag.get().is_some()
        },
        move || {
            let ctrl_pos = ctrl.clone();
            view()
                .test_id("column-drop-indicator")
                .pointer_events(PointerEvents::None)
                .absolute()
                .left(move || px(ctrl_pos.column_drag.get().map_or(0.0, |d| d.drop_x - 1.5)))
                .top(move || px(ctrl_pos.column_drag.get().map_or(0.0, |d| d.y)))
                .w(px(3.0))
                .h(move || {
                    px(ctrl_pos
                        .column_drag
                        .get()
                        .map_or(24.0, |d| d.height.max(24.0)))
                })
                .rounded(move || px(look.with(|l| l.radius_full)))
                .bg(move || look.with(|l| l.drop_target))
        },
    );

    view()
        .pointer_events(PointerEvents::BoxNone)
        .child(dividers)
        .child(resize_guide)
        .child(hover_box)
        .child(drop_indicator)
        .into_element()
}

/// Props for [`ColumnMenu`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct ColumnMenuProps {}

/// Overlay menu anchored to the clicked column grip pill, providing ClickUp-style column actions
/// (`Add column left/right`, `Move left/right`, `Distribute evenly`, `Duplicate column`,
/// `Delete column`).
#[component]
pub fn ColumnMenu(_props: ColumnMenuProps) -> impl IntoElement {
    let Some(ctx) = use_context::<BlockEditorContext>() else {
        return view().into_element();
    };
    let ctrl = ctx.ctrl;
    let look = ctx.look;

    when(
        {
            let ctrl = ctrl.clone();
            move || ctrl.column_menu.get().is_some()
        },
        move || {
            let Some(target) = ctrl.column_menu.get() else {
                return view().into_element();
            };

            let at_limit = target.col_count >= MAX_COLUMNS;
            let is_first = target.col_index == 0;
            let is_last = target.col_index + 1 >= target.col_count;

            let ctrl_outside = ctrl.clone();
            let ctrl_cancel = ctrl.clone();
            let ctrl_add_l = ctrl.clone();
            let ctrl_add_r = ctrl.clone();
            let ctrl_move_l = ctrl.clone();
            let ctrl_move_r = ctrl.clone();
            let ctrl_dist = ctrl.clone();
            let ctrl_dup = ctrl.clone();
            let ctrl_del = ctrl.clone();

            let header = view()
                .flex_row()
                .items_center()
                .justify_between()
                .px(move || px(look.with(|l| l.inset2)))
                .py(move || px(look.with(|l| l.inset1)))
                .child(
                    text("COLUMN")
                        .typography(move || look.with(|l| l.text_label_bold.clone()))
                        .text_color(move || look.with(|l| l.text_muted)),
                )
                .child(
                    text(format!("{}%", target.width_pct))
                        .typography(move || look.with(|l| l.text_small.clone()))
                        .text_color(move || look.with(|l| l.text_subtle)),
                );

            let menu_box = popup_card(look)
                .test_id("column-menu")
                .role(AccessibilityRole::Menu)
                .label("Column")
                .w(px(COLUMN_MENU_WIDTH))
                .p(move || px(look.with(|l| l.inset1)))
                .child(header)
                .child(menu_action_row(
                    EditorIcon::AddColumnLeft,
                    "Add column left",
                    false,
                    at_limit,
                    look,
                    move || {
                        ctrl_add_l.add_column_left(target.columns_pos, target.col_index);
                    },
                ))
                .child(menu_action_row(
                    EditorIcon::AddColumnRight,
                    "Add column right",
                    false,
                    at_limit,
                    look,
                    move || {
                        ctrl_add_r.add_column_right(target.columns_pos, target.col_index);
                    },
                ))
                .child(menu_separator(look))
                .child(menu_action_row(
                    EditorIcon::MoveLeft,
                    "Move left",
                    false,
                    is_first,
                    look,
                    move || {
                        ctrl_move_l.move_column_left(target.columns_pos, target.col_index);
                    },
                ))
                .child(menu_action_row(
                    EditorIcon::MoveRight,
                    "Move right",
                    false,
                    is_last,
                    look,
                    move || {
                        ctrl_move_r.move_column_right(target.columns_pos, target.col_index);
                    },
                ))
                .child(menu_action_row(
                    EditorIcon::DistributeColumns,
                    "Distribute evenly",
                    false,
                    false,
                    look,
                    move || {
                        ctrl_dist.distribute_columns(target.columns_pos);
                    },
                ))
                .child(menu_action_row(
                    EditorIcon::Copy,
                    "Duplicate column",
                    false,
                    at_limit,
                    look,
                    move || {
                        ctrl_dup.duplicate_column(target.columns_pos, target.col_index);
                    },
                ))
                .child(menu_separator(look))
                .child(menu_action_row(
                    EditorIcon::Trash,
                    "Delete column",
                    true,
                    false,
                    look,
                    move || {
                        ctrl_del.delete_column(target.columns_pos, target.col_index);
                    },
                ));

            overlay()
                .anchor_point(move || point(px(target.x + target.width * 0.5), px(target.y + 10.0)))
                .placement(Placement::Bottom)
                .align(Align::Center)
                .offset(px(4.0))
                .margin(px(8.0))
                .on_press_outside(move |_: &Point<Points>| ctrl_outside.close_column_menu())
                .on_cancel(move || ctrl_cancel.close_column_menu())
                .child(menu_box)
                .into_element()
        },
    )
    .into_element()
}
