// BlockEditor's previews: states a design tool or gallery renders without executing arbitrary code.
// Every value is a literal matching Contract B (`tinto/components/blockeditor`).
import { BlockEditor } from "tinto/components/blockeditor";
import type { ComponentMeta } from "tinto/components";

export default {
  id: "block-editor",
  title: "BlockEditor",
  description:
    "Notion/ClickUp-style native block editor supporting ProseMirror JSON, Markdown import/export, slash commands, @mentions, semantic formatting, toggles, callouts, tables, and resizable 2–12 column layouts.",
  group: "Editors",
  component: BlockEditor,
  sections: [
    {
      title: "Documents",
      description:
        "Rich structured documents backed by lossless ProseMirror JSON or imported directly from GitHub-Flavored Markdown.",
      states: {
        Default: {
          props: {
            defaultContent: {
              type: "doc",
              content: [
                {
                  type: "heading",
                  attrs: { level: 1 },
                  content: [{ type: "text", text: "Q4 Product Launch" }],
                },
                {
                  type: "paragraph",
                  content: [
                    { type: "text", text: "Type " },
                    { type: "text", text: "/", marks: [{ type: "code" }] },
                    { type: "text", text: " for blocks or " },
                    { type: "text", text: "@", marks: [{ type: "code" }] },
                    { type: "text", text: " to mention teammates like " },
                    {
                      type: "mention",
                      attrs: { id: "alice", label: "Alice Chen", mentionSuggestionChar: "@" },
                    },
                    { type: "text", text: "." },
                  ],
                },
                {
                  type: "callout",
                  content: [
                    {
                      type: "paragraph",
                      content: [
                        {
                          type: "text",
                          text: "Hover any block for the left handle, or hover a column to resize and reorder.",
                        },
                      ],
                    },
                  ],
                },
                {
                  type: "columns",
                  content: [
                    {
                      type: "column",
                      attrs: { width: 50 },
                      content: [
                        {
                          type: "heading",
                          attrs: { level: 4 },
                          content: [{ type: "text", text: "Design Goals" }],
                        },
                        {
                          type: "taskList",
                          content: [
                            {
                              type: "taskItem",
                              attrs: { checked: true },
                              content: [
                                {
                                  type: "paragraph",
                                  content: [{ type: "text", text: "Unified Icon primitive" }],
                                },
                              ],
                            },
                            {
                              type: "taskItem",
                              attrs: { checked: false },
                              content: [
                                {
                                  type: "paragraph",
                                  content: [{ type: "text", text: "12-column resize chrome" }],
                                },
                              ],
                            },
                          ],
                        },
                      ],
                    },
                    {
                      type: "column",
                      attrs: { width: 50 },
                      content: [
                        {
                          type: "heading",
                          attrs: { level: 4 },
                          content: [{ type: "text", text: "Release Notes" }],
                        },
                        {
                          type: "toggle",
                          content: [
                            {
                              type: "toggleTitle",
                              content: [{ type: "text", text: "Rollout checklist" }],
                            },
                            {
                              type: "toggleBody",
                              attrs: { open: true },
                              content: [
                                {
                                  type: "paragraph",
                                  content: [{ type: "text", text: "Staged rollout across desktop platforms." }],
                                },
                              ],
                            },
                          ],
                        },
                      ],
                    },
                  ],
                },
              ],
            },
            mentionItems: [
              { id: "alice", label: "Alice Chen", subtitle: "Design Lead" },
              { id: "bob", label: "Bob Martin", subtitle: "Systems Engineer" },
            ],
          },
        },
        Empty: {
          props: {
            placeholder: "Type '/' for blocks",
          },
        },
        ReadOnly: {
          props: {
            editable: false,
            defaultMarkdown:
              "## Read-only specification\n\nContent remains selectable and copyable while editing controls stay hidden.",
          },
        },
        MarkdownInput: {
          props: {
            defaultMarkdown:
              "# Markdown Document\n\n#### Compact H4 Subheading\n\n- **Bold**, *italic*, ~~strike~~, and `inline code`\n- Automatic conversion to ProseMirror JSON\n\n> Good tools disappear: people remember the work, not the editor.",
          },
        },
      },
    },
  ],
} satisfies ComponentMeta<typeof BlockEditor>;
