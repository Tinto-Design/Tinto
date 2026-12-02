//! Headless Rust view integration tests for `BlockEditor`:
//! mounts with ProseMirror JSON and `default_markdown`, exercises `BlockEditorApi`
//! (`get_json`, `set_json`, `get_markdown`, `set_markdown`, `get_text`, `undo`, `redo`, `focus`,
//! `blur`), verifies `editable = false`, and validates Tinto theme modifier reactivity
//! (`colorMode`, `accent`, `density`).

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use nsh_core::element::{Root, component_ref, set_modifier};
use nsh_core::geometry::{point, px};
use nsh_core::prelude::*;
use nsh_core::{Color, EventKind, TouchPhase};
use nsh_engine::App;
use tinto_components_blockeditor::prelude::*;
use serde_json::json;
use support::Running;

#[component]
fn JsonAndApiScreen() -> impl IntoElement {
    let editor_ref = component_ref::<BlockEditor>();
    let status = signal(String::from("ready"));
    let editable = signal(true);

    let initial_doc = json!({
        "type": "doc",
        "content": [
            {
                "type": "heading",
                "attrs": { "level": 1 },
                "content": [{ "type": "text", "text": "Initial JSON Title" }]
            },
            {
                "type": "callout",
                "content": [{
                    "type": "paragraph",
                    "content": [{ "type": "text", "text": "Lossless callout body" }]
                }]
            }
        ]
    });

    let r_read = editor_ref;
    let r_set_md = editor_ref;
    let r_set_json = editor_ref;
    let r_undo = editor_ref;
    let r_redo = editor_ref;
    let r_focus = editor_ref;

    view()
        .flex_1()
        .child(
            block_editor()
                .component_ref(&editor_ref)
                .default_content(Some(initial_doc))
                .editable(move || editable.get())
                .mention_items(vec![MentionItem {
                    id: "u1".into(),
                    label: "Alice Chen".into(),
                    subtitle: Some("Design".into()),
                }]),
        )
        .child(
            view()
                .on_press(move || {
                    if let Some(api) = r_read.api::<BlockEditorApi>() {
                        let json_doc = api.get_json();
                        let has_callout = json_doc["content"][1]["type"] == "callout";
                        let plain = api.get_text();
                        let md = api.get_markdown();
                        status.set(format!(
                            "read:callout={has_callout}:text={}:md_h1={}",
                            plain.contains("Initial JSON Title"),
                            md.contains("# Initial JSON Title")
                        ));
                    }
                })
                .child(text("btn-read")),
        )
        .child(
            view()
                .on_press(move || {
                    if let Some(api) = r_set_md.api::<BlockEditorApi>() {
                        let res = api.set_markdown("## Replaced Markdown\n\nBody paragraph".into());
                        status.set(format!(
                            "set-md:ok={}:text={}",
                            res.is_ok(),
                            api.get_text().contains("Replaced Markdown")
                        ));
                    }
                })
                .child(text("btn-set-md")),
        )
        .child(
            view()
                .on_press(move || {
                    if let Some(api) = r_set_json.api::<BlockEditorApi>() {
                        let updated = json!({
                            "type": "doc",
                            "content": [{
                                "type": "paragraph",
                                "content": [{ "type": "text", "text": "After JSON Update" }]
                            }]
                        });
                        let ok = api.set_json(updated).is_ok();
                        let bad = api.set_json(json!({ "type": "invalid" })).is_err();
                        status.set(format!(
                            "set-json:ok={ok}:bad_err={bad}:text={}",
                            api.get_text()
                        ));
                    }
                })
                .child(text("btn-set-json")),
        )
        .child(
            view()
                .on_press(move || {
                    if let Some(api) = r_undo.api::<BlockEditorApi>() {
                        let undone = api.undo();
                        status.set(format!("undo:ok={undone}:text={}", api.get_text()));
                    }
                })
                .child(text("btn-undo")),
        )
        .child(
            view()
                .on_press(move || {
                    if let Some(api) = r_redo.api::<BlockEditorApi>() {
                        let redone = api.redo();
                        status.set(format!("redo:ok={redone}:text={}", api.get_text()));
                    }
                })
                .child(text("btn-redo")),
        )
        .child(
            view()
                .on_press(move || {
                    if let Some(api) = r_focus.api::<BlockEditorApi>() {
                        api.focus();
                        api.blur();
                        editable.set(false);
                        status.set("readonly-toggled".to_owned());
                    }
                })
                .child(text("btn-readonly")),
        )
        .child(
            view()
                .on_press(|| {
                    set_modifier("colorMode", "dark");
                    set_modifier("accent", "sky");
                    set_modifier("density", "touch");
                })
                .child(text("btn-theme-dark")),
        )
        .child(text(move || status.get()))
}

#[component]
fn MarkdownInitScreen() -> impl IntoElement {
    let editor_ref = component_ref::<BlockEditor>();
    let summary = signal(String::new());
    let r_check = editor_ref;

    view()
        .flex_1()
        .child(
            block_editor()
                .component_ref(&editor_ref)
                .default_markdown(Some(SharedString::new_static(
                    "# Markdown Launch\n\n#### H4 Detail\n\n- Alpha item",
                )))
                .editable(false),
        )
        .child(
            view()
                .on_press(move || {
                    if let Some(api) = r_check.api::<BlockEditorApi>() {
                        let doc = api.get_json();
                        let h4_level = doc["content"][1]["attrs"]["level"].as_u64();
                        summary.set(format!(
                            "md-init:h4={h4_level:?}:has_alpha={}",
                            api.get_text().contains("Alpha item")
                        ));
                    }
                })
                .child(text("btn-check-md")),
        )
        .child(text(move || summary.get()))
}

#[test]
fn block_editor_mounts_json_exercises_api_and_reacts_to_tinto_theme_modifiers() {
    let mut app = Running::start(App::Rust(Root::of::<JsonAndApiScreen>()));
    assert!(
        app.wait(|s| {
            s.by_test_id("block-editor").is_some()
                && s.has_text_containing("Initial JSON Title")
                && s.has_text_containing("Lossless callout body")
        }),
        "editor did not mount initial JSON: {:?}",
        app.screen.shown()
    );

    let editor_id = app.screen.by_test_id("block-editor").unwrap();
    if let Some(st) = app.screen.styles.get(&editor_id) {
        assert_eq!(
            st.background_color,
            Color::TRANSPARENT,
            "BlockEditor container should be transparent by default"
        );
        assert_eq!(
            st.borders.widths.top.0, 0.0,
            "BlockEditor container should be borderless by default"
        );
    }

    // 1. Read JSON / Markdown / Text via BlockEditorApi.
    app.press("btn-read");
    assert!(
        app.wait(|s| s
            .text_node("read:callout=true:text=true:md_h1=true")
            .is_some()),
        "{:?}",
        app.screen.shown()
    );

    // 2. Replace document via set_markdown.
    app.press("btn-set-md");
    assert!(
        app.wait(|s| {
            s.text_node("set-md:ok=true:text=true").is_some()
                && s.has_text_containing("Replaced Markdown")
        }),
        "{:?}",
        app.screen.shown()
    );

    // 3. Replace document via set_json (and verify invalid JSON returns Err).
    app.press("btn-set-json");
    assert!(
        app.wait(|s| {
            s.text_node("set-json:ok=true:bad_err=true:text=After JSON Update")
                .is_some()
                && s.has_text_containing("After JSON Update")
        }),
        "{:?}",
        app.screen.shown()
    );

    // 4. Type real text into the editor sink, then verify Undo & Redo via BlockEditorApi.
    app.type_into_editor("Typed ");
    assert!(
        app.wait(|s| s.has_text_containing("Typed After JSON Update")),
        "{:?}",
        app.screen.shown()
    );

    app.press("btn-undo");
    assert!(
        app.wait(|s| s.text_node("undo:ok=true:text=After JSON Update").is_some()),
        "{:?}",
        app.screen.shown()
    );

    app.press("btn-redo");
    assert!(
        app.wait(|s| s
            .text_node("redo:ok=true:text=Typed After JSON Update")
            .is_some()),
        "{:?}",
        app.screen.shown()
    );

    // 5. Focus / blur / editable = false toggle.
    app.press("btn-readonly");
    assert!(
        app.wait(|s| s.text_node("readonly-toggled").is_some()),
        "{:?}",
        app.screen.shown()
    );

    // 6. Theme modifier switching (colorMode=dark, accent=sky, density=touch) updates text role.
    let text_id = app
        .screen
        .text_node_containing("Typed After JSON Update")
        .expect("mounted paragraph text node");
    let light_text_color = app.screen.text_colors.get(&text_id).copied();
    app.press("btn-theme-dark");
    assert!(
        app.wait(|s| {
            let dark_text_color = s
                .text_node_containing("Typed After JSON Update")
                .and_then(|id| s.text_colors.get(&id).copied());
            dark_text_color.is_some() && dark_text_color != light_text_color
        }),
        "switching Tinto colorMode/accent/density should update BlockEditor text role"
    );
}

#[test]
fn block_editor_mounts_from_default_markdown_in_read_only_mode() {
    let mut app = Running::start(App::Rust(Root::of::<MarkdownInitScreen>()));
    assert!(
        app.wait(|s| {
            s.by_test_id("block-editor").is_some()
                && s.has_text_containing("Markdown Launch")
                && s.has_text_containing("H4 Detail")
        }),
        "{:?}",
        app.screen.shown()
    );

    app.press("btn-check-md");
    assert!(
        app.wait(|s| s.text_node("md-init:h4=Some(4):has_alpha=true").is_some()),
        "{:?}",
        app.screen.shown()
    );
}

#[component]
fn ShortAutoHeightScreen() -> impl IntoElement {
    view()
        .flex_1()
        .child(
            view().test_id("short-column-wrap").child(
                block_editor()
                    .default_markdown(Some(SharedString::new_static("Single line description."))),
            ),
        )
        .child(text("below-editor-sentinel"))
}

#[component]
fn TwoBlockScrollScreen() -> impl IntoElement {
    let editor_ref = component_ref::<BlockEditor>();
    let order = signal(String::from("pending"));
    let r_dump = editor_ref;

    scroll().flex_1().child(
        view()
            .child(text("header-above-editor"))
            .child(
                block_editor()
                    .component_ref(&editor_ref)
                    .default_markdown(Some(SharedString::new_static(
                        "First block\n\nSecond block",
                    ))),
            )
            .child(
                view()
                    .on_press(move || {
                        if let Some(api) = r_dump.api::<BlockEditorApi>() {
                            let md = api.get_markdown();
                            let doc = api.get_json();
                            let first = doc["content"][0]["content"][0]["text"]
                                .as_str()
                                .unwrap_or("");
                            let second = doc["content"][1]["content"][0]["text"]
                                .as_str()
                                .unwrap_or("");
                            let md_first = md.find("First block");
                            let md_second = md.find("Second block");
                            let md_reordered =
                                matches!((md_second, md_first), (Some(s), Some(f)) if s < f);
                            order.set(format!(
                                "order:{first}|{second}:md_reordered={md_reordered}"
                            ));
                        }
                    })
                    .child(text("btn-dump-order")),
            )
            .child(text(move || order.get())),
    )
}

#[test]
fn block_editor_is_borderless_transparent_and_auto_sizes_tightly_to_short_content() {
    let mut app = Running::start_desktop(App::Rust(Root::of::<ShortAutoHeightScreen>()));
    assert!(
        app.wait(|s| {
            s.by_test_id("block-editor").is_some()
                && s.has_text_containing("Single line description.")
                && s.by_test_id("block-editor")
                    .and_then(|id| s.frames.get(&id))
                    .is_some_and(|&(_, h)| h > 0.0)
        }),
        "{:?}",
        app.screen.shown()
    );
    app.settle(5);

    let editor_id = app.screen.by_test_id("block-editor").unwrap();
    let (_, height) = app.screen.frames[&editor_id];
    assert!(
        height > 0.0 && height < 120.0,
        "1-line BlockEditor should auto-size tightly (<120px), got {height}px"
    );

    if let Some(st) = app.screen.styles.get(&editor_id) {
        assert_eq!(
            st.background_color,
            Color::TRANSPARENT,
            "BlockEditor container must be transparent by default"
        );
        assert_eq!(
            st.borders.widths.top.0, 0.0,
            "BlockEditor container must have no top border by default"
        );
        assert_eq!(
            st.borders.widths.left.0, 0.0,
            "BlockEditor container must have no left border by default"
        );
        assert_eq!(
            st.border_radius.0, 0.0,
            "BlockEditor container must have no card radius by default"
        );
    }
}

#[test]
fn block_handle_grip_tap_opens_block_menu_and_blocks_editor_press_down() {
    let mut app = Running::start_desktop(App::Rust(Root::of::<TwoBlockScrollScreen>()));
    assert!(
        app.wait(|s| {
            s.has_text_containing("First block")
                && s.has_text_containing("Second block")
                && s.text_node_containing("Second block")
                    .and_then(|id| s.page_bounds(id))
                    .is_some_and(|b| b.size.height.0 > 0.0)
        }),
        "{:?}",
        app.screen.shown()
    );
    app.settle(6);

    let second_id = app.screen.text_node_containing("Second block").unwrap();
    let second_bounds = app.screen.page_bounds(second_id).unwrap();
    let hover_pt = point(
        px(second_bounds.origin.x.0 + 12.0),
        px(second_bounds.origin.y.0 + second_bounds.size.height.0 * 0.5),
    );
    app.mouse_move_over(second_id, hover_pt);

    assert!(
        app.wait(|s| {
            s.by_test_id("block-handle-grip")
                .and_then(|id| s.page_bounds(id))
                .is_some_and(|b| b.size.width.0 > 0.0)
        }),
        "hovering a block should reveal block-handle-grip"
    );

    let grip_id = app.screen.by_test_id("block-handle-grip").unwrap();
    assert!(
        app.screen
            .events
            .get(&grip_id)
            .is_some_and(|e| e.contains(EventKind::PressDown)),
        "block-handle-grip must listen to PressDown so pick_press stops before rich_editor"
    );

    let grip_bounds = app.screen.page_bounds(grip_id).unwrap();
    let grip_center = point(
        px(grip_bounds.origin.x.0 + grip_bounds.size.width.0 * 0.5),
        px(grip_bounds.origin.y.0 + grip_bounds.size.height.0 * 0.5),
    );
    let path = app.screen.touch_path(grip_id);
    assert!(
        path.len() >= 2,
        "touch path must include both block-handle-grip and rich_editor content box: {path:?}"
    );

    // Tap with tiny <= 4pt jitter should open block-menu rather than starting a drag.
    app.touch(TouchPhase::Start, grip_id, path.clone(), grip_center, 10.0);
    app.settle(2);
    app.touch(
        TouchPhase::Move,
        grip_id,
        path.clone(),
        point(px(grip_center.x.0 + 1.0), px(grip_center.y.0 + 1.0)),
        20.0,
    );
    app.settle(2);
    app.touch(
        TouchPhase::End,
        grip_id,
        path,
        point(px(grip_center.x.0 + 1.0), px(grip_center.y.0 + 1.0)),
        30.0,
    );

    assert!(
        app.wait(|s| s.by_test_id("block-menu").is_some()),
        "tapping block-handle-grip without dragging >4pt must open block-menu"
    );
}

#[test]
fn block_handle_grip_drag_reorders_blocks_in_document() {
    let mut app = Running::start_desktop(App::Rust(Root::of::<TwoBlockScrollScreen>()));
    assert!(
        app.wait(|s| {
            s.has_text_containing("First block")
                && s.has_text_containing("Second block")
                && s.text_node_containing("First block")
                    .and_then(|id| s.page_bounds(id))
                    .is_some_and(|b| b.size.height.0 > 0.0)
                && s.text_node_containing("Second block")
                    .and_then(|id| s.page_bounds(id))
                    .is_some_and(|b| b.size.height.0 > 0.0)
        }),
        "{:?}",
        app.screen.shown()
    );
    app.settle(6);

    let first_id = app.screen.text_node_containing("First block").unwrap();
    let first_bounds = app.screen.page_bounds(first_id).unwrap();
    let second_id = app.screen.text_node_containing("Second block").unwrap();
    let second_bounds = app.screen.page_bounds(second_id).unwrap();

    // Hover over Second block so the handle mounts next to it and rich_editor notes pointer.
    let hover_pt = point(
        px(second_bounds.origin.x.0 + 12.0),
        px(second_bounds.origin.y.0 + second_bounds.size.height.0 * 0.5),
    );
    app.mouse_move_over(second_id, hover_pt);

    assert!(
        app.wait(|s| {
            s.by_test_id("block-handle-grip")
                .and_then(|id| s.page_bounds(id))
                .is_some_and(|b| b.size.width.0 > 0.0)
        }),
        "hovering Second block should reveal block-handle-grip"
    );

    let grip_id = app.screen.by_test_id("block-handle-grip").unwrap();
    let grip_bounds = app.screen.page_bounds(grip_id).unwrap();
    let start_pt = point(
        px(grip_bounds.origin.x.0 + grip_bounds.size.width.0 * 0.5),
        px(grip_bounds.origin.y.0 + grip_bounds.size.height.0 * 0.5),
    );
    let path = app.screen.touch_path(grip_id);
    assert!(
        path.len() >= 2,
        "touch path must include both block-handle-grip and rich_editor content box: {path:?}"
    );

    // Move past the 4pt threshold, then drag above the top half of First block and release.
    let past_threshold = point(px(start_pt.x.0), px(start_pt.y.0 - 8.0));
    let above_first = point(px(start_pt.x.0), px(first_bounds.origin.y.0 + 1.0));

    app.touch(TouchPhase::Start, grip_id, path.clone(), start_pt, 10.0);
    app.settle(3);
    app.touch(
        TouchPhase::Move,
        grip_id,
        path.clone(),
        past_threshold,
        25.0,
    );
    app.settle(4);
    assert!(
        app.wait(|s| s.by_test_id("block-ghost").is_some()),
        "dragging past 4pt must start block drag and show block-ghost"
    );
    app.touch(TouchPhase::Move, grip_id, path.clone(), above_first, 40.0);
    app.settle(4);
    app.touch(TouchPhase::End, grip_id, path, above_first, 55.0);
    assert!(
        app.wait(|s| s.by_test_id("block-ghost").is_none()),
        "releasing drag should hide block-ghost"
    );
    app.settle(6);

    app.press("btn-dump-order");
    assert!(
        app.wait(|s| {
            s.text_node("order:Second block|First block:md_reordered=true")
                .is_some()
        }),
        "dragging Second block above First block must reorder get_json() and get_markdown(); got: {:?}",
        app.screen.shown()
    );
}
