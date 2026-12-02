//! Tinto's `Button` in a Rust view, headless: its height, padding, radius and fills come from
//! [`TintoLookProvider`](tinto_components::theme::TintoLookProvider) (defaulting to clean legible
//! neutral defaults), its slots and icons show as their props say, presses reach `on_press`
//! unless it is disabled, and swapping the active `TintoLookProvider` resizes and recolors it in
//! place.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use std::sync::Arc;

use nsh_core::Color;
use nsh_core::color::{Hsla, rgb};
use nsh_core::element::{Root, set_look_provider};
use nsh_core::prelude::*;
use nsh_engine::App;
use tinto_components::button::{ButtonLook, ButtonQuery, ButtonVariant, button};
use tinto_components::theme::{ComponentSize, TintoLookProvider};
use support::{Running, Screen};

struct TouchSkyProvider;

impl TintoLookProvider for TouchSkyProvider {
    fn button(&self, query: ButtonQuery) -> ButtonLook {
        let mut look = ButtonLook::neutral_default(query);
        look.height = match query.size {
            ComponentSize::Small => 40.0,
            ComponentSize::Default => 48.0,
            ComponentSize::Large => 56.0,
        };
        if query.variant == ButtonVariant::Primary && !query.disabled {
            look.bg = rgb(0x075e8e).into();
        }
        look
    }
}

#[component]
fn Buttons() -> impl IntoElement {
    let presses = signal(0_u32);
    let count = move || presses.update(|n| *n += 1);
    view()
        .items_start()
        .gap_2()
        .child(
            button()
                .text("Save")
                .variant(ButtonVariant::Primary)
                .on_press(count),
        )
        .child(button().text("Small").size(ComponentSize::Small))
        .child(
            button()
                .text("Large")
                .size(ComponentSize::Large)
                .outlined(true),
        )
        .child(button().text("Quiet").variant(ButtonVariant::Ghost))
        .child(button().text("Off").disabled(true).on_press(count))
        .child(
            button()
                .text("Inbox")
                .icon_left(text("+"))
                .show_slot_right(true)
                .slot_right(text("3")),
        )
        .child(
            button()
                .text("Plain")
                .icon_left(text("x"))
                .show_left_icon(false)
                .slot_left(text("y")),
        )
        .child(button().text("Touch").on_press(|| {
            set_look_provider::<dyn TintoLookProvider>(Arc::new(TouchSkyProvider));
        }))
        .child(text(move || format!("presses {}", presses.get())))
}

fn start() -> Running {
    let mut app = Running::start(App::Rust(Root::of::<Buttons>()));
    assert!(app.wait(|s| {
        s.pressable("Touch")
            .is_some_and(|id| s.frames.contains_key(&id))
    }));
    app
}

fn frame(screen: &Screen, label: &str) -> (f32, f32) {
    let id = screen.button(label).expect(label);
    *screen.frames.get(&id).expect("laid out")
}

fn fill(screen: &Screen, label: &str) -> Color {
    let id = screen.button(label).expect(label);
    screen.styles.get(&id).expect("styled").background_color
}

#[test]
fn a_buttons_size_and_look_come_from_its_look_provider() {
    let app = start();
    let screen = &app.screen;
    let small_look = ButtonLook::neutral_default(ButtonQuery {
        size: ComponentSize::Small,
        ..ButtonQuery::default()
    });
    let primary_look = ButtonLook::neutral_default(ButtonQuery {
        variant: ButtonVariant::Primary,
        ..ButtonQuery::default()
    });
    let large_outlined = ButtonLook::neutral_default(ButtonQuery {
        size: ComponentSize::Large,
        outlined: true,
        ..ButtonQuery::default()
    });
    let disabled_look = ButtonLook::neutral_default(ButtonQuery {
        disabled: true,
        ..ButtonQuery::default()
    });

    assert_eq!(frame(screen, "Small").1, small_look.height);
    assert_eq!(frame(screen, "Save").1, primary_look.height);
    assert_eq!(frame(screen, "Large").1, large_outlined.height);

    let save = screen.button("Save").unwrap();
    assert_eq!(
        screen.pressable("Save"),
        Some(save),
        "the button's root takes the presses"
    );
    let label = screen.text_node("Save").unwrap();
    let (width, _) = frame(screen, "Save");
    let label_width = screen.frames.get(&label).unwrap().0;
    assert_eq!(width, label_width + 2.0 * primary_look.inset);

    let style = screen.styles.get(&save).unwrap();
    assert_eq!(style.border_radius.0, primary_look.radius);
    assert_eq!(fill(screen, "Save"), Color::from(primary_look.bg));
    assert_eq!(fill(screen, "Small"), Color::from(small_look.bg));
    assert_eq!(
        fill(screen, "Quiet"),
        Color::from(Hsla::default()),
        "a ghost button has no fill at rest"
    );
    assert_eq!(fill(screen, "Off"), Color::from(disabled_look.bg));

    let large = screen.styles.get(&screen.button("Large").unwrap()).unwrap();
    assert_eq!(large.borders.widths.top.0, large_outlined.border_width);
    assert_eq!(large.borders.colors[0], Color::from(large_outlined.border));
    assert_eq!(style.borders.widths.top.0, 0.0, "not outlined");
}

#[test]
fn icons_and_slots_show_as_their_props_say() {
    let app = start();
    let shown = app.screen.shown();
    assert!(shown.contains(&"+".to_string()), "{shown:?}");
    assert!(shown.contains(&"3".to_string()), "{shown:?}");
    assert!(!shown.contains(&"x".to_string()), "{shown:?}");
    assert!(!shown.contains(&"y".to_string()), "{shown:?}");
    let default_adornment = ButtonLook::default().adornment;
    let plus = app.screen.text_node("+").unwrap();
    let holder = *app.screen.parents.get(&plus).unwrap();
    assert_eq!(
        app.screen.frames.get(&holder),
        Some(&(default_adornment, default_adornment))
    );
}

#[test]
fn presses_reach_on_press_unless_disabled() {
    let mut app = start();
    app.press("Save");
    assert!(
        app.wait(|s| s.text_node("presses 1").is_some()),
        "{:?}",
        app.screen.shown()
    );
    let off = app.screen.button("Off").unwrap();
    assert!(app.screen.pressable("Off").is_none());
    app.press_node(off);
    app.press("Save");
    assert!(
        app.wait(|s| s.text_node("presses 2").is_some()),
        "{:?}",
        app.screen.shown()
    );
    assert!(
        app.screen.text_node("presses 3").is_none(),
        "the disabled button took a press"
    );
}

#[test]
fn swapping_the_look_provider_resizes_and_recolors_buttons_in_place() {
    let mut app = start();
    let save = app.screen.button("Save").unwrap();
    app.press("Touch");
    assert!(app.wait(|s| s.frames.get(&save).is_some_and(|f| f.1 == 48.0)));
    assert_eq!(app.screen.button("Save"), Some(save));
    assert_eq!(frame(&app.screen, "Small").1, 40.0);
    assert!(app.wait(|s| fill(s, "Save") == Color::from(Hsla::from(rgb(0x075e8e)))));
}
