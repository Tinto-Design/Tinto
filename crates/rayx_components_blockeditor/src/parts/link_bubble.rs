//! Floating link bubble ([`LinkBubble`]): URL preview with Edit/Open/Unlink actions, and inline
//! auto-focused URL editor.

use nsh_core::element::{element_ref, open_url};
use nsh_core::prelude::*;

use crate::controller::LinkMode;
use crate::icons::EditorIcon;
use crate::parts::{BlockEditorContext, bar_icon_button, popup_card};

/// Props for [`LinkBubble`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LinkBubbleProps {}

/// Floating bubble menu shown next to an active link (`LinkMode::Link`) or when editing a link's
/// URL (`LinkMode::Edit` via the toolbar button or `Mod-K`).
#[component]
pub fn LinkBubble(_props: LinkBubbleProps) -> impl IntoElement {
    let Some(ctx) = use_context::<BlockEditorContext>() else {
        return view().into_element();
    };
    let ctrl = ctx.ctrl;
    let look = ctx.look;

    let edit_view = {
        let ctrl = ctrl.clone();
        move || {
            let input_ref = element_ref();
            effect(move || {
                input_ref.focus();
            });

            let ctrl_val = ctrl.clone();
            let ctrl_change = ctrl.clone();
            let ctrl_submit = ctrl.clone();
            let ctrl_apply = ctrl.clone();
            let ctrl_cancel = ctrl.clone();

            view()
                .flex_row()
                .items_center()
                .gap(move || px(look.with(|l| l.gap1)))
                .child(
                    nsh_base::input()
                        .element_ref(&input_ref)
                        .test_id("link-url-input")
                        .value(move || ctrl_val.link.draft.get())
                        .on_change(move |value: &str| ctrl_change.set_link_draft(value.to_owned()))
                        .on_submit(move |_: &str| {
                            ctrl_submit.apply_link();
                        })
                        .submit_behavior(SubmitBehavior::Submit)
                        .placeholder("https://")
                        .placeholder_color(move || look.with(|l| l.text_subtle))
                        .label("Link address")
                        .auto_capitalize(AutoCapitalize::None)
                        .auto_correct(false)
                        .keyboard_type(KeyboardType::Url)
                        .h(move || px(look.with(|l| l.control_height_sm)))
                        .min_w(px(220.0))
                        .flex_1()
                        .px(move || px(look.with(|l| l.inset2)))
                        .rounded(move || px(look.with(|l| l.radius_small)))
                        .border(move || px(look.with(|l| l.border_width_outline)))
                        .border_color(move || look.with(|l| l.border))
                        .bg(move || look.with(|l| l.surface_panel))
                        .text_color(move || look.with(|l| l.text))
                        .typography(move || look.with(|l| l.text_regular.clone()))
                        .focus(move |s| s.border_color(move || look.with(|l| l.focus_ring))),
                )
                .child(bar_icon_button(
                    EditorIcon::Check,
                    "Apply link",
                    || false,
                    look,
                    move || {
                        ctrl_apply.apply_link();
                    },
                ))
                .child(bar_icon_button(
                    EditorIcon::Close,
                    "Cancel",
                    || false,
                    look,
                    move || ctrl_cancel.close_link(),
                ))
        }
    };

    let preview_view = {
        let ctrl = ctrl.clone();
        move || {
            let ctrl_href = ctrl.clone();
            let ctrl_edit = ctrl.clone();
            let ctrl_open = ctrl.clone();
            let ctrl_remove = ctrl.clone();

            view()
                .flex_row()
                .items_center()
                .gap(move || px(look.with(|l| l.gap1)))
                .child(
                    text(move || ctrl_href.link_href())
                        .number_of_lines(1u32)
                        .max_w(px(260.0))
                        .px(move || px(look.with(|l| l.inset2)))
                        .typography(move || look.with(|l| l.text_regular.clone()))
                        .text_color(move || look.with(|l| l.link)),
                )
                .child(bar_icon_button(
                    EditorIcon::Pencil,
                    "Edit link",
                    || false,
                    look,
                    move || ctrl_edit.edit_link(),
                ))
                .child(bar_icon_button(
                    EditorIcon::ExternalLink,
                    "Open link",
                    || false,
                    look,
                    move || {
                        let href = ctrl_open.link_href();
                        if !href.is_empty() {
                            spawn(async move {
                                let _ = open_url(href).await;
                            });
                        }
                    },
                ))
                .child(bar_icon_button(
                    EditorIcon::Unlink,
                    "Remove link",
                    || false,
                    look,
                    move || {
                        ctrl_remove.remove_link();
                    },
                ))
        }
    };

    popup_card(look)
        .test_id("link-menu")
        .flex_row()
        .items_center()
        .p(move || px(look.with(|l| l.inset1)))
        .gap(move || px(look.with(|l| l.gap1)))
        .child(when(move || ctrl.link_mode() == LinkMode::Edit, edit_view).otherwise(preview_view))
        .into_element()
}
