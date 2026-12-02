//! Headless integration tests for `tinto_components_blockeditor`:
//! schema, Phosphor icons, Tinto role theme/styles, ProseMirror JSON & Markdown round-trips,
//! `/` slash commands, `@` mentions, native plugins (`CodePadsPlugin`, `BlockRangePlugin`,
//! `BlockKeysPlugin`), toggles, adjacent list joining, ClickUp 12-column mechanics, and
//! `BlockEditorController`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use nsh_base::rich_editor::{
    extensions::suggestion::suggestion_state,
    state::{DecorationKind, KeyEvent, TextSelection},
    view::EditorSession,
};
use nsh_core::StyleKey;
use nsh_core::element::{Runtime, create_root};
use tinto_components_blockeditor::{
    controller::{BlockEditorController, ColumnDivider, LinkMode},
    icons::EditorIcon,
    schema::{
        MENTION_PLUGIN_KEY, SLASH_PLUGIN_KEY,
        blocks::{
            BlockKind, MarkKind, MentionItem, TextColorKind, TouchActionKind, filter_blocks,
            filter_mentions,
        },
        create_session, doc_to_json, doc_to_markdown,
        plugins::{BLOCK_RANGE_KEY, CODE_PADS_KEY, block_range_state},
        positions::{
            MAX_COLUMNS, MIN_COLUMN_WIDTH, add_column_at, collect_columns_rows, collect_toggles,
            columns_info, delete_column_at, distribute_columns, duplicate_column,
            find_columns_around, handle_target, join_adjacent_lists, mark_runs, move_column,
            redistribute_columns_evenly, resize_column_pair, snap_column_split,
        },
        set_doc_json, set_doc_markdown,
    },
    theme::{
        BLOCK_RANGE_NODE_CLASS, CODE_PAD_END_CLASS, CODE_PAD_START_CLASS, MAX_STYLE_COLUMN_WIDTH,
        MIN_STYLE_COLUMN_WIDTH, rich_editor_classes, rich_editor_styles,
    },
};
use serde_json::{Value, json};

/// Runs `f` inside a fresh headless NSH reactive runtime root.
fn with_reactive_root<R>(f: impl FnOnce() -> R) -> R {
    let rt = Runtime::default();
    let _entered = rt.enter();
    let (owner, result) = create_root(f);
    owner.dispose();
    result
}

/// Inserts plain text at the current selection (simulating user typing).
fn type_text(session: &EditorSession, text: &str) {
    let state = session.state();
    let mut tr = state.tr();
    tr.insert_text(text, None, None);
    session.dispatch(tr).expect("type_text dispatch");
}

/// Sends a synthetic `KeyEvent` through the state's plugins in order (just as `RichEditor` does).
fn press_key(session: &EditorSession, event: KeyEvent) -> bool {
    let state = session.state();
    let mut trs = Vec::new();
    let handled = state
        .plugins()
        .iter()
        .any(|p| p.handle_key_down(&state, &event, &mut |tr| trs.push(tr)));
    for tr in trs {
        session.dispatch(tr).expect("key dispatch");
    }
    handled
}

fn key_with(key: &str, mod_key: bool, shift: bool) -> KeyEvent {
    let mut ev = KeyEvent::new(key);
    ev.mod_key = mod_key;
    ev.shift = shift;
    ev
}

// --- Icons & Theme -----------------------------------------------------------

#[test]
fn phosphor_icons_all_valid_svg_data_uris() {
    assert!(EditorIcon::ALL.len() >= 42);
    for icon in EditorIcon::ALL {
        let uri = icon.data_uri();
        assert!(
            uri.starts_with("data:image/svg+xml,"),
            "{icon:?} must be an inline SVG data URI"
        );
        assert!(
            uri.contains("currentColor"),
            "{icon:?} must inherit surrounding color via currentColor"
        );
        assert!(
            !icon.icon().name().contains("lucide"),
            "{icon:?} must not reference Lucide"
        );
    }
}

#[test]
fn theme_classes_and_quantized_column_styles_use_only_tinto_roles() {
    for pointer in [true, false] {
        let classes = rich_editor_classes(pointer);
        let nodes = classes.nodes.as_ref().expect("nodes classes");
        let marks = classes.marks.as_ref().expect("marks classes");

        for required_node in [
            "paragraph",
            "heading[level=1]",
            "heading[level=2]",
            "heading[level=3]",
            "heading[level=4]",
            "blockquote",
            "codeBlock",
            "bulletList",
            "orderedList",
            "taskList",
            "horizontalRule",
            "callout",
            "columns",
            "column",
            "toggle",
            "toggleTitle",
            "toggleBody",
            "toggleBody[open=false]",
            "mention",
            "tableHeader",
        ] {
            assert!(
                nodes.contains_key(required_node),
                "missing node class mapping for `{required_node}`"
            );
        }

        for required_mark in [
            "bold",
            "italic",
            "underline",
            "strike",
            "code",
            "highlight",
            "link",
            "textStyle[color=muted]",
            "textStyle[color=danger]",
            "textStyle[color=warning]",
            "textStyle[color=success]",
            "textStyle[color=info]",
            "textStyle[color=primary]",
        ] {
            assert!(
                marks.contains_key(required_mark),
                "missing mark class mapping for `{required_mark}`"
            );
        }

        // Verify zero hardcoded hex colors in any class string.
        for val in nodes.values().chain(marks.values()) {
            assert!(
                !val.contains('#'),
                "class `{val}` must not contain hardcoded hex colors"
            );
        }

        // Verify borderless transparent root and tight padding preserving the 64px (`pl-16`) left gutter.
        assert_eq!(
            classes.root.as_deref(),
            Some("bg-transparent text-surface-text")
        );
        if pointer {
            assert_eq!(classes.content.as_deref(), Some("gap-gap2 pl-16 pr-0 py-1"));
        } else {
            assert_eq!(classes.content.as_deref(), Some("gap-gap2 px-inset3 py-1"));
        }
    }

    let styles = rich_editor_styles();
    let node_styles = styles.nodes.expect("column node styles");
    for w in MIN_STYLE_COLUMN_WIDTH..=MAX_STYLE_COLUMN_WIDTH {
        let key = format!("column[width={w}]");
        let style = node_styles
            .0
            .get(&key)
            .unwrap_or_else(|| panic!("missing style entry `{key}`"));
        let keys: Vec<StyleKey> = style
            .decls()
            .iter()
            .filter_map(|d| match d {
                nsh_core::StyleDecl::Set(k, _) => Some(*k),
                _ => None,
            })
            .collect();
        assert!(
            keys.contains(&StyleKey::FlexGrow),
            "`{key}` missing flexGrow"
        );
        assert!(
            keys.contains(&StyleKey::FlexBasis),
            "`{key}` missing flexBasis"
        );
        assert!(
            keys.contains(&StyleKey::MinWidth),
            "`{key}` missing minWidth"
        );
    }
}

// --- ProseMirror JSON & Markdown Round-Trips ---------------------------------

#[test]
fn prosemirror_json_round_trip_preserves_all_custom_nodes() {
    let doc = json!({
        "type": "doc",
        "content": [
            {
                "type": "heading",
                "attrs": { "level": 4, "textAlign": null },
                "content": [{ "type": "text", "text": "Level 4 heading" }]
            },
            {
                "type": "callout",
                "content": [{
                    "type": "paragraph",
                    "attrs": { "textAlign": null },
                    "content": [
                        { "type": "text", "text": "Ping " },
                        {
                            "type": "mention",
                            "attrs": { "id": "u1", "label": "Alice", "mentionSuggestionChar": "@" }
                        }
                    ]
                }]
            },
            {
                "type": "columns",
                "content": [
                    {
                        "type": "column",
                        "attrs": { "width": 33 },
                        "content": [{
                            "type": "paragraph",
                            "attrs": { "textAlign": null },
                            "content": [{ "type": "text", "text": "Left column" }]
                        }]
                    },
                    {
                        "type": "column",
                        "attrs": { "width": 67 },
                        "content": [{
                            "type": "paragraph",
                            "attrs": { "textAlign": null },
                            "content": [{ "type": "text", "text": "Right column" }]
                        }]
                    }
                ]
            },
            {
                "type": "toggle",
                "content": [
                    {
                        "type": "toggleTitle",
                        "content": [{ "type": "text", "text": "Details" }]
                    },
                    {
                        "type": "toggleBody",
                        "attrs": { "open": false },
                        "content": [{
                            "type": "paragraph",
                            "attrs": { "textAlign": null },
                            "content": [{ "type": "text", "text": "Hidden body" }]
                        }]
                    }
                ]
            },
            {
                "type": "paragraph",
                "attrs": { "textAlign": null },
                "content": [{
                    "type": "image",
                    "attrs": {
                        "src": "https://example.com/pic.png",
                        "alt": "Diagram",
                        "title": null,
                        "width": null,
                        "height": null
                    }
                }]
            },
            {
                "type": "table",
                "content": [
                    {
                        "type": "tableRow",
                        "attrs": { "height": null },
                        "content": [
                            {
                                "type": "tableHeader",
                                "attrs": { "align": null, "colspan": 1, "rowspan": 1, "colwidth": null },
                                "content": [{
                                    "type": "paragraph",
                                    "attrs": { "textAlign": null },
                                    "content": [{ "type": "text", "text": "Metric" }]
                                }]
                            }
                        ]
                    },
                    {
                        "type": "tableRow",
                        "attrs": { "height": null },
                        "content": [
                            {
                                "type": "tableCell",
                                "attrs": { "align": null, "colspan": 1, "rowspan": 1, "colwidth": null },
                                "content": [{
                                    "type": "paragraph",
                                    "attrs": { "textAlign": null },
                                    "content": [{ "type": "text", "text": "99%" }]
                                }]
                            }
                        ]
                    }
                ]
            }
        ]
    });

    let created = create_session(Some(doc.clone()), None, None).expect("create_session JSON");
    let round_tripped = doc_to_json(&created.session);
    assert_eq!(round_tripped, doc);

    // Replacing via set_doc_json preserves plugins and rejects invalid documents.
    let simple = json!({
        "type": "doc",
        "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Replaced" }] }]
    });
    set_doc_json(&created.session, simple).expect("set_doc_json");
    assert_eq!(created.session.state().doc().text_content(), "Replaced");
    assert!(
        set_doc_json(&created.session, json!({ "type": "unknownNode" })).is_err(),
        "invalid node type must fail"
    );
}

#[test]
fn markdown_import_and_export_round_trip() {
    let md = "# Title\n\n#### Subheading 4\n\n- Bullet one\n- Bullet two\n\n> Quoted line\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\nText with **bold**, *italic*, ~~strike~~ and `code`.\n";
    let created = create_session(None, Some(md), None).expect("create_session markdown");
    let doc = created.session.state().doc().clone();

    assert_eq!(doc.child(0).ty().name(), "heading");
    assert_eq!(doc.child(0).attrs().get("level"), Some(&Value::from(1)));
    assert_eq!(doc.child(1).ty().name(), "heading");
    assert_eq!(doc.child(1).attrs().get("level"), Some(&Value::from(4)));
    assert_eq!(doc.child(2).ty().name(), "bulletList");
    assert_eq!(doc.child(3).ty().name(), "blockquote");
    assert_eq!(doc.child(4).ty().name(), "table");

    let exported = doc_to_markdown(&created.session);
    assert!(exported.contains("# Title"));
    assert!(exported.contains("#### Subheading 4"));
    assert!(exported.contains("- Bullet one"));
    assert!(exported.contains("> Quoted line"));
    assert!(exported.contains("**bold**"));
    assert!(exported.contains("`code`"));

    set_doc_markdown(&created.session, "## Second\n\nHello").expect("set_doc_markdown");
    assert_eq!(
        created.session.state().doc().child(0).ty().name(),
        "heading"
    );
    assert_eq!(
        created.session.state().doc().child(0).text_content(),
        "Second"
    );
}

// --- Slash Commands & Mentions -----------------------------------------------

#[test]
fn slash_suggestion_filters_replaces_and_lifts_out_of_lists() {
    with_reactive_root(|| {
        let ctrl =
            BlockEditorController::new_headless(None, Some(""), Vec::new()).expect("controller");
        let session = ctrl.session();

        // Typing `/quo` activates slash suggestion with query "quo".
        type_text(&session, "/quo");
        ctrl.sync_now();
        assert!(ctrl.slash.open.get_untracked());
        assert_eq!(ctrl.slash.query.get_untracked(), "quo");
        let items = ctrl.filtered_items();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, BlockKind::Quote);

        // Picking Quote deletes `/quo` and wraps in blockquote.
        assert!(ctrl.pick(BlockKind::Quote));
        assert!(!ctrl.slash.open.get_untracked());
        assert_eq!(session.state().doc().child(0).ty().name(), "blockquote");
        assert_eq!(session.state().doc().text_content(), "");

        // Now start a task list and type `/h2` inside a task item: picking Heading2 must lift out of the list first!
        ctrl.set_markdown("- [ ] task").expect("set task markdown");
        let state = session.state();
        assert_eq!(state.doc().child(0).ty().name(), "taskList");
        // Move caret to end of "task" inside the task item's paragraph and type ` /h2`.
        let caret = 7;
        ctrl.set_caret(caret);
        type_text(&session, " /h2");
        ctrl.sync_now();
        assert!(ctrl.slash.open.get_untracked());
        assert!(ctrl.pick(BlockKind::Heading2));
        let doc = session.state().doc().clone();
        assert_eq!(
            doc.child(0).ty().name(),
            "heading",
            "turning a task item into H2 must lift out of the task list"
        );
        assert_eq!(doc.child(0).attrs().get("level"), Some(&Value::from(2)));
    });
}

#[test]
fn mention_suggestion_activates_filters_and_inserts_mention_node() {
    with_reactive_root(|| {
        let people = vec![
            MentionItem {
                id: "u1".into(),
                label: "Alice Chen".into(),
                subtitle: Some("Design".into()),
            },
            MentionItem {
                id: "u2".into(),
                label: "Bob Martin".into(),
                subtitle: Some("Engineering".into()),
            },
        ];
        assert_eq!(filter_mentions(&people, "design").len(), 1);
        assert_eq!(filter_blocks("3 col").len(), 1);

        let ctrl =
            BlockEditorController::new_headless(None, Some("Hi"), people).expect("controller");
        let session = ctrl.session();
        // Place caret at end of "Hi".
        let end = session.state().doc().child(0).node_size() - 1;
        ctrl.set_caret(end);

        type_text(&session, " @ali");
        ctrl.sync_now();

        let sug = suggestion_state(&session.state(), MENTION_PLUGIN_KEY).expect("mention plugin");
        assert!(sug.active);
        assert_eq!(sug.query.as_deref(), Some("ali"));
        assert!(ctrl.mention.open.get_untracked());

        let matches = ctrl.filtered_mentions();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].id, "u1");

        assert!(ctrl.pick_mention(&matches[0]));
        assert!(!ctrl.mention.open.get_untracked());

        let para = session.state().doc().child(0).clone();
        let mention_node = para
            .content()
            .iter()
            .find(|n| n.ty().name() == "mention")
            .expect("inserted mention node");
        assert_eq!(mention_node.attrs().get("id"), Some(&Value::from("u1")));
        assert_eq!(
            mention_node.attrs().get("label"),
            Some(&Value::from("Alice Chen"))
        );
    });
}

// --- Block Operations, Native Plugins, Toggles & List Joining ----------------

#[test]
fn block_move_duplicate_delete_and_multi_block_range_plugin() {
    with_reactive_root(|| {
        let ctrl =
            BlockEditorController::new_headless(None, Some("First\n\nSecond\n\nThird"), Vec::new())
                .expect("controller");
        let session = ctrl.session();

        // Move "First" down below "Second".
        assert!(ctrl.move_block(0, 1));
        assert_eq!(session.state().doc().child(0).text_content(), "Second");
        assert_eq!(session.state().doc().child(1).text_content(), "First");

        // Move "First" back up.
        let second_size = session.state().doc().child(0).node_size();
        assert!(ctrl.move_block(second_size, -1));
        assert_eq!(session.state().doc().child(0).text_content(), "First");

        // Duplicate "First".
        assert!(ctrl.duplicate_block(0));
        assert_eq!(session.state().doc().child_count(), 4);
        assert_eq!(session.state().doc().child(1).text_content(), "First");

        // Delete the duplicated second block.
        let first_size = session.state().doc().child(0).node_size();
        assert!(ctrl.delete_block(first_size));
        assert_eq!(session.state().doc().child_count(), 3);

        // BlockKeysPlugin Escape -> starts BlockRangePlugin selection at caret's block.
        ctrl.set_caret(1);
        assert!(press_key(&session, KeyEvent::new("Escape")));
        let st = block_range_state(&session.state());
        assert!(st.range.is_some());
        assert_eq!(st.range.unwrap().anchor, 0);
        assert_eq!(st.range.unwrap().head, 0);

        // Shift-ArrowDown extends the multi-block range over "First" and "Second".
        assert!(press_key(&session, key_with("ArrowDown", false, true)));
        let st = block_range_state(&session.state());
        let range = st.range.expect("extended range");
        assert_eq!(range.anchor, 0);
        assert_eq!(range.head, first_size);

        // Verify BlockRangePlugin emits node decorations for both blocks.
        let range_plugin = session
            .state()
            .plugins()
            .iter()
            .find(|p| p.key().name() == BLOCK_RANGE_KEY)
            .expect("BlockRangePlugin")
            .clone();
        let decos = range_plugin
            .decorations(&session.state())
            .expect("block range decorations");
        let node_decos: Vec<_> = decos.iter().collect();
        assert_eq!(node_decos.len(), 2);
        for d in node_decos {
            match &d.kind {
                DecorationKind::Node { attrs } => {
                    assert_eq!(
                        attrs.get("class").and_then(Value::as_str),
                        Some(BLOCK_RANGE_NODE_CLASS)
                    );
                }
                other => panic!("expected Node decoration, got {other:?}"),
            }
        }

        // Backspace deletes both selected blocks at once, leaving only "Third".
        assert!(press_key(&session, KeyEvent::new("Backspace")));
        assert!(block_range_state(&session.state()).range.is_none());
        assert_eq!(session.state().doc().child_count(), 1);
        assert_eq!(session.state().doc().child(0).text_content(), "Third");
    });
}

#[test]
fn mod_k_triggers_link_edit_and_link_lifecycle() {
    let hit = Arc::new(AtomicBool::new(false));
    let hit_cb = hit.clone();
    let created = create_session(
        None,
        Some("Visit site"),
        Some(Arc::new(move || {
            hit_cb.store(true, Ordering::Relaxed);
        })),
    )
    .expect("session");
    assert!(press_key(&created.session, key_with("k", true, false)));
    assert!(hit.load(Ordering::Relaxed));

    // Also verify full link edit/apply/remove through controller.
    with_reactive_root(|| {
        let ctrl =
            BlockEditorController::new_headless(None, Some("Click here"), Vec::new()).unwrap();
        let session = ctrl.session();
        // Select "here" (positions 7..11).
        let mut tr = session.state().tr();
        tr.set_selection(TextSelection::create(session.state().doc(), 7, Some(11)));
        session.dispatch(tr).unwrap();
        ctrl.sync_now();
        assert!(ctrl.selected());

        ctrl.edit_link();
        assert_eq!(ctrl.link_mode(), LinkMode::Edit);
        ctrl.set_link_draft("https://tinto.dev".into());
        assert!(ctrl.apply_link());
        assert_eq!(ctrl.link_mode(), LinkMode::Link);
        assert_eq!(ctrl.link_href(), "https://tinto.dev");

        assert!(ctrl.remove_link());
        assert_eq!(ctrl.link_mode(), LinkMode::Closed);
    });
}

#[test]
fn code_pads_plugin_decorates_inline_code_runs() {
    let doc = json!({
        "type": "doc",
        "content": [{
            "type": "paragraph",
            "content": [
                { "type": "text", "text": "Run " },
                { "type": "text", "text": "cargo test", "marks": [{ "type": "code" }] },
                { "type": "text", "text": " now" }
            ]
        }]
    });
    let created = create_session(Some(doc), None, None).expect("session");
    let state = created.session.state();

    // Adjacent code spans split by bold merge into one continuous run!
    let runs = mark_runs(state.doc(), "code");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].from, 5);
    assert_eq!(runs[0].to, 15);

    let plugin = state
        .plugins()
        .iter()
        .find(|p| p.key().name() == CODE_PADS_KEY)
        .expect("CodePadsPlugin")
        .clone();
    let decos = plugin.decorations(&state).expect("code pad decorations");
    let items: Vec<_> = decos.iter().collect();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].from, 5);
    assert_eq!(
        items[0].spec.get("class").and_then(Value::as_str),
        Some(CODE_PAD_START_CLASS)
    );
    assert_eq!(items[1].from, 15);
    assert_eq!(
        items[1].spec.get("class").and_then(Value::as_str),
        Some(CODE_PAD_END_CLASS)
    );
}

#[test]
fn toggle_flip_and_adjacent_list_auto_join() {
    with_reactive_root(|| {
        let ctrl =
            BlockEditorController::new_headless(None, Some(""), Vec::new()).expect("controller");
        let session = ctrl.session();

        // Insert a toggle block via controller.
        assert!(ctrl.convert_block(BlockKind::Toggle));
        let toggles = collect_toggles(session.state().doc());
        assert_eq!(toggles.len(), 1);
        assert!(toggles[0].open);

        // Flip toggle closed and back open.
        assert!(ctrl.flip_toggle(toggles[0].body_pos, true));
        assert!(!collect_toggles(session.state().doc())[0].open);
        assert!(ctrl.flip_toggle(toggles[0].body_pos, false));
        assert!(collect_toggles(session.state().doc())[0].open);

        // Build two adjacent bulletLists directly and verify join_adjacent_lists merges them.
        let two_lists = json!({
            "type": "doc",
            "content": [
                {
                    "type": "bulletList",
                    "content": [{
                        "type": "listItem",
                        "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "One" }] }]
                    }]
                },
                {
                    "type": "bulletList",
                    "content": [{
                        "type": "listItem",
                        "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Two" }] }]
                    }]
                }
            ]
        });
        set_doc_json(&session, two_lists).expect("two lists");
        let list_count = |doc: &nsh_base::rich_editor::model::Node| {
            doc.content()
                .iter()
                .filter(|n| n.ty().name() == "bulletList")
                .count()
        };
        assert_eq!(list_count(session.state().doc()), 2);
        assert!(join_adjacent_lists(&session));
        assert_eq!(list_count(session.state().doc()), 1);
        assert_eq!(session.state().doc().child(0).ty().name(), "bulletList");
        assert_eq!(session.state().doc().child(0).child_count(), 2);
    });
}

// --- ClickUp 12-Column Mechanics ---------------------------------------------

#[test]
fn clickup_column_math_redistribute_and_snap() {
    for count in 1..=MAX_COLUMNS {
        let widths = redistribute_columns_evenly(count);
        assert_eq!(widths.len(), count);
        let sum: u32 = widths.iter().sum();
        assert_eq!(sum, 100, "count={count} must sum to 100");
        assert!(
            widths.iter().all(|&w| w >= MIN_COLUMN_WIDTH),
            "every column width must be >= {MIN_COLUMN_WIDTH}"
        );
    }

    // Snapping within ±2% to 12-column boundaries and equal split.
    assert_eq!(snap_column_split(49, 100), (50, 50));
    assert_eq!(snap_column_split(52, 100), (50, 50));
    assert_eq!(snap_column_split(34, 100), (33, 67));
    assert_eq!(snap_column_split(24, 100), (25, 75));
    // Equal split of an asymmetric pair (total 60 -> 30/30).
    assert_eq!(snap_column_split(29, 60), (30, 30));
    // Clamping to MIN_COLUMN_WIDTH = 8.
    assert_eq!(snap_column_split(2, 50), (8, 42));
    assert_eq!(snap_column_split(48, 50), (42, 8));
}

#[test]
fn clickup_twelve_columns_add_cap_resize_reorder_duplicate_unwrap_and_undo() {
    with_reactive_root(|| {
        let ctrl =
            BlockEditorController::new_headless(None, Some(""), Vec::new()).expect("controller");
        let session = ctrl.session();

        // Insert a 2-column row.
        assert!(ctrl.convert_block(BlockKind::Columns2));
        let rows = collect_columns_rows(session.state().doc());
        assert_eq!(rows.len(), 1);
        let row_pos = rows[0].pos;
        assert_eq!(columns_info(session.state().doc(), row_pos).len(), 2);

        // Put distinct text in column 0 and column 1.
        let cols = columns_info(session.state().doc(), row_pos);
        ctrl.set_caret(cols[0].pos + 2);
        type_text(&session, "Alpha");
        let cols = columns_info(session.state().doc(), row_pos);
        ctrl.set_caret(cols[1].pos + 2);
        type_text(&session, "Beta");
        ctrl.sync_now();

        // Verify handle_target respects blocks inside a column and find_columns_around resolves it.
        let cols = columns_info(session.state().doc(), row_pos);
        let target = handle_target(session.state().doc(), cols[1].pos + 2).expect("handle in col");
        assert_eq!(target.column, Some(cols[1].pos));
        assert_eq!(
            find_columns_around(session.state().doc(), cols[1].pos + 2),
            Some((row_pos, 1))
        );

        // Resize adjacent pair in one undoable transaction via controller drag + commit.
        let divider = ColumnDivider {
            columns_pos: row_pos,
            left_index: 0,
            left_width_pct: 50,
            right_width_pct: 50,
            x: 300.0,
            y: 10.0,
            height: 100.0,
            row_width: 600.0,
        };
        ctrl.start_column_resize(divider, 300.0);
        // Drag left by -100px (-16.7% -> ~33%, snaps cleanly to 33/67).
        ctrl.move_column_resize(200.0);
        let preview = ctrl.column_resize.get_untracked().expect("resize preview");
        assert_eq!(
            (preview.current_left_pct, preview.current_right_pct),
            (33, 67)
        );
        assert!(ctrl.end_column_resize());
        let cols = columns_info(session.state().doc(), row_pos);
        assert_eq!((cols[0].width, cols[1].width), (33, 67));

        // Single undo restores (50, 50)!
        assert!(ctrl.undo());
        let cols = columns_info(session.state().doc(), row_pos);
        assert_eq!((cols[0].width, cols[1].width), (50, 50));

        // Resize directly via positions helper and reorder horizontally preserving widths & text.
        assert!(resize_column_pair(&session, row_pos, 0, 25, 75));
        assert!(move_column(&session, row_pos, 0, 1));
        let cols = columns_info(session.state().doc(), row_pos);
        assert_eq!((cols[0].width, cols[1].width), (75, 25));
        let row_node = session.state().doc().node_at(row_pos).unwrap();
        assert_eq!(row_node.child(0).text_content(), "Beta");
        assert_eq!(row_node.child(1).text_content(), "Alpha");

        // Distribute evenly -> (50, 50).
        assert!(distribute_columns(&session, row_pos));
        let cols = columns_info(session.state().doc(), row_pos);
        assert_eq!((cols[0].width, cols[1].width), (50, 50));

        // Duplicate column 0 -> 3 columns, duplicate copies "Beta".
        assert!(duplicate_column(&session, row_pos, 0));
        let cols = columns_info(session.state().doc(), row_pos);
        assert_eq!(cols.len(), 3);
        let row_node = session.state().doc().node_at(row_pos).unwrap();
        assert_eq!(row_node.child(0).text_content(), "Beta");
        assert_eq!(row_node.child(1).text_content(), "Beta");
        assert_eq!(row_node.child(2).text_content(), "Alpha");

        // Add columns all the way up to MAX_COLUMNS = 12; a 13th must be refused!
        for _ in 3..MAX_COLUMNS {
            assert!(add_column_at(&session, row_pos, 0));
        }
        let cols = columns_info(session.state().doc(), row_pos);
        assert_eq!(cols.len(), MAX_COLUMNS);
        assert_eq!(cols.iter().map(|c| c.width).sum::<u32>(), 100);
        assert!(
            !add_column_at(&session, row_pos, 0),
            "13th column must be refused"
        );
        assert!(
            !duplicate_column(&session, row_pos, 0),
            "duplicating at 12 columns must be refused"
        );
        assert_eq!(
            columns_info(session.state().doc(), row_pos).len(),
            MAX_COLUMNS
        );

        // Delete down to 2 columns, then delete one more -> unwraps survivor blocks directly into doc!
        for _ in 0..(MAX_COLUMNS - 2) {
            assert!(delete_column_at(&session, row_pos, 0));
        }
        assert_eq!(columns_info(session.state().doc(), row_pos).len(), 2);
        let row_before_unwrap = session.state().doc().node_at(row_pos).unwrap();
        let survivor_text = row_before_unwrap.child(1).text_content();
        assert_eq!(survivor_text, "Alpha");

        // Deleting column 0 unwraps column 1 ("Alpha") directly into parent doc!
        assert!(delete_column_at(&session, row_pos, 0));
        assert!(
            collect_columns_rows(session.state().doc()).is_empty(),
            "deleting from 2 to 1 column must unwrap the columns row"
        );
        assert_eq!(session.state().doc().child(0).ty().name(), "paragraph");
        assert_eq!(session.state().doc().child(0).text_content(), "Alpha");

        // Single undo restores the full 2-column row!
        assert!(ctrl.undo());
        let restored_rows = collect_columns_rows(session.state().doc());
        assert_eq!(restored_rows.len(), 1);
        assert_eq!(restored_rows[0].columns.len(), 2);
    });
}

#[test]
fn formatting_marks_semantic_text_colors_and_touch_actions() {
    with_reactive_root(|| {
        let ctrl = BlockEditorController::new_headless(None, Some("Hello world"), Vec::new())
            .expect("controller");
        let session = ctrl.session();

        // Select "Hello" (1..6).
        let mut tr = session.state().tr();
        tr.set_selection(TextSelection::create(session.state().doc(), 1, Some(6)));
        session.dispatch(tr).unwrap();
        ctrl.sync_now();

        assert!(ctrl.toggle_mark(MarkKind::Bold));
        assert!(ctrl.is_mark_active(MarkKind::Bold));
        assert!(ctrl.set_text_color(TextColorKind::Danger));
        assert_eq!(
            session.get_attributes("textStyle").get("color"),
            Some(&Value::from("danger"))
        );
        assert!(ctrl.unset_text_color());
        assert!(
            session
                .get_attributes("textStyle")
                .get("color")
                .is_none_or(Value::is_null)
        );

        // Touch action AddBelow inserts a new paragraph with `/` opening the slash menu.
        ctrl.set_caret(1);
        assert!(ctrl.run_touch_action(TouchActionKind::AddBelow));
        assert!(ctrl.slash.open.get_untracked());
        assert!(suggestion_state(&session.state(), SLASH_PLUGIN_KEY).is_some_and(|s| s.active));
    });
}
