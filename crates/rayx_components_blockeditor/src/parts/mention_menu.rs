//! `@` inline mention suggestion popup ([`MentionMenu`]).

use std::cell::Cell;
use std::rc::Rc;

use nsh_core::element::{each, element_ref, scroll};
use nsh_core::prelude::*;

use crate::parts::{BlockEditorContext, popup_card};
use crate::schema::blocks::MentionItem;

const MENTION_MENU_WIDTH: f32 = 260.0;
const MENTION_MENU_MAX_HEIGHT: f32 = 240.0;
const MENTION_ROW_HEIGHT: f32 = 44.0;

/// Extracts up to two uppercase initials from a mention label for its avatar badge.
fn initials_of(label: &str) -> String {
    let mut chars = String::new();
    for word in label.split_whitespace().take(2) {
        if let Some(ch) = word.chars().next() {
            for upper in ch.to_uppercase() {
                chars.push(upper);
            }
        }
    }
    if chars.is_empty() {
        "@".to_owned()
    } else {
        chars
    }
}

/// Props for [`MentionMenu`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct MentionMenuProps {}

/// `@` suggestion popup displaying filtered [`MentionItem`] candidates with avatar initials,
/// label, optional subtitle, keyboard-synced scrolling, and pointer hover/click selection.
#[component]
pub fn MentionMenu(_props: MentionMenuProps) -> impl IntoElement {
    let Some(ctx) = use_context::<BlockEditorContext>() else {
        return view().into_element();
    };
    let ctrl = ctx.ctrl;
    let look = ctx.look;

    let scroll_ref = element_ref();
    let scrolled_y = Rc::new(Cell::new(0.0_f32));

    let items = computed({
        let ctrl = ctrl.clone();
        move || ctrl.filtered_mentions()
    });

    {
        let scrolled_y = scrolled_y.clone();
        effect(move || {
            let list = items.get();
            let idx = ctrl.mention.index.get();
            if list.is_empty() {
                return;
            }
            let clamped = idx.min(list.len() - 1);
            let top = (clamped as f32) * MENTION_ROW_HEIGHT;
            let bottom = top + MENTION_ROW_HEIGHT;
            let cur = scrolled_y.get();
            let mut next = cur;
            if clamped == 0 {
                next = 0.0;
            } else if top < cur {
                next = top;
            } else if bottom > cur + MENTION_MENU_MAX_HEIGHT {
                next = bottom - MENTION_MENU_MAX_HEIGHT + 4.0;
            }
            if (next - cur).abs() > 0.5 {
                scrolled_y.set(next);
                scroll_ref.scroll_to(point(px(0.0), px(next)), false);
            }
        });
    }

    popup_card(look)
        .test_id("mention-menu")
        .role(AccessibilityRole::List)
        .label("Mentions")
        .w(px(MENTION_MENU_WIDTH))
        .p(move || px(look.with(|l| l.inset1)))
        .child(
            when(move || !items.with(Vec::is_empty), {
                let ctrl = ctrl.clone();
                let scrolled_y = scrolled_y.clone();
                move || {
                    let ctrl = ctrl.clone();
                    let scrolled_y = scrolled_y.clone();
                    scroll()
                        .element_ref(&scroll_ref)
                        .max_h(px(MENTION_MENU_MAX_HEIGHT))
                        .on_scroll(move |e: &ScrollEvent| scrolled_y.set(e.offset.y.0))
                        .child(each(
                            move || {
                                items
                                    .get()
                                    .into_iter()
                                    .enumerate()
                                    .collect::<Vec<(usize, MentionItem)>>()
                            },
                            |(_, item)| item.id.clone(),
                            move |entry, _| {
                                let (_, item) = entry.get_untracked();
                                let ctrl_hover = ctrl.clone();
                                let ctrl_pick = ctrl.clone();
                                let picked = item.clone();
                                let badge = initials_of(&item.label);
                                let subtitle = item.subtitle.clone();
                                let has_subtitle =
                                    subtitle.as_deref().is_some_and(|s| !s.is_empty());
                                let selected = computed({
                                    let ctrl = ctrl.clone();
                                    move || ctrl.mention.index.get() == entry.get().0
                                });

                                view()
                                    .on_mouse_move(move |e: &MouseEvent| {
                                        let idx = entry.get_untracked().0;
                                        if ctrl_hover.mention.index.get_untracked() != idx {
                                            ctrl_hover.hover_mention(idx, e.page_position);
                                        }
                                    })
                                    .child(
                                        nsh_base::button()
                                            .role(AccessibilityRole::Option)
                                            .selected(move || selected.get())
                                            .accessibility_label(item.label.clone())
                                            .on_press(move || {
                                                ctrl_pick.pick_mention(&picked);
                                            })
                                            .h(px(MENTION_ROW_HEIGHT))
                                            .flex_row()
                                            .items_center()
                                            .gap(move || px(look.with(|l| l.gap3)))
                                            .px(move || px(look.with(|l| l.inset2)))
                                            .rounded(move || px(look.with(|l| l.radius_small)))
                                            .bg(move || {
                                                if selected.get() {
                                                    look.with(|l| l.neutral_bg_selected)
                                                } else {
                                                    Hsla::default()
                                                }
                                            })
                                            .hover(move |s| {
                                                s.bg(move || look.with(|l| l.neutral_bg_hover))
                                            })
                                            .active(move |s| {
                                                s.bg(move || look.with(|l| l.neutral_bg_active))
                                            })
                                            .focus_visible(move |s| {
                                                s.outline(move || {
                                                    px(look.with(|l| l.border_width_focus_ring))
                                                })
                                                .outline_color(move || look.with(|l| l.focus_ring))
                                            })
                                            .child(
                                                view()
                                                    .size(px(28.0))
                                                    .flex_shrink_0()
                                                    .rounded(move || {
                                                        px(look.with(|l| l.radius_full))
                                                    })
                                                    .bg(move || {
                                                        look.with(|l| l.primary_bg_translucent)
                                                    })
                                                    .items_center()
                                                    .justify_center()
                                                    .child(
                                                        text(badge)
                                                            .typography(move || {
                                                                look.with(|l| {
                                                                    l.text_label_bold.clone()
                                                                })
                                                            })
                                                            .text_color(move || {
                                                                look.with(|l| l.primary_accent)
                                                            })
                                                            .number_of_lines(1u32),
                                                    ),
                                            )
                                            .child(
                                                view()
                                                    .flex_1()
                                                    .gap(px(1.0))
                                                    .child(
                                                        text(item.label.clone())
                                                            .typography(move || {
                                                                look.with(|l| {
                                                                    l.text_regular.clone()
                                                                })
                                                            })
                                                            .text_color(move || {
                                                                look.with(|l| l.text)
                                                            })
                                                            .number_of_lines(1u32),
                                                    )
                                                    .child(when(move || has_subtitle, {
                                                        let subtitle = subtitle.clone();
                                                        move || {
                                                            text(
                                                                subtitle
                                                                    .clone()
                                                                    .unwrap_or_default(),
                                                            )
                                                            .typography(move || {
                                                                look.with(|l| l.text_small.clone())
                                                            })
                                                            .text_color(move || {
                                                                look.with(|l| l.text_muted)
                                                            })
                                                            .number_of_lines(1u32)
                                                        }
                                                    })),
                                            ),
                                    )
                            },
                        ))
                }
            })
            .otherwise(move || {
                text("No people match")
                    .p(move || px(look.with(|l| l.inset3)))
                    .typography(move || look.with(|l| l.text_regular.clone()))
                    .text_color(move || look.with(|l| l.text_muted))
            }),
        )
        .into_element()
}
