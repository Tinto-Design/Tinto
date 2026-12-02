//! `/` slash block insertion menu: [`SlashMenu`], [`IconTile`], and desktop visual preview
//! [`BlockSample`].

use std::cell::Cell;
use std::rc::Rc;

use nsh_core::element::{each, element_ref, is_desktop, scroll};
use nsh_core::prelude::*;
use tinto_components::icon::{IconSize, icon};

use crate::icons::EditorIcon;
use crate::parts::{BlockEditorContext, glyph, popup_card};
use crate::schema::blocks::{BlockDescriptor, BlockKind};
use crate::theme::BlockEditorLook;

const MENU_HEIGHT: f32 = 340.0;
const MENU_WIDTH: f32 = 300.0;
const PREVIEW_WIDTH: f32 = 200.0;
const ROW_HEIGHT: f32 = 48.0;
const GROUP_HEADING_HEIGHT: f32 = 28.0;

/// Whether item `index` starts a new block group in `items`.
fn starts_group(items: &[&'static BlockDescriptor], index: usize) -> bool {
    index == 0
        || items
            .get(index.saturating_sub(1))
            .is_some_and(|prev| prev.group != items[index].group)
}

/// Vertical offset of row `index` inside the slash menu scroll container, counting group headers.
fn row_top(items: &[&'static BlockDescriptor], index: usize) -> f32 {
    let mut top = 0.0;
    for k in 0..=index.min(items.len().saturating_sub(1)) {
        if starts_group(items, k) {
            top += GROUP_HEADING_HEIGHT;
        }
    }
    top + (index as f32) * ROW_HEIGHT
}

/// Props for [`IconTile`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct IconTileProps {
    /// SVG icon URI (`data:image/svg+xml,...`) rendered inside the 36x36 tile.
    pub icon: Prop<SharedString>,
}

/// A 36x36 rounded tile displaying a block's Phosphor icon in the `/` slash menu.
#[component]
pub fn IconTile(props: IconTileProps) -> impl IntoElement {
    let look = use_context::<BlockEditorContext>()
        .map(|ctx| ctx.look)
        .unwrap_or_else(|| computed(BlockEditorLook::current));

    view()
        .size(px(36.0))
        .flex_shrink_0()
        .rounded(move || px(look.with(|l| l.radius_default)))
        .border(move || px(look.with(|l| l.border_width_outline)))
        .border_color(move || look.with(|l| l.border_muted))
        .bg(move || look.with(|l| l.surface_app))
        .text_color(move || look.with(|l| l.text))
        .items_center()
        .justify_center()
        .child(
            icon()
                .icon(props.icon)
                .size(IconSize::Custom)
                .custom_size(Some(18.0)),
        )
}

/// Props for [`BlockSample`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct BlockSampleProps {
    /// Static block id (`"text"`, `"h1"`..`"h4"`, `"quote"`, `"bullet"`, `"numbered"`, `"todo"`,
    /// `"code"`, `"divider"`, `"callout"`, `"columns2"`, `"columns3"`, `"toggle"`, `"table"`,
    /// `"image"`).
    pub block_id: Prop<SharedString>,
}

/// Miniature visual preview of a block type shown beside the highlighted row in [`SlashMenu`] on
/// desktop viewports.
#[component]
pub fn BlockSample(props: BlockSampleProps) -> impl IntoElement {
    let look = use_context::<BlockEditorContext>()
        .map(|ctx| ctx.look)
        .unwrap_or_else(|| computed(BlockEditorLook::current));

    view().child(each(
        move || vec![props.block_id.get()],
        |id| id.clone(),
        move |id, _| {
            let block_id = id.get_untracked();
            render_sample(block_id.as_str(), look)
        },
    ))
}

fn bar(width: f32, height: f32, strong: bool, look: Memo<BlockEditorLook>) -> View {
    view()
        .w(px(width))
        .h(px(height))
        .rounded(px(height * 0.5))
        .bg(move || {
            if strong {
                look.with(|l| l.text_muted)
            } else {
                look.with(|l| l.border)
            }
        })
}

fn sample_row(lead: impl IntoElement, width: f32, look: Memo<BlockEditorLook>) -> View {
    view()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .child(lead)
        .child(bar(width, 6.0, false, look))
}

fn render_sample(id: &str, look: Memo<BlockEditorLook>) -> AnyElement {
    match id {
        "h1" | "h2" | "h3" | "h4" => {
            let h = match id {
                "h1" => 12.0,
                "h2" => 10.0,
                "h3" => 8.0,
                _ => 7.0,
            };
            view()
                .gap(px(8.0))
                .child(bar(110.0, h, true, look))
                .child(bar(150.0, 6.0, false, look))
                .child(bar(120.0, 6.0, false, look))
                .into_element()
        }
        "bullet" => {
            let dot = || {
                view()
                    .size(px(5.0))
                    .rounded(px(3.0))
                    .bg(move || look.with(|l| l.text_muted))
            };
            view()
                .gap(px(8.0))
                .child(sample_row(dot(), 120.0, look))
                .child(sample_row(dot(), 96.0, look))
                .child(sample_row(dot(), 132.0, look))
                .into_element()
        }
        "numbered" => {
            let num = |label: &'static str| {
                text(label)
                    .w(px(12.0))
                    .typography(move || look.with(|l| l.text_small.clone()))
                    .text_color(move || look.with(|l| l.text_muted))
            };
            view()
                .gap(px(8.0))
                .child(sample_row(num("1."), 120.0, look))
                .child(sample_row(num("2."), 96.0, look))
                .child(sample_row(num("3."), 132.0, look))
                .into_element()
        }
        "todo" => {
            let checkbox = |checked: bool| {
                view()
                    .size(px(10.0))
                    .rounded(px(3.0))
                    .border(px(1.0))
                    .border_color(move || {
                        if checked {
                            look.with(|l| l.primary_accent)
                        } else {
                            look.with(|l| l.border)
                        }
                    })
                    .bg(move || {
                        if checked {
                            look.with(|l| l.primary_accent)
                        } else {
                            Hsla::default()
                        }
                    })
            };
            view()
                .gap(px(8.0))
                .child(sample_row(checkbox(true), 120.0, look))
                .child(sample_row(checkbox(true), 96.0, look))
                .child(sample_row(checkbox(false), 132.0, look))
                .into_element()
        }
        "quote" => view()
            .flex_row()
            .gap(px(10.0))
            .child(
                view()
                    .w(px(3.0))
                    .rounded(px(2.0))
                    .bg(move || look.with(|l| l.border)),
            )
            .child(
                view()
                    .gap(px(8.0))
                    .py(px(2.0))
                    .child(bar(140.0, 6.0, false, look))
                    .child(bar(104.0, 6.0, false, look)),
            )
            .into_element(),
        "code" => view()
            .gap(px(7.0))
            .p(px(10.0))
            .rounded(move || px(look.with(|l| l.radius_small)))
            .bg(move || look.with(|l| l.surface_panel_alt))
            .child(bar(96.0, 6.0, true, look))
            .child(
                view()
                    .pl(px(12.0))
                    .gap(px(7.0))
                    .child(bar(120.0, 6.0, false, look))
                    .child(bar(72.0, 6.0, false, look)),
            )
            .child(bar(24.0, 6.0, true, look))
            .into_element(),
        "callout" => view()
            .flex_row()
            .gap(px(10.0))
            .p(px(10.0))
            .rounded(move || px(look.with(|l| l.radius_small)))
            .bg(move || look.with(|l| l.primary_bg_translucent))
            .border(px(1.0))
            .border_color(move || look.with(|l| l.primary_accent))
            .child(
                view()
                    .size(px(10.0))
                    .rounded(px(5.0))
                    .bg(move || look.with(|l| l.primary_accent)),
            )
            .child(
                view()
                    .gap(px(7.0))
                    .pt(px(2.0))
                    .child(bar(116.0, 6.0, false, look))
                    .child(bar(84.0, 6.0, false, look)),
            )
            .into_element(),
        "columns2" => view()
            .flex_row()
            .gap(px(10.0))
            .child(
                view()
                    .flex_1()
                    .gap(px(8.0))
                    .child(bar(66.0, 6.0, false, look))
                    .child(bar(54.0, 6.0, false, look))
                    .child(bar(60.0, 6.0, false, look)),
            )
            .child(
                view()
                    .flex_1()
                    .gap(px(8.0))
                    .child(bar(60.0, 6.0, false, look))
                    .child(bar(68.0, 6.0, false, look))
                    .child(bar(42.0, 6.0, false, look)),
            )
            .into_element(),
        "columns3" => view()
            .flex_row()
            .gap(px(8.0))
            .child(
                view()
                    .flex_1()
                    .gap(px(7.0))
                    .child(bar(42.0, 6.0, false, look))
                    .child(bar(36.0, 6.0, false, look))
                    .child(bar(40.0, 6.0, false, look)),
            )
            .child(
                view()
                    .flex_1()
                    .gap(px(7.0))
                    .child(bar(38.0, 6.0, false, look))
                    .child(bar(44.0, 6.0, false, look))
                    .child(bar(32.0, 6.0, false, look)),
            )
            .child(
                view()
                    .flex_1()
                    .gap(px(7.0))
                    .child(bar(44.0, 6.0, false, look))
                    .child(bar(34.0, 6.0, false, look))
                    .child(bar(38.0, 6.0, false, look)),
            )
            .into_element(),
        "toggle" => view()
            .gap(px(8.0))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .child(glyph(EditorIcon::ToggleChevron, 12.0, move || {
                        look.with(|l| l.text_muted)
                    }))
                    .child(bar(110.0, 6.0, true, look)),
            )
            .child(
                view()
                    .pl(px(18.0))
                    .gap(px(8.0))
                    .child(bar(130.0, 6.0, false, look))
                    .child(bar(96.0, 6.0, false, look)),
            )
            .into_element(),
        "divider" => view()
            .gap(px(10.0))
            .child(bar(140.0, 6.0, false, look))
            .child(view().h(px(1.0)).bg(move || look.with(|l| l.border)))
            .child(bar(112.0, 6.0, false, look))
            .into_element(),
        "table" => {
            let mut tbl = view()
                .border(px(1.0))
                .border_color(move || look.with(|l| l.border))
                .rounded(move || px(look.with(|l| l.radius_small)))
                .overflow_hidden();
            for r in 0..3usize {
                let mut row_v = view()
                    .flex_row()
                    .border_t(px(if r > 0 { 1.0 } else { 0.0 }))
                    .border_color(move || look.with(|l| l.border))
                    .bg(move || {
                        if r == 0 {
                            look.with(|l| l.surface_panel_alt)
                        } else {
                            Hsla::default()
                        }
                    });
                for c in 0..3usize {
                    row_v = row_v.child(
                        view()
                            .flex_1()
                            .p(px(6.0))
                            .border_l(px(if c > 0 { 1.0 } else { 0.0 }))
                            .border_color(move || look.with(|l| l.border))
                            .child(bar(28.0, 6.0, r == 0, look)),
                    );
                }
                tbl = tbl.child(row_v);
            }
            tbl.into_element()
        }
        "image" => view()
            .h(px(68.0))
            .rounded(move || px(look.with(|l| l.radius_small)))
            .border(px(1.0))
            .border_color(move || look.with(|l| l.border))
            .bg(move || look.with(|l| l.surface_panel_alt))
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .child(glyph(EditorIcon::Image, 22.0, move || {
                look.with(|l| l.text_muted)
            }))
            .child(bar(72.0, 5.0, false, look))
            .into_element(),
        _ => view()
            .gap(px(8.0))
            .child(bar(150.0, 6.0, false, look))
            .child(bar(132.0, 6.0, false, look))
            .child(bar(90.0, 6.0, false, look))
            .into_element(),
    }
}

/// Props for [`SlashMenu`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct SlashMenuProps {}

/// Grouped `/` slash block insertion popup with keyboard-synced scrolling, pointer hover highlight,
/// [`IconTile`]s, and desktop [`BlockSample`] preview pane.
#[component]
pub fn SlashMenu(_props: SlashMenuProps) -> impl IntoElement {
    let Some(ctx) = use_context::<BlockEditorContext>() else {
        return view().into_element();
    };
    let ctrl = ctx.ctrl;
    let look = ctx.look;
    let desktop = is_desktop();

    let scroll_ref = element_ref();
    let scrolled_y = Rc::new(Cell::new(0.0_f32));

    let items = computed({
        let ctrl = ctrl.clone();
        move || ctrl.filtered_items()
    });

    // Keep the keyboard-selected row visible in the scroll viewport.
    {
        let scrolled_y = scrolled_y.clone();
        effect(move || {
            let list = items.get();
            let idx = ctrl.slash.index.get();
            if list.is_empty() {
                return;
            }
            let clamped = idx.min(list.len() - 1);
            let top = row_top(&list, clamped);
            let bottom = top + ROW_HEIGHT;
            let cur = scrolled_y.get();
            let mut next = cur;
            if clamped == 0 {
                next = 0.0;
            } else if top < cur {
                next = (top - GROUP_HEADING_HEIGHT).max(0.0);
            } else if bottom > cur + MENU_HEIGHT {
                next = bottom - MENU_HEIGHT + 6.0;
            }
            if (next - cur).abs() > 0.5 {
                scrolled_y.set(next);
                scroll_ref.scroll_to(point(px(0.0), px(next)), false);
            }
        });
    }

    let list_card = popup_card(look)
        .test_id("slash-menu")
        .role(AccessibilityRole::List)
        .label("Blocks")
        .w(px(MENU_WIDTH))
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
                        .max_h(px(MENU_HEIGHT))
                        .on_scroll(move |e: &ScrollEvent| scrolled_y.set(e.offset.y.0))
                        .child(each(
                            move || {
                                let list = items.get();
                                let mut keyed = Vec::with_capacity(list.len());
                                for (idx, desc) in list.iter().enumerate() {
                                    keyed.push((idx, *desc, starts_group(&list, idx)));
                                }
                                keyed
                            },
                            |(_, desc, _)| desc.id,
                            move |entry, _| {
                                let (_, desc, _) = entry.get_untracked();
                                let ctrl_hover = ctrl.clone();
                                let ctrl_pick = ctrl.clone();
                                let kind: BlockKind = desc.kind;
                                let selected = computed({
                                    let ctrl = ctrl.clone();
                                    move || ctrl.slash.index.get() == entry.get().0
                                });

                                view()
                                    .on_mouse_move(move |e: &MouseEvent| {
                                        let idx = entry.get_untracked().0;
                                        if ctrl_hover.slash.index.get_untracked() != idx {
                                            ctrl_hover.hover(idx, e.page_position);
                                        }
                                    })
                                    .child(when(
                                        move || entry.get().2,
                                        move || {
                                            text(desc.group.label().to_ascii_uppercase())
                                                .h(px(GROUP_HEADING_HEIGHT))
                                                .px(move || px(look.with(|l| l.inset2)))
                                                .pt(move || px(look.with(|l| l.inset2)))
                                                .typography(move || {
                                                    look.with(|l| l.text_label_bold.clone())
                                                })
                                                .text_color(move || look.with(|l| l.text_muted))
                                        },
                                    ))
                                    .child(
                                        nsh_base::button()
                                            .role(AccessibilityRole::Option)
                                            .selected(move || selected.get())
                                            .accessibility_label(desc.title)
                                            .on_press(move || {
                                                ctrl_pick.pick(kind);
                                            })
                                            .h(px(ROW_HEIGHT))
                                            .flex_row()
                                            .items_center()
                                            .gap(move || px(look.with(|l| l.gap3)))
                                            .px(move || px(look.with(|l| l.inset1)))
                                            .rounded(move || px(look.with(|l| l.radius_default)))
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
                                            .child(icon_tile().icon(desc.icon.shared_uri()))
                                            .child(
                                                view()
                                                    .flex_1()
                                                    .gap(px(1.0))
                                                    .child(
                                                        text(desc.title)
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
                                                    .child(
                                                        text(desc.hint)
                                                            .typography(move || {
                                                                look.with(|l| l.text_small.clone())
                                                            })
                                                            .text_color(move || {
                                                                look.with(|l| l.text_muted)
                                                            })
                                                            .number_of_lines(1u32),
                                                    ),
                                            ),
                                    )
                            },
                        ))
                }
            })
            .otherwise(move || {
                text("No blocks match")
                    .p(move || px(look.with(|l| l.inset3)))
                    .typography(move || look.with(|l| l.text_regular.clone()))
                    .text_color(move || look.with(|l| l.text_muted))
            }),
        );

    let active_item = computed({
        let ctrl = ctrl.clone();
        move || {
            let list = items.get();
            if list.is_empty() {
                None
            } else {
                let idx = ctrl.slash.index.get().min(list.len() - 1);
                Some(list[idx])
            }
        }
    });

    let preview_card = when(
        move || desktop && active_item.get().is_some(),
        move || {
            popup_card(look)
                .test_id("slash-preview")
                .w(px(PREVIEW_WIDTH))
                .p(move || px(look.with(|l| l.inset4)))
                .gap(move || px(look.with(|l| l.gap3)))
                .child(
                    view()
                        .h(px(84.0))
                        .justify_center()
                        .child(block_sample().block_id(move || {
                            SharedString::new_static(active_item.get().map_or("text", |b| b.id))
                        })),
                )
                .child(
                    text(move || {
                        SharedString::new_static(active_item.get().map_or("", |b| b.hint))
                    })
                    .typography(move || look.with(|l| l.text_small.clone()))
                    .text_color(move || look.with(|l| l.text_muted)),
                )
        },
    );

    view()
        .flex_row()
        .items_start()
        .gap(move || px(look.with(|l| l.gap2)))
        .pointer_events(PointerEvents::BoxNone)
        .translate_x(move || px(ctrl.slash.shift.get()))
        .child(list_card)
        .child(preview_card)
        .into_element()
}
