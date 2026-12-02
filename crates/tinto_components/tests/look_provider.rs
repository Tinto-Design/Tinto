//! `tinto_components` look providers, sensible neutral `Default` looks, `AutoLayout` direct
//! token resolution, `ThemeScope` reactivity, and `look_schemas()` completeness.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use std::collections::BTreeSet;
use std::sync::Arc;

use nsh_core::color::{Hsla, rgb};
use nsh_core::element::description::SetDescription;
use nsh_core::element::{
    Root, ScopeModifiers, provide_look_provider, scope_tokens, set_look_provider,
};
use nsh_core::prelude::*;
use nsh_core::Color;
use nsh_engine::App;
use tinto_components::auto_layout::{
    AutoLayoutDirection, Look as AutoLayoutLook, SpacingGap, SpacingInset, auto_layout,
};
use tinto_components::button::{ButtonLook, ButtonQuery, ButtonVariant, button};
use tinto_components::combobox::{ComboboxLook, ComboboxQuery};
use tinto_components::dialog::DialogLook;
use tinto_components::hover_card::HoverCardLook;
use tinto_components::keymap_editor::KeymapEditorLook;
use tinto_components::menu::{
    MenuItemLook, MenuItemQuery, MenuItemVariant, MenuPopupLook, MenuSeparatorLook,
};
use tinto_components::segmented_control::{SegmentedControlLook, SegmentedControlQuery};
use tinto_components::select::{SelectLook, SelectQuery};
use tinto_components::slot::SlotLook;
use tinto_components::theme::{ComponentSize, TintoLookProvider, look_schemas};
use tinto_components::tree::{TreeLook, TreeQuery};
use support::Running;

#[test]
fn neutral_defaults_are_legible_and_non_zero() {
    for variant in ButtonVariant::ALL {
        for size in ComponentSize::ALL {
            for outlined in [false, true] {
                for disabled in [false, true] {
                    let q = ButtonQuery {
                        variant,
                        size,
                        outlined,
                        disabled,
                    };
                    let idx = q.index();
                    assert!(idx < ButtonQuery::COUNT);
                    assert_eq!(ButtonQuery::from_index(idx), q);

                    let look = ButtonLook::neutral_default(q);
                    assert!(look.height >= 28.0 && look.height <= 36.0, "{q:?}: {}", look.height);
                    assert!(look.radius >= 4.0, "{q:?}: {}", look.radius);
                    assert!(look.text.size.0 >= 12.0, "{q:?}: {:?}", look.text);
                }
            }
        }
    }

    for size in ComponentSize::ALL {
        for disabled in [false, true] {
            let sq = SelectQuery { size, disabled };
            assert_eq!(SelectQuery::from_index(sq.index()), sq);
            let sl = SelectLook::neutral_default(sq);
            assert!(sl.height >= 28.0 && sl.text.size.0 >= 12.0);

            let cq = ComboboxQuery { size, disabled };
            assert_eq!(ComboboxQuery::from_index(cq.index()), cq);
            let cl = ComboboxLook::neutral_default(cq);
            assert!(cl.height >= 28.0 && cl.text.size.0 >= 12.0);

            let sgq = SegmentedControlQuery { size, disabled };
            assert_eq!(SegmentedControlQuery::from_index(sgq.index()), sgq);
            let sgl = SegmentedControlLook::neutral_default(sgq);
            assert!(sgl.height >= 28.0 && sgl.text.size.0 >= 12.0);
        }

        let tq = TreeQuery { size };
        assert_eq!(TreeQuery::from_index(tq.index()), tq);
        let tl = TreeLook::neutral_default(tq);
        assert!(tl.row_height >= 24.0 && tl.text.size.0 >= 12.0);
    }

    for variant in MenuItemVariant::ALL {
        for disabled in [false, true] {
            let mq = MenuItemQuery { variant, disabled };
            assert_eq!(MenuItemQuery::from_index(mq.index()), mq);
            let ml = MenuItemLook::neutral_default(mq);
            assert!(ml.height >= 24.0 && ml.text.size.0 >= 12.0);
        }
    }

    let dialog = DialogLook::default();
    assert!(dialog.radius >= 6.0 && dialog.inset >= 12.0 && dialog.title_text.size.0 >= 13.0);
    let hover = HoverCardLook::default();
    assert!(hover.radius >= 4.0 && hover.inset >= 8.0);
    let menu = MenuPopupLook::default();
    assert!(menu.radius >= 4.0 && menu.border_width >= 1.0);
    let sep = MenuSeparatorLook::default();
    assert!(sep.thickness >= 1.0);
    let keymap = KeymapEditorLook::default();
    assert!(keymap.control_height >= 24.0 && keymap.row_height >= 28.0);
    let slot = SlotLook::default();
    assert!(slot.size >= 28.0 && slot.border_width >= 1.0);
}

#[test]
fn look_schemas_are_complete_and_exported_in_set_description() {
    let schemas = look_schemas();
    let names: BTreeSet<&str> = schemas.iter().map(|s| s.component.as_str()).collect();
    let expected: BTreeSet<&str> = [
        "Button",
        "Select",
        "Combobox",
        "Dialog",
        "HoverCard",
        "Menu",
        "MenuItem",
        "MenuSeparator",
        "SegmentedControl",
        "Tree",
        "KeymapEditor",
        "Slot",
    ]
    .into_iter()
    .collect();
    assert_eq!(names, expected);
    for schema in &schemas {
        assert_eq!(schema.library, tinto_components::SPECIFIER);
        assert!(!schema.fields.is_empty(), "{} has no fields", schema.component);
    }

    let desc = SetDescription::from(tinto_components::set());
    assert_eq!(desc.look_schemas.len(), schemas.len());
}

struct CustomLookProvider {
    primary_bg: Hsla,
    button_height: f32,
}

impl TintoLookProvider for CustomLookProvider {
    fn button(&self, query: ButtonQuery) -> ButtonLook {
        let mut look = ButtonLook::neutral_default(query);
        if query.variant == ButtonVariant::Primary {
            look.bg = self.primary_bg;
        }
        look.height = self.button_height;
        look
    }
}

/// Provider that reads `scope_tokens()` so `ThemeScope` modifier/patch overrides apply reactively.
struct ScopeAwareProvider;

impl TintoLookProvider for ScopeAwareProvider {
    fn button(&self, query: ButtonQuery) -> ButtonLook {
        let mut look = ButtonLook::neutral_default(query);
        let active = scope_tokens().unwrap_or_else(tokens);
        if let Some(bg) = active.color("brand-btn") {
            look.bg = bg;
        }
        look
    }
}

#[component]
fn CustomProviderView() -> impl IntoElement {
    let swapped = signal(false);
    view()
        .items_start()
        .child(
            button()
                .text("RootPrimary")
                .variant(ButtonVariant::Primary)
                .on_press(move || {
                    swapped.set(true);
                    set_look_provider::<dyn TintoLookProvider>(Arc::new(CustomLookProvider {
                        primary_bg: rgb(0x10b981).into(),
                        button_height: 44.0,
                    }));
                }),
        )
        .child(subtree_override())
        .child(text(move || format!("swapped={}", swapped.get())))
}

#[component]
fn SubtreeOverride() -> impl IntoElement {
    provide_look_provider::<dyn TintoLookProvider>(Arc::new(CustomLookProvider {
        primary_bg: rgb(0xf43f5e).into(),
        button_height: 38.0,
    }));
    button().text("SubPrimary").variant(ButtonVariant::Primary)
}

#[test]
fn custom_look_provider_injection_and_reactive_swap() {
    let initial = Arc::new(CustomLookProvider {
        primary_bg: rgb(0x7c3aed).into(),
        button_height: 36.0,
    });
    let root = Root::of::<CustomProviderView>().look_provider::<dyn TintoLookProvider>(initial);
    let mut app = Running::start(App::Rust(root));
    assert!(app.wait(|s| {
        s.button("RootPrimary")
            .is_some_and(|id| s.frames.contains_key(&id))
            && s.button("SubPrimary")
                .is_some_and(|id| s.frames.contains_key(&id))
    }));

    let root_btn = app.screen.button("RootPrimary").unwrap();
    let sub_btn = app.screen.button("SubPrimary").unwrap();
    assert_eq!(app.screen.frames[&root_btn].1, 36.0);
    assert_eq!(
        app.screen.styles[&root_btn].background_color,
        Color::from(Hsla::from(rgb(0x7c3aed)))
    );
    // Subtree provider overrides surface provider cleanly.
    assert_eq!(app.screen.frames[&sub_btn].1, 38.0);
    assert_eq!(
        app.screen.styles[&sub_btn].background_color,
        Color::from(Hsla::from(rgb(0xf43f5e)))
    );

    // Clicking swaps the surface provider reactively.
    app.press("RootPrimary");
    assert!(app.wait(|s| {
        s.text_node("swapped=true").is_some()
            && s.frames.get(&root_btn).is_some_and(|f| f.1 == 44.0)
            && s.styles
                .get(&root_btn)
                .is_some_and(|st| st.background_color == Color::from(Hsla::from(rgb(0x10b981))))
    }));
    // Subtree override remains unaffected.
    assert_eq!(app.screen.frames[&sub_btn].1, 38.0);
}

const SCOPE_THEME: &str = r##"{
  "tokens": {
    "brand-btn": { "kind": "color", "value": "#2563eb" },
    "gap3": { "kind": "number", "value": 11 },
    "spacing-inset2": { "kind": "number", "value": 9 },
    "acme-gap": { "kind": "number", "value": 19 }
  },
  "modifiers": {
    "colorMode": {
      "default": "light",
      "contexts": {
        "light": {},
        "dark": {
          "brand-btn": "#f59e0b",
          "gap3": 23
        }
      }
    }
  },
  "resolutionOrder": ["colorMode"]
}"##;

#[component]
fn ThemeScopeView() -> impl IntoElement {
    view()
        .items_start()
        .child(button().text("OuterBtn").variant(ButtonVariant::Primary))
        .child(
            auto_layout()
                .direction(AutoLayoutDirection::Horizontal)
                .gap(SpacingGap::Gap3)
                .padding(SpacingInset::Inset2)
                .child(text("OuterA"))
                .child(text("OuterB")),
        )
        .child(
            auto_layout()
                .direction(AutoLayoutDirection::Horizontal)
                .gap(SpacingGap::Token(SharedString::new_static("acme-gap")))
                .child(text("CustomA"))
                .child(text("CustomB")),
        )
        .child(
            theme_scope()
                .modifiers(Some(ScopeModifiers::new([("colorMode", "dark")])))
                .child(button().text("DarkBtn").variant(ButtonVariant::Primary))
                .child(
                    auto_layout()
                        .direction(AutoLayoutDirection::Horizontal)
                        .gap(SpacingGap::Gap3)
                        .child(text("DarkA"))
                        .child(text("DarkB")),
                ),
        )
}

#[test]
fn theme_scope_and_auto_layout_direct_token_resolution() {
    let root = Root::of::<ThemeScopeView>()
        .theme(SCOPE_THEME)
        .look_provider::<dyn TintoLookProvider>(Arc::new(ScopeAwareProvider));
    let mut app = Running::start(App::Rust(root));
    assert!(app.wait(|s| {
        ["OuterA", "OuterB", "CustomA", "CustomB", "DarkA", "DarkB"]
            .iter()
            .all(|l| s.text_frame(l).is_some())
            && s.button("OuterBtn").is_some()
            && s.button("DarkBtn").is_some()
    }));

    let s = &app.screen;
    // Outer button reads light brand-btn (#2563eb); ThemeScope dark button reads #f59e0b.
    assert_eq!(
        s.styles[&s.button("OuterBtn").unwrap()].background_color,
        Color::from(Hsla::from(rgb(0x2563eb)))
    );
    assert_eq!(
        s.styles[&s.button("DarkBtn").unwrap()].background_color,
        Color::from(Hsla::from(rgb(0xf59e0b)))
    );

    // AutoLayout resolves direct `gap3` (11), prefixed `spacing-inset2` (9), custom `acme-gap` (19),
    // and ThemeScope dark override `gap3` (23).
    let oa = s.text_node("OuterA").unwrap();
    let ob = s.text_node("OuterB").unwrap();
    assert_eq!(s.origins[&oa], (9.0, 9.0));
    assert_eq!(s.origins[&ob].0, s.origins[&oa].0 + s.frames[&oa].0 + 11.0);

    let ca = s.text_node("CustomA").unwrap();
    let cb = s.text_node("CustomB").unwrap();
    assert_eq!(s.origins[&cb].0, s.origins[&ca].0 + s.frames[&ca].0 + 19.0);

    let da = s.text_node("DarkA").unwrap();
    let db = s.text_node("DarkB").unwrap();
    assert_eq!(s.origins[&db].0, s.origins[&da].0 + s.frames[&da].0 + 23.0);

    // Raw points & JS string parsing work cleanly alongside custom token names.
    let raw = AutoLayoutLook::of(
        SpacingGap::Px(14.0),
        Some(SpacingGap::Px(22.0)),
        [
            SpacingInset::Px(6.0),
            SpacingInset::Px(12.0),
            SpacingInset::Px(8.0),
            SpacingInset::Px(16.0),
        ],
    );
    assert_eq!(raw.gap, 14.0);
    assert_eq!(raw.wrap_gap, 22.0);
    assert_eq!(raw.padding, [6.0, 12.0, 8.0, 16.0]);
    assert_eq!(
        SpacingGap::from_js_str("acme-gap"),
        Some(SpacingGap::Token(SharedString::new_static("acme-gap")))
    );
    assert_eq!(SpacingGap::from_js_str("12px"), Some(SpacingGap::Px(12.0)));
    assert_eq!(SpacingGap::from_js_str(""), None);
}
