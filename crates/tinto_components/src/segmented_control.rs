//! `SegmentedControl`: Tinto's cross-platform segmented selector, built on `nsh/base`'s [`Tabs`]
//! and [`Tab`].
//!
//! `nsh/base`'s `Tabs` owns the behavior: roving keyboard focus (Left/Right arrows, Home/End),
//! tablist/tab accessibility roles, selected state, disabled state, and the native spring-animated
//! selection indicator (`View::follow`). This component gives it Tinto's look from Tinto's theme
//! roles only, so light/dark modes, accents, density, and custom themes apply automatically on
//! macOS, Windows, Linux, iOS, Android, and web.

use nsh_core::element::{Typography, each};
use nsh_core::geometry::Axis;
use nsh_core::prelude::*;

use crate::theme::{ComponentSize, neutral, use_tinto_look};

/// One segment option in a [`SegmentedControl`].
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct SegmentedItem {
    /// Stable value identifier compared against `value` and emitted in `onChange`.
    pub value: SharedString,
    /// Label text displayed inside the segment.
    pub label: SharedString,
    /// Optional short count or badge shown beside the label.
    #[prop(skip_none)]
    pub badge: Option<SharedString>,
    /// Disables this individual segment so it cannot be selected.
    #[prop(default)]
    pub disabled: bool,
    /// Accessible name read by screen readers when different from `label`.
    #[prop(skip_none)]
    pub accessibility_label: Option<SharedString>,
}

impl SegmentedItem {
    /// Creates an enabled segment with `value` and `label`.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            badge: None,
            disabled: false,
            accessibility_label: None,
        }
    }

    /// Sets a short badge or count displayed beside the label.
    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    /// Marks this segment as disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets an explicit accessible name for screen readers.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

/// The props of [`SegmentedControl`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct SegmentedControlProps {
    /// The segments to display, in order.
    #[prop(default)]
    pub items: Prop<Vec<SegmentedItem>>,
    /// The `value` of the currently selected segment.
    #[prop(default)]
    pub value: Prop<SharedString>,
    /// The control's size: `small` for dense toolbars, `default` for standard headers, `large`
    /// for touch layouts.
    #[prop(default)]
    pub size: Prop<ComponentSize>,
    /// Disables the entire control so no segment can be selected.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Accessible name for the segment list (e.g. `"Filter by kind"`).
    pub accessibility_label: Prop<Option<SharedString>>,
}

/// The events of [`SegmentedControl`].
#[derive(Debug, Clone, PartialEq, Event)]
pub enum SegmentedControlEvent {
    /// The user selected another segment (by pointer, touch, or Left/Right/Home/End keys).
    #[args(value)]
    Change(SharedString),
}

/// A cross-platform segmented control for switching between mutually exclusive views or filters.
///
/// Built on `nsh/base`'s `Tabs` and `Tab`, with a spring-animated selection indicator, horizontal
/// scroll-safe flex layout (`flex_shrink_0`), and keyboard Left/Right/Home/End navigation.
///
/// # Rust
///
/// ```no_run
/// use nsh_core::prelude::*;
/// use tinto_components::segmented_control::{SegmentedItem, segmented_control};
///
/// let selected = signal(SharedString::new_static("all"));
/// let _ = segmented_control()
///     .items(vec![
///         SegmentedItem::new("all", "All"),
///         SegmentedItem::new("icons", "Icons"),
///     ])
///     .value(selected)
///     .on_change(move |next: &SharedString| selected.set(next.clone()));
/// ```
#[component]
pub fn SegmentedControl(
    props: SegmentedControlProps,
    cx: Scope<SegmentedControlEvent>,
) -> impl IntoElement {
    let look = computed(move || {
        use_tinto_look().segmented_control(SegmentedControlQuery {
            size: props.size.get(),
            disabled: props.disabled.get(),
        })
    });

    nsh_base::tabs()
        .test_id("segmented-control")
        .orientation(Some(Axis::Horizontal))
        .accessibility_label(props.accessibility_label)
        // Keep the spring-animated indicator border-only (transparent fill) so it can never
        // occlude the active tab's label on any platform; the active Tab itself draws its own
        // pill background directly behind its text children.
        .indicator_style(move |s| {
            let l = look.get();
            s.top(px(l.inner_inset))
                .bottom(px(l.inner_inset))
                .rounded(px(l.inner_radius))
                .border(px(l.border_width))
                .border_color(l.indicator_border)
        })
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .h(move || px(look.with(|l| l.height)))
        .p(move || px(look.with(|l| l.inner_inset)))
        .gap(move || px(look.with(|l| l.item_gap)))
        .rounded(move || px(look.with(|l| l.radius)))
        .bg(move || look.with(|l| l.track_bg))
        .border(move || px(look.with(|l| l.border_width)))
        .border_color(move || look.with(|l| l.track_border))
        .child(each(
            props.items,
            |item| item.value.clone(),
            move |item, _| {
                let initial_value = item.with_untracked(|i| i.value.clone());
                let test_id = format!("segmented-item-{initial_value}");

                let is_selected = move || {
                    props
                        .value
                        .with(|current| item.with(|i| current.as_str() == i.value.as_str()))
                };
                let is_disabled = move || props.disabled.get() || item.with(|i| i.disabled);
                let label_color = move || {
                    look.with(|l| {
                        if is_disabled() {
                            l.fg_disabled
                        } else if is_selected() {
                            l.fg_selected
                        } else {
                            l.fg
                        }
                    })
                };

                nsh_base::tab()
                    .test_id(&test_id)
                    .selected(is_selected)
                    .disabled(is_disabled)
                    .accessibility_label(move || item.with(|i| i.accessibility_label.clone()))
                    .on_press(move || {
                        if props.disabled.get_untracked() || item.with_untracked(|i| i.disabled) {
                            return;
                        }
                        let target = item.with_untracked(|i| i.value.clone());
                        if props.value.with_untracked(|current| current != &target) {
                            cx.emit(SegmentedControlEvent::Change(target));
                        }
                    })
                    .flex_row()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .h(move || px(look.with(|l| l.inner_height)))
                    .px(move || px(look.with(|l| l.inset)))
                    .gap(move || px(look.with(|l| l.content_gap)))
                    .rounded(move || px(look.with(|l| l.inner_radius)))
                    .bg(move || {
                        if is_selected() {
                            look.with(|l| l.indicator_bg)
                        } else {
                            Hsla::default()
                        }
                    })
                    .text_color(label_color)
                    .typography(move || {
                        look.with(|l| {
                            if is_selected() {
                                l.text_selected.clone()
                            } else {
                                l.text.clone()
                            }
                        })
                    })
                    .transition_colors()
                    .duration(120.0_f32)
                    .ease_out()
                    .hover(|s| {
                        s.text_color(move || {
                            look.with(|l| {
                                if is_disabled() {
                                    l.fg_disabled
                                } else {
                                    l.fg_selected
                                }
                            })
                        })
                    })
                    .focus_visible(|s| {
                        s.outline(move || px(look.with(|l| l.ring_width)))
                            .outline_color(move || look.with(|l| l.ring))
                    })
                    .child(
                        text(move || item.with(|i| i.label.clone()))
                            .number_of_lines(1u32)
                            .text_color(label_color),
                    )
                    .child(when(
                        move || item.with(|i| i.badge.is_some()),
                        move || {
                            text(move || item.with(|i| i.badge.clone().unwrap_or_default()))
                                .number_of_lines(1u32)
                                .text_color(move || {
                                    look.with(|l| {
                                        if is_disabled() {
                                            l.fg_disabled
                                        } else {
                                            l.fg_muted
                                        }
                                    })
                                })
                        },
                    ))
            },
        ))
}

/// Style query passed to [`TintoLookProvider::segmented_control`](crate::theme::TintoLookProvider::segmented_control).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct SegmentedControlQuery {
    pub size: ComponentSize,
    pub disabled: bool,
}

impl SegmentedControlQuery {
    /// Total number of finite combinations (`3 sizes * 2 disabled`).
    pub const COUNT: usize = 6;

    /// Flat `O(1)` lookup table index (`0..6`).
    pub const fn index(self) -> usize {
        self.size.index() * 2 + self.disabled as usize
    }

    /// Reconstructs a query from its table index (`0..6`).
    pub const fn from_index(index: usize) -> Self {
        Self {
            size: ComponentSize::from_index(index / 2),
            disabled: !index.is_multiple_of(2),
        }
    }
}

/// Concrete visual values for a [`SegmentedControl`].
#[derive(Debug, Clone, PartialEq)]
pub struct SegmentedControlLook {
    pub track_bg: Hsla,
    pub track_border: Hsla,
    pub indicator_bg: Hsla,
    pub indicator_border: Hsla,
    pub fg: Hsla,
    pub fg_selected: Hsla,
    pub fg_muted: Hsla,
    pub fg_disabled: Hsla,
    pub border_width: f32,
    pub ring: Hsla,
    pub ring_width: f32,
    pub height: f32,
    pub inner_height: f32,
    pub inner_inset: f32,
    pub inset: f32,
    pub content_gap: f32,
    pub item_gap: f32,
    pub radius: f32,
    pub inner_radius: f32,
    pub text: Typography,
    pub text_selected: Typography,
}

impl Default for SegmentedControlLook {
    fn default() -> Self {
        Self::neutral_default(SegmentedControlQuery::default())
    }
}

impl SegmentedControlLook {
    /// Sensible neutral default look for `query` when no workspace look provider is installed.
    pub fn neutral_default(query: SegmentedControlQuery) -> Self {
        let (height, inner_height, inner_inset, inset, content_gap, item_gap, radius, inner_radius, text, text_selected) =
            match query.size {
                ComponentSize::Small => (
                    28.0,
                    22.0,
                    2.0,
                    8.0,
                    6.0,
                    2.0,
                    6.0,
                    4.0,
                    neutral::typo(12.0, 16.0, 400.0),
                    neutral::typo(12.0, 16.0, 600.0),
                ),
                ComponentSize::Default => (
                    32.0,
                    26.0,
                    2.0,
                    12.0,
                    6.0,
                    2.0,
                    6.0,
                    4.0,
                    neutral::typo(13.0, 18.0, 400.0),
                    neutral::typo(13.0, 18.0, 600.0),
                ),
                ComponentSize::Large => (
                    36.0,
                    30.0,
                    2.0,
                    14.0,
                    8.0,
                    4.0,
                    8.0,
                    6.0,
                    neutral::typo(14.0, 20.0, 400.0),
                    neutral::typo(14.0, 20.0, 600.0),
                ),
            };
        let track_bg = if query.disabled {
            neutral::disabled_bg()
        } else {
            neutral::neutral_bg()
        };
        let track_border = if query.disabled {
            neutral::disabled_border()
        } else {
            neutral::border_muted()
        };
        let indicator_bg = if query.disabled {
            neutral::neutral_bg_strong()
        } else {
            neutral::surface_panel1()
        };
        let indicator_border = if query.disabled {
            neutral::disabled_border()
        } else {
            neutral::border()
        };
        Self {
            track_bg,
            track_border,
            indicator_bg,
            indicator_border,
            fg: neutral::text_muted(),
            fg_selected: neutral::text(),
            fg_muted: neutral::text_muted(),
            fg_disabled: neutral::disabled_fg(),
            border_width: 1.0,
            ring: neutral::focus_ring(),
            ring_width: 2.0,
            height,
            inner_height,
            inner_inset,
            inset,
            content_gap,
            item_gap,
            radius,
            inner_radius,
            text,
            text_selected,
        }
    }

    /// Reads the active [`TintoLookProvider`](crate::theme::TintoLookProvider) for these props.
    pub fn of(size: ComponentSize, disabled: bool) -> Self {
        use_tinto_look().segmented_control(SegmentedControlQuery { size, disabled })
    }
}
