//! Tinto's `Button`'s slots, headless, in the running app: `slotLeft` and `slotRight` are marked
//! with Tinto's `Slot` in its view, and the button lays out exactly as before: a filled slot is a
//! box of the level's `adornment-size` height (and at least as wide) with the content centred,
//! an empty one or one its `show*` prop turns off is no node and takes no gap. The numbers are
//! those Tinto's default theme gives the roles on Desktop, measured before the slots were marked.
//! (Design mode, where an empty shown slot draws its box: `button_slots_design.rs`.)

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use nsh_core::element::Root;
use nsh_core::prelude::*;
use nsh_engine::App;
use support::{Running, Screen};
use tinto_components::button::button;
use tinto_components::theme::ComponentSize;

#[component]
fn Buttons() -> impl IntoElement {
    view()
        .items_start()
        .gap_2()
        .child(button().text("Plain"))
        .child(
            button()
                .text("Left")
                .show_slot_left(true)
                .slot_left(text("3")),
        )
        .child(
            button()
                .text("Right")
                .show_slot_right(true)
                .slot_right(text("4")),
        )
        .child(
            button()
                .text("Both")
                .show_slot_left(true)
                .slot_left(text("5"))
                .show_slot_right(true)
                .slot_right(text("6")),
        )
        .child(
            button()
                .text("Empty")
                .show_slot_left(true)
                .show_slot_right(true),
        )
        .child(button().text("Off").slot_left(text("7")))
        .child(
            button()
                .text("Small")
                .size(ComponentSize::Small)
                .show_slot_left(true)
                .slot_left(text("8")),
        )
}

fn start() -> Running {
    let mut app = Running::start(App::Rust(Root::of::<Buttons>()));
    assert!(app.wait(|s| {
        s.text_node("8")
            .is_some_and(|id| s.frames.contains_key(&id))
    }));
    app
}

/// The frame of the button labelled `label`, in the window: x, y, width, height.
fn button_frame(screen: &Screen, label: &str) -> (f32, f32, f32, f32) {
    let id = screen.button(label).expect(label);
    let (w, h) = screen.frames[&id];
    let (x, y) = screen.absolute(id);
    (x, y, w, h)
}

/// The frame of the box around the text `content`, in the window: x, y, width, height.
fn box_frame(screen: &Screen, content: &str) -> (f32, f32, f32, f32) {
    let id = screen.around(content).expect(content);
    let (w, h) = screen.frames[&id];
    let (x, y) = screen.absolute(id);
    (x, y, w, h)
}

#[test]
fn a_filled_slot_lays_the_button_out_with_adornment_dimensions() {
    let app = start();
    let s = &app.screen;
    let default_look = tinto_components::button::ButtonLook::default();
    let small_look = tinto_components::button::ButtonLook::neutral_default(
        tinto_components::button::ButtonQuery {
            size: ComponentSize::Small,
            ..Default::default()
        },
    );

    assert_eq!(button_frame(s, "Plain").3, default_look.height);
    assert_eq!(button_frame(s, "Left").3, default_look.height);
    assert_eq!(button_frame(s, "Right").3, default_look.height);
    assert_eq!(button_frame(s, "Both").3, default_look.height);
    assert_eq!(button_frame(s, "Small").3, small_look.height);

    // Each slot's box: the level's adornment-size square, its content centred in it.
    let (_, _, w3, h3) = box_frame(s, "3");
    assert_eq!((w3, h3), (default_look.adornment, default_look.adornment));
    let (_, _, w4, h4) = box_frame(s, "4");
    assert_eq!((w4, h4), (default_look.adornment, default_look.adornment));
    let (_, _, w5, h5) = box_frame(s, "5");
    assert_eq!((w5, h5), (default_look.adornment, default_look.adornment));
    let (_, _, w6, h6) = box_frame(s, "6");
    assert_eq!((w6, h6), (default_look.adornment, default_look.adornment));
    let (_, _, w8, h8) = box_frame(s, "8");
    assert_eq!((w8, h8), (small_look.adornment, small_look.adornment));

    // Left slot sits at inset, and label sits after slot + gap.
    let (x3, _, _, _) = box_frame(s, "3");
    assert_eq!(x3, default_look.inset);
    let (x_left, _, _, _) = s.text_frame("Left").unwrap();
    assert_eq!(
        x_left,
        default_look.inset + default_look.adornment + default_look.gap
    );
}

#[test]
fn an_empty_slot_or_one_its_show_prop_turns_off_is_no_node() {
    let app = start();
    let s = &app.screen;
    // `showSlotLeft` and `showSlotRight` on, nothing given: as a plain button.
    assert_eq!(button_frame(s, "Empty").2, button_frame(s, "Plain").2);
    let empty = s.button("Empty").unwrap();
    assert_eq!(s.children(empty), [s.text_node("Empty").unwrap()]);
    // Given, `showSlotLeft` off: not made.
    let off = s.button("Off").unwrap();
    assert_eq!(s.children(off), [s.text_node("Off").unwrap()]);
    assert!(s.text_node("7").is_none(), "{:?}", s.shown());
}
