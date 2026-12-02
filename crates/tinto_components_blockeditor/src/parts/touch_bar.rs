//! Mobile / touch bottom block action toolbar ([`TouchActionBar`]).

use nsh_core::element::{is_desktop, scroll};
use nsh_core::prelude::*;

use crate::parts::{BlockEditorContext, glyph};
use crate::schema::blocks::TouchActionKind;

/// Props for [`TouchActionBar`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct TouchActionBarProps {}

/// Horizontal scrollable toolbar rendered below the document on non-desktop / touch platforms
/// (`Add below`, `Outdent`, `Indent`, `Move up`, `Move down`, `Duplicate`, `Delete`, `Undo`, `Redo`).
#[component]
pub fn TouchActionBar(_props: TouchActionBarProps) -> impl IntoElement {
    let Some(ctx) = use_context::<BlockEditorContext>() else {
        return view().into_element();
    };
    let ctrl = ctx.ctrl;
    let look = ctx.look;
    let editable = ctx.editable;
    let desktop = is_desktop();

    when(
        move || !desktop && editable.get(),
        move || {
            let mut row = view()
                .flex_row()
                .items_center()
                .gap(px(2.0))
                .px(move || px(look.with(|l| l.inset2)))
                .py(move || px(look.with(|l| l.inset1)));

            for action in TouchActionKind::ALL {
                let ctrl_act = ctrl.clone();
                row = row.child(
                    nsh_base::button()
                        .accessibility_label(action.label())
                        .on_press(move || {
                            ctrl_act.run_touch_action(action);
                        })
                        .size(px(40.0))
                        .rounded(move || px(look.with(|l| l.radius_default)))
                        .items_center()
                        .justify_center()
                        .hover(move |s| s.bg(move || look.with(|l| l.neutral_bg_hover)))
                        .active(move |s| s.bg(move || look.with(|l| l.neutral_bg_active)))
                        .focus_visible(move |s| {
                            s.outline(move || px(look.with(|l| l.border_width_focus_ring)))
                                .outline_color(move || look.with(|l| l.focus_ring))
                        })
                        .child(glyph(action.icon(), 20.0, move || {
                            look.with(|l| l.text_muted)
                        })),
                );
            }

            view()
                .test_id("block-bar")
                .role(AccessibilityRole::Toolbar)
                .label("Block")
                .border_t(move || px(look.with(|l| l.border_width_separator)))
                .border_color(move || look.with(|l| l.border_muted))
                .bg(move || look.with(|l| l.surface_panel))
                .child(scroll().horizontal().child(row))
        },
    )
    .into_element()
}
