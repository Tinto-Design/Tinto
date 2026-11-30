//! Hover block handle (`+` and draggable grip) and collapsible toggle chevrons rendered in the
//! editor's `contentLayer`.

use std::cell::Cell;
use std::f32::consts::FRAC_PI_2;
use std::rc::Rc;

use nsh_core::element::{ResponderEvent, TouchClaim, each, is_desktop};
use nsh_core::prelude::*;

use crate::controller::BlockHandleTarget;
use crate::icons::EditorIcon;
use crate::parts::{BlockEditorContext, glyph};

const DRAG_THRESHOLD_PT: f32 = 4.0;

#[derive(Clone, Copy)]
struct GripGesture {
    origin: Point<Points>,
    target: BlockHandleTarget,
    dragged: bool,
}

/// Props for [`ToggleChevrons`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct ToggleChevronsProps {}

/// Animated `0°` / `90°` toggle chevron buttons positioned over every `toggle` block in the
/// document's `contentLayer`.
#[component]
pub fn ToggleChevrons(_props: ToggleChevronsProps) -> impl IntoElement {
    let Some(ctx) = use_context::<BlockEditorContext>() else {
        return view().into_element();
    };
    let ctrl = ctx.ctrl;
    let look = ctx.look;

    view()
        .pointer_events(PointerEvents::BoxNone)
        .child(each(
            {
                let ctrl = ctrl.clone();
                move || ctrl.toggles.get()
            },
            |t| t.pos,
            move |t, _| {
                let ctrl = ctrl.clone();

                nsh_base::button()
                    .test_id("toggle-chevron")
                    .accessibility_label(move || {
                        if t.get().open {
                            SharedString::new_static("Collapse")
                        } else {
                            SharedString::new_static("Expand")
                        }
                    })
                    .on_press(move || {
                        let cur = t.get_untracked();
                        ctrl.flip_toggle(cur.body_pos, cur.open);
                    })
                    .absolute()
                    .left(move || px(t.get().x))
                    .top(move || px(t.get().y + 2.0))
                    .size(px(22.0))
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
                        view()
                            .items_center()
                            .justify_center()
                            .rotate(move || Radians(if t.get().open { FRAC_PI_2 } else { 0.0 }))
                            .transition_transform()
                            .duration(150.0_f32)
                            .ease_out()
                            .child(glyph(EditorIcon::ToggleChevron, 14.0, move || {
                                look.with(|l| l.text_muted)
                            })),
                    )
            },
        ))
        .into_element()
}

/// Props for [`BlockHandle`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct BlockHandleProps {}

/// Desktop hover handle in the left gutter beside the hovered block: `+` adds a new block below
/// with `/` open, and the grip opens [`BlockMenu`](crate::parts::BlockMenu) on tap or drags the
/// block (with horizontal list indent/outdent) once moved past 4 pt.
#[component]
pub fn BlockHandle(_props: BlockHandleProps) -> impl IntoElement {
    let Some(ctx) = use_context::<BlockEditorContext>() else {
        return view().into_element();
    };
    let ctrl = ctx.ctrl;
    let look = ctx.look;
    let editable = ctx.editable;
    let desktop = is_desktop();

    let visible = computed({
        let ctrl = ctrl.clone();
        move || {
            desktop
                && editable.get()
                && (ctrl.dragging.get()
                    || (!ctrl.slash.open.get()
                        && !ctrl.mention.open.get()
                        && !ctrl.selected()
                        && ctrl.handle.get().is_some()))
        }
    });

    when(
        move || visible.get(),
        move || {
            let ctrl_pos = ctrl.clone();
            let ctrl_add = ctrl.clone();
            let ctrl_grant = ctrl.clone();
            let ctrl_move = ctrl.clone();
            let ctrl_release = ctrl.clone();
            let ctrl_term = ctrl.clone();

            let gesture = Rc::new(Cell::new(None::<GripGesture>));
            let gesture_grant = gesture.clone();
            let gesture_move = gesture.clone();
            let gesture_release = gesture.clone();
            let gesture_term = gesture;

            view()
                .absolute()
                .left(move || px(ctrl_pos.handle.get().map_or(0.0, |h| h.x - 58.0)))
                .top(move || px(ctrl_pos.handle.get().map_or(0.0, |h| h.y)))
                .test_id("block-handle")
                .flex_row()
                .items_center()
                .gap(px(2.0))
                .h(px(28.0))
                .child(
                    nsh_base::button()
                        .test_id("block-handle-add")
                        .accessibility_label("Add a block below")
                        .on_press_down(|| {})
                        .on_press(move || {
                            if let Some(h) = ctrl_add.handle.get_untracked() {
                                ctrl_add.add_below(h.start);
                            }
                        })
                        .size(px(24.0))
                        .rounded(move || px(look.with(|l| l.radius_small)))
                        .items_center()
                        .justify_center()
                        .hover(move |s| s.bg(move || look.with(|l| l.neutral_bg_hover)))
                        .active(move |s| s.bg(move || look.with(|l| l.neutral_bg_active)))
                        .focus_visible(move |s| {
                            s.outline(move || px(look.with(|l| l.border_width_focus_ring)))
                                .outline_color(move || look.with(|l| l.focus_ring))
                        })
                        .child(glyph(EditorIcon::Plus, 16.0, move || {
                            look.with(|l| l.text_subtle)
                        })),
                )
                .child(
                    view()
                        .test_id("block-handle-grip")
                        .role(AccessibilityRole::Button)
                        .label("Drag to move, press for the menu")
                        .cursor(Cursor::Grab)
                        .size(px(24.0))
                        .rounded(move || px(look.with(|l| l.radius_small)))
                        .items_center()
                        .justify_center()
                        .hover(move |s| s.bg(move || look.with(|l| l.neutral_bg_hover)))
                        .active(move |s| s.bg(move || look.with(|l| l.neutral_bg_active)))
                        .focus_visible(move |s| {
                            s.outline(move || px(look.with(|l| l.border_width_focus_ring)))
                                .outline_color(move || look.with(|l| l.focus_ring))
                        })
                        .on_press_down(|_: &PressEvent| {})
                        .claim_touches(TouchClaim::on_start())
                        .keep_touches(true)
                        .on_responder_grant(move |e: &ResponderEvent| {
                            if let Some(h) = ctrl_grant.handle.get_untracked() {
                                ctrl_grant.prepare_block_drag(h.start);
                                gesture_grant.set(Some(GripGesture {
                                    origin: e.page,
                                    target: h,
                                    dragged: false,
                                }));
                            } else {
                                gesture_grant.set(None);
                            }
                        })
                        .on_responder_move(move |e: &ResponderEvent| {
                            let Some(mut g) = gesture_move.get() else {
                                return;
                            };
                            if !g.dragged {
                                let dx = e.page.x.0 - g.origin.x.0;
                                let dy = e.page.y.0 - g.origin.y.0;
                                if dx.hypot(dy) > DRAG_THRESHOLD_PT {
                                    g.dragged = true;
                                    gesture_move.set(Some(g));
                                    ctrl_move.start_block_drag(g.target.start, g.origin);
                                    ctrl_move.move_block_drag(e.page);
                                }
                            } else {
                                ctrl_move.move_block_drag(e.page);
                            }
                        })
                        .on_responder_release(move |e: &ResponderEvent| {
                            let Some(g) = gesture_release.take() else {
                                return;
                            };
                            if g.dragged {
                                ctrl_release.end_block_drag(e.page);
                            } else {
                                ctrl_release.open_block_menu(g.target);
                            }
                        })
                        .on_responder_terminate(move |_: &ResponderEvent| {
                            if let Some(g) = gesture_term.take()
                                && g.dragged
                            {
                                ctrl_term.cancel_block_drag();
                            }
                        })
                        .child(glyph(EditorIcon::Grip, 16.0, move || {
                            look.with(|l| l.text_subtle)
                        })),
                )
        },
    )
    .into_element()
}
