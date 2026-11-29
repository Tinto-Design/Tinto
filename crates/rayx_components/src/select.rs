//! `Select`: RayX's cross-platform non-editable dropdown selector, built on `nsh/base`'s
//! [`Select`](nsh_base::Select).
//!
//! `nsh/base`'s `Select` owns the behavior: controlled and uncontrolled value state, anchored
//! desktop popups and touch bottom sheets, keyboard navigation
//! (Up/Down/Home/End/PageUp/PageDown/Return/Space/Escape/Tab), typeahead on the trigger and open
//! list, optional in-popup search, optional clear button, grouped sections, and combobox/listbox
//! accessibility roles. This component gives it a non-editable button trigger and RayX's look from
//! RayX's theme roles only, so light/dark modes, accents, density, and custom themes apply
//! automatically across desktop, mobile, and web.

pub use nsh_base::SelectValue;
use nsh_base::{SelectEntry, SelectEvent as BaseSelectEvent, SelectGroup, SelectItem};
use nsh_core::element::Typography;
use nsh_core::prelude::*;

use crate::theme::roles::{
    BORDER_WIDTH_FOCUS_RING, BORDER_WIDTH_OUTLINE, INTENT_NEUTRAL_BG, INTENT_NEUTRAL_BG_HOVER,
    INTENT_NEUTRAL_TEXT, INTENT_NEUTRAL_TEXT_MUTED, INTERACTION_DISABLED_BG,
    INTERACTION_DISABLED_BORDER, INTERACTION_DISABLED_FG, INTERACTION_FOCUS_RING, SURFACE_BORDER,
    SURFACE_BORDER_MUTED, SURFACE_PANEL1,
};
use crate::theme::{ComponentSize, value};

/// One selectable option in a [`Select`].
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct SelectOption {
    /// Stable option value compared against `value` and emitted in `onChange`.
    pub value: SharedString,
    /// Label text displayed for this option in the trigger and popup list.
    pub label: SharedString,
    /// Optional section header grouping adjacent options in the popup list.
    #[prop(skip_none)]
    pub group: Option<SharedString>,
    /// Disables this individual option so it cannot be chosen.
    #[prop(default)]
    pub disabled: bool,
}

impl SelectOption {
    /// Creates an enabled option with `value` and `label`.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            group: None,
            disabled: false,
        }
    }

    /// Assigns this option to a named section header.
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// Marks this option as disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// The props of [`Select`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct SelectProps {
    /// The selectable options, in order.
    #[prop(default)]
    pub items: Prop<Vec<SelectOption>>,
    /// Controlled selected option value (`null` for none); omit to let the select manage its own
    /// selection.
    #[prop(default)]
    pub value: Prop<SelectValue>,
    /// Initial selected option value when `value` is not set.
    pub default_value: Prop<Option<SharedString>>,
    /// Placeholder text displayed in the trigger when no option is selected.
    pub placeholder: Prop<Option<SharedString>>,
    /// The control's size: `small` for dense toolbars, `default` for standard forms, `large` for
    /// touch layouts.
    #[prop(default)]
    pub size: Prop<ComponentSize>,
    /// Displays a search field inside the popup to filter options by label (default `false`).
    #[prop(default)]
    pub searchable: Prop<bool>,
    /// Displays a clear button while an option is selected (default `false`).
    #[prop(default)]
    pub cleanable: Prop<bool>,
    /// Disables the select so it cannot open, focus, or change selection.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Accessible name read by screen readers (e.g. `"Item size"`).
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Preferred side of the trigger where the desktop popup opens (default `"bottom"`).
    #[prop(default)]
    pub placement: Prop<Placement>,
    /// Cross-axis alignment of the desktop popup relative to the trigger (default `"start"`).
    #[prop(default = Align::Start)]
    pub align: Prop<Align>,
    /// Message shown inside the popup when no option matches or the list is empty.
    pub empty_label: Prop<Option<SharedString>>,
}

/// The events of [`Select`].
#[derive(Debug, Clone, PartialEq, Event)]
pub enum SelectEvent {
    /// The selected value changed (`None` / `null` when cleared).
    #[args(value)]
    Change(Option<SharedString>),
    /// The popup opened (`true`) or closed (`false`).
    #[args(open)]
    OpenChange(bool),
}

/// A cross-platform non-editable dropdown selector for choosing a single option from a list.
///
/// Built on `nsh/base`'s `Select` with a button trigger (no text input) and styled exclusively
/// from RayX's theme roles so light/dark modes, accents, density, and custom themes apply across
/// desktop, mobile, and web.
///
/// # Rust
///
/// ```no_run
/// use nsh_core::prelude::*;
/// use rayx_components::select::{SelectOption, SelectValue, select};
///
/// let selected = signal(Some(SharedString::new_static("md")));
/// let _ = select()
///     .items(vec![
///         SelectOption::new("sm", "Small"),
///         SelectOption::new("md", "Medium"),
///         SelectOption::new("lg", "Large"),
///     ])
///     .value(move || SelectValue::Controlled(selected.get()))
///     .on_change(move |next: &Option<SharedString>| selected.set(next.clone()));
/// ```
#[component]
pub fn Select(props: SelectProps, cx: Scope<SelectEvent>) -> impl IntoElement {
    let look = computed(move || Look::of(props.size.get(), props.disabled.get()));
    let own_value = signal(props.default_value.get_untracked());
    let current_value = computed(move || match props.value.get() {
        SelectValue::Uncontrolled => own_value.get(),
        SelectValue::Controlled(v) => v,
    });
    let chosen_label = computed(move || {
        let current = current_value.get()?;
        props.items.with(|list| {
            list.iter()
                .find(|item| item.value == current)
                .map(|item| item.label.clone())
        })
    });
    let has_clear = computed(move || props.cleanable.get() && current_value.with(Option::is_some));

    let select_items = computed(move || {
        props.items.with(|list| {
            list.iter()
                .map(|item| {
                    let mut entry = SelectItem::new(item.value.clone(), item.label.clone())
                        .disabled(item.disabled);
                    if let Some(group) = &item.group {
                        entry = entry.group(group.clone());
                    }
                    entry
                })
                .collect::<Vec<_>>()
        })
    });

    let trigger = view()
        .flex_row()
        .items_center()
        .justify_between()
        .h(move || px(look.with(|l| l.height)))
        .px(move || px(look.with(|l| l.inset)))
        .gap(move || px(look.with(|l| l.gap)))
        .rounded(move || px(look.with(|l| l.radius)))
        .bg(move || look.with(|l| l.bg))
        .border(move || px(look.with(|l| l.border_width)))
        .border_color(move || look.with(|l| l.border))
        .transition_colors()
        .duration(120.0_f32)
        .ease_out()
        .hover(|s| s.bg(move || look.with(|l| l.bg_hover)))
        .focus_visible(|s| {
            s.outline(move || px(look.with(|l| l.ring_width)))
                .outline_color(move || look.with(|l| l.ring))
        })
        .child(
            text(move || {
                chosen_label
                    .get()
                    .or_else(|| props.placeholder.get())
                    .unwrap_or_default()
            })
            .flex_1()
            .min_w(px(0.0))
            .number_of_lines(1u32)
            .text_color(move || {
                look.with(|l| {
                    if props.disabled.get() {
                        l.fg_disabled
                    } else if chosen_label.with(Option::is_some) {
                        l.fg
                    } else {
                        l.fg_muted
                    }
                })
            })
            .typography(move || look.with(|l| l.text.clone())),
        )
        .child(when(
            move || has_clear.get(),
            move || view().w(px(14.0)).flex_shrink_0(),
        ))
        .child(
            text("▾")
                .flex_shrink_0()
                .text_color(move || {
                    look.with(|l| {
                        if props.disabled.get() {
                            l.fg_disabled
                        } else {
                            l.fg_muted
                        }
                    })
                })
                .typography(move || look.with(|l| l.text.clone())),
        );

    nsh_base::select()
        .relative()
        .items(select_items)
        .value(props.value)
        .default_value(props.default_value)
        .placeholder(props.placeholder)
        .searchable(props.searchable)
        .cleanable(props.cleanable)
        .disabled(props.disabled)
        .accessibility_label(props.accessibility_label)
        .placement(props.placement)
        .align(props.align)
        .offset(px(4.0))
        .on_change(move |next: &Option<SharedString>| {
            if props.value.get_untracked() == SelectValue::Uncontrolled {
                own_value.set(next.clone());
            }
            cx.emit(SelectEvent::Change(next.clone()));
        })
        .on_open_change(move |event: &BaseSelectEvent| {
            if let BaseSelectEvent::OpenChange(open, _) = event {
                cx.emit(SelectEvent::OpenChange(*open));
            }
        })
        .trigger(trigger)
        .popup_style(move |s| {
            let l = look.get();
            s.p(px(4.0))
                .rounded(px(l.radius))
                .border(px(l.border_width))
                .border_color(l.popup_border)
                .bg(l.popup_bg)
                .shadow_md()
        })
        .popup_starting_class("opacity-0 -translate-y-1")
        .popup_ending_class("opacity-0")
        .popup_class("transition-all duration-120 ease-out")
        .backdrop_class("bg-black/40")
        .search_style(move |s| {
            let l = look.get();
            s.h(px(l.height))
                .px(px(l.inset))
                .mb(px(4.0))
                .rounded(px(l.inner_radius))
                .border(px(l.border_width))
                .border_color(l.border)
                .bg(l.bg)
                .text_color(l.fg)
                .placeholder_color(l.fg_muted)
                .typography(l.text)
        })
        .group_style(move |s| {
            let l = look.get();
            s.px(px(l.inset)).py(px(4.0))
        })
        .item_class(
            "group rounded-small focus:bg-intent-neutral-bg-hover selected:bg-intent-primary-bg-selected disabled:opacity-50",
        )
        .item_style(move |s| {
            let l = look.get();
            s.px(px(l.inset))
                .py(px(l.item_py))
                .rounded(px(l.inner_radius))
                .text_color(l.fg)
                .typography(l.text)
        })
        .clear_button_style(move |s| {
            let l = look.get();
            s.absolute()
                .right(px(l.inset + 14.0))
                .top(px(0.0))
                .bottom(px(0.0))
                .justify_center()
                .items_center()
                .px(px(2.0))
        })
        .clear_button(
            text("×")
                .text_color(move || look.with(|l| l.fg_muted))
                .typography(move || look.with(|l| l.text.clone())),
        )
        .empty(
            view().px(px(8.0)).py(px(6.0)).child(
                text(move || {
                    props
                        .empty_label
                        .get()
                        .unwrap_or_else(|| SharedString::new_static("No options"))
                })
                .text_color(move || look.with(|l| l.fg_muted))
                .typography(move || look.with(|l| l.text.clone())),
            ),
        )
        .render_group(move |group: &SelectGroup| {
            text(group.title.clone())
                .number_of_lines(1u32)
                .text_color(move || look.with(|l| l.fg_muted))
                .typography(move || look.with(|l| l.text_group.clone()))
        })
        .render_item(move |entry: &SelectEntry| {
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(text(entry.title.clone()).flex_1().number_of_lines(1u32))
                .child(text("✓").app_class("opacity-0 group-selected:opacity-100"))
        })
}

#[derive(Debug, Clone, PartialEq)]
struct Look {
    bg: Hsla,
    bg_hover: Hsla,
    border: Hsla,
    popup_bg: Hsla,
    popup_border: Hsla,
    fg: Hsla,
    fg_muted: Hsla,
    fg_disabled: Hsla,
    border_width: f32,
    ring: Hsla,
    ring_width: f32,
    height: f32,
    inset: f32,
    item_py: f32,
    gap: f32,
    radius: f32,
    inner_radius: f32,
    text: Typography,
    text_group: Typography,
}

impl Look {
    fn of(size: ComponentSize, disabled: bool) -> Self {
        let sizes = size.roles();
        let level = sizes.level(5);
        let bg = if disabled {
            value(INTERACTION_DISABLED_BG)
        } else {
            value(INTENT_NEUTRAL_BG)
        };
        let bg_hover = if disabled {
            value(INTERACTION_DISABLED_BG)
        } else {
            value(INTENT_NEUTRAL_BG_HOVER)
        };
        let border = if disabled {
            value(INTERACTION_DISABLED_BORDER)
        } else {
            value(SURFACE_BORDER_MUTED)
        };
        let fg = if disabled {
            value(INTERACTION_DISABLED_FG)
        } else {
            value(INTENT_NEUTRAL_TEXT)
        };
        let item_py = match size {
            ComponentSize::Small => 4.0,
            ComponentSize::Default => 6.0,
            ComponentSize::Large => 8.0,
        };
        Self {
            bg,
            bg_hover,
            border,
            popup_bg: value(SURFACE_PANEL1),
            popup_border: value(SURFACE_BORDER),
            fg,
            fg_muted: value(INTENT_NEUTRAL_TEXT_MUTED),
            fg_disabled: value(INTERACTION_DISABLED_FG),
            border_width: value(BORDER_WIDTH_OUTLINE),
            ring: value(INTERACTION_FOCUS_RING),
            ring_width: value(BORDER_WIDTH_FOCUS_RING),
            height: value(level.height),
            inset: value(level.inset),
            item_py,
            gap: value(sizes.content).min(6.0),
            radius: value(sizes.radius),
            inner_radius: value(sizes.radius_inner),
            text: value(sizes.text.title1_regular),
            text_group: value(sizes.text.title1_bold),
        }
    }
}
