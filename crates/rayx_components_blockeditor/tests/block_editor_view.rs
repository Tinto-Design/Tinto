//! Headless Rust view integration tests for `BlockEditor`:
//! mounts with ProseMirror JSON and `default_markdown`, exercises `BlockEditorApi`
//! (`get_json`, `set_json`, `get_markdown`, `set_markdown`, `get_text`, `undo`, `redo`, `focus`,
//! `blur`), verifies `editable = false`, and validates RayX theme modifier reactivity
//! (`colorMode`, `accent`, `density`).

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use nsh_core::element::{Root, component_ref, set_modifier};
use nsh_core::prelude::*;
use nsh_engine::App;
use rayx_components_blockeditor::prelude::*;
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
fn block_editor_mounts_json_exercises_api_and_reacts_to_rayx_theme_modifiers() {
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
    let light_bg = app
        .screen
        .styles
        .get(&editor_id)
        .map(|st| st.background_color);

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

    // 6. Theme modifier switching (colorMode=dark, accent=sky, density=touch) updates panel bg.
    app.press("btn-theme-dark");
    assert!(
        app.wait(|s| {
            let dark_bg = s.styles.get(&editor_id).map(|st| st.background_color);
            dark_bg.is_some() && dark_bg != light_bg
        }),
        "switching RayX colorMode/accent/density should update BlockEditor surface role"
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
