//! TypeScript declarations and TSX mount tests for `tinto/components/blockeditor`:
//! verifies `set().undocumented()` is empty, asserts generated TS declarations for
//! `BlockEditor`, `BlockEditorProps`, `MentionItem`, and `BlockEditorApi`, verifies
//! `src/block_editor.meta.tsx`, and bundles + mounts `<BlockEditor />` from TSX.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use nsh_core::element::declarations;
use support::{Tsx, ui_sets};

const TSX: &str = r##"import { mount, signal, Text, View } from "nsh";
import { BlockEditor, type BlockEditorRef, type MentionItem } from "tinto/components/blockeditor";

const status = signal("mounting");
const people: MentionItem[] = [
  { id: "u1", label: "Alice Chen", subtitle: "Design" },
  { id: "u2", label: "Bob Martin" },
];

let editorRef: BlockEditorRef | null = null;

mount(() => (
  <View class="flex-1">
    <BlockEditor
      ref={(api) => {
        editorRef = api;
        if (api) {
          void (async () => {
            const text = await api.getText();
            const md = await api.getMarkdown();
            status.set(`mounted:${text.includes("TSX Block Title")}:${md.includes("# TSX Block Title")}`);
          })();
        }
      }}
      defaultMarkdown={"# TSX Block Title\n\nParagraph from TSX."}
      mentionItems={people}
      placeholder="Write something..."
      accessibilityLabel="Spec document"
    />
    <Text>{status()}</Text>
  </View>
));
"##;

#[test]
fn blockeditor_set_has_complete_docs_and_declares_contract_b_surface() {
    let set = tinto_components_blockeditor::set();
    assert_eq!(
        set.specifier(),
        Some(tinto_components_blockeditor::SPECIFIER)
    );
    assert_eq!(
        set.undocumented(),
        Vec::<String>::new(),
        "every exported component, prop, event, and method must have doc comments"
    );

    let ts = declarations(&set, &[]);
    for expected in [
        "export interface MentionItem {",
        "export interface BlockEditorProps",
        "defaultContent?:",
        "defaultMarkdown?:",
        "editable?: boolean;",
        "placeholder?:",
        "mentionItems?: (MentionItem)[];",
        "accessibilityLabel?:",
        "onChange?:",
        "onSelectionChange?:",
        "onFocus?:",
        "onBlur?:",
        "onImageDrop?:",
        "export interface BlockEditorRef {",
        "getJson(): Promise<unknown>;",
        "setJson(doc: unknown): Promise<void>;",
        "getMarkdown(): Promise<string>;",
        "setMarkdown(markdown: string): Promise<void>;",
        "getText(): Promise<string>;",
        "focus(): void;",
        "blur(): void;",
        "undo(): Promise<boolean>;",
        "redo(): Promise<boolean>;",
        "export declare const BlockEditor:",
    ] {
        assert!(ts.contains(expected), "missing `{expected}` in:\n{ts}");
    }
}

#[test]
fn block_editor_meta_file_exists_and_targets_blockeditor_specifier() {
    let meta = include_str!("../src/block_editor.meta.tsx");
    assert!(meta.contains("import { BlockEditor } from \"tinto/components/blockeditor\";"));
    assert!(meta.contains("ComponentMeta<typeof BlockEditor>"));
    for state in ["Default:", "Empty:", "ReadOnly:", "MarkdownInput:"] {
        assert!(
            meta.contains(state),
            "missing preview state `{state}` in block_editor.meta.tsx"
        );
    }
}

#[test]
fn tsx_bundles_and_mounts_block_editor_with_ref_api() {
    let mut app = Tsx::start_with(TSX, ui_sets());
    assert!(
        app.wait(|s| {
            s.by_test_id("block-editor").is_some()
                && s.has_text_containing("TSX Block Title")
                && s.text_node("mounted:true:true").is_some()
        }),
        "{:?}",
        app.screen.shown()
    );
    drop(app.engine);
}
