//! Block catalog, inline formatting kinds, semantic text colors, touch actions, and mention items.

use nsh_core::prelude::JsObject;

use crate::icons::EditorIcon;

/// Grouping of blocks in the `/` slash menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockGroup {
    Style,
    Lists,
    Insert,
}

impl BlockGroup {
    /// Display header for this group in the slash menu.
    pub const fn label(self) -> &'static str {
        match self {
            BlockGroup::Style => "Style",
            BlockGroup::Lists => "Lists",
            BlockGroup::Insert => "Insert",
        }
    }
}

/// Every block type offered by the `/` slash menu, block "Turn into" menu, and floating toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockKind {
    Text,
    Heading1,
    Heading2,
    Heading3,
    Heading4,
    Quote,
    BulletList,
    NumberedList,
    TodoList,
    Code,
    Divider,
    Callout,
    Columns2,
    Columns3,
    Toggle,
    Table,
    Image,
}

/// Metadata describing one block entry in the `/` slash menu and menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockDescriptor {
    pub kind: BlockKind,
    pub id: &'static str,
    pub group: BlockGroup,
    pub title: &'static str,
    pub hint: &'static str,
    pub icon: EditorIcon,
    pub keywords: &'static str,
    /// Lists switch directly between list types; non-list blocks lift out of any enclosing list first.
    pub is_list: bool,
    /// Node name and optional numeric attribute (such as heading level) for active-state queries.
    pub node_match: Option<(&'static str, Option<u64>)>,
}

/// Complete ordered catalog of Notion/ClickUp blocks supported by `BlockEditor`.
pub const BLOCKS: &[BlockDescriptor] = &[
    BlockDescriptor {
        kind: BlockKind::Text,
        id: "text",
        group: BlockGroup::Style,
        title: "Text",
        hint: "Plain text, the start of everything",
        icon: EditorIcon::Paragraph,
        keywords: "paragraph plain p",
        is_list: false,
        node_match: Some(("paragraph", None)),
    },
    BlockDescriptor {
        kind: BlockKind::Heading1,
        id: "h1",
        group: BlockGroup::Style,
        title: "Heading 1",
        hint: "A big section heading",
        icon: EditorIcon::Heading1,
        keywords: "title h1 header",
        is_list: false,
        node_match: Some(("heading", Some(1))),
    },
    BlockDescriptor {
        kind: BlockKind::Heading2,
        id: "h2",
        group: BlockGroup::Style,
        title: "Heading 2",
        hint: "A medium heading",
        icon: EditorIcon::Heading2,
        keywords: "subtitle h2 header",
        is_list: false,
        node_match: Some(("heading", Some(2))),
    },
    BlockDescriptor {
        kind: BlockKind::Heading3,
        id: "h3",
        group: BlockGroup::Style,
        title: "Heading 3",
        hint: "A small heading",
        icon: EditorIcon::Heading3,
        keywords: "h3 header subheading",
        is_list: false,
        node_match: Some(("heading", Some(3))),
    },
    BlockDescriptor {
        kind: BlockKind::Heading4,
        id: "h4",
        group: BlockGroup::Style,
        title: "Heading 4",
        hint: "A compact subheading",
        icon: EditorIcon::Heading4,
        keywords: "h4 header subheading small",
        is_list: false,
        node_match: Some(("heading", Some(4))),
    },
    BlockDescriptor {
        kind: BlockKind::Quote,
        id: "quote",
        group: BlockGroup::Style,
        title: "Quote",
        hint: "Set a thought apart",
        icon: EditorIcon::Quote,
        keywords: "blockquote citation",
        is_list: false,
        node_match: Some(("blockquote", None)),
    },
    BlockDescriptor {
        kind: BlockKind::BulletList,
        id: "bullet",
        group: BlockGroup::Lists,
        title: "Bulleted list",
        hint: "A simple list of points",
        icon: EditorIcon::BulletList,
        keywords: "ul unordered bullets",
        is_list: true,
        node_match: Some(("bulletList", None)),
    },
    BlockDescriptor {
        kind: BlockKind::NumberedList,
        id: "numbered",
        group: BlockGroup::Lists,
        title: "Numbered list",
        hint: "A list that counts",
        icon: EditorIcon::NumberedList,
        keywords: "ol ordered steps",
        is_list: true,
        node_match: Some(("orderedList", None)),
    },
    BlockDescriptor {
        kind: BlockKind::TodoList,
        id: "todo",
        group: BlockGroup::Lists,
        title: "To-do list",
        hint: "Track tasks with checkboxes",
        icon: EditorIcon::TodoList,
        keywords: "task checkbox checklist",
        is_list: true,
        node_match: Some(("taskList", None)),
    },
    BlockDescriptor {
        kind: BlockKind::Code,
        id: "code",
        group: BlockGroup::Insert,
        title: "Code",
        hint: "Code with its own font",
        icon: EditorIcon::CodeBlock,
        keywords: "snippet pre fenced",
        is_list: false,
        node_match: Some(("codeBlock", None)),
    },
    BlockDescriptor {
        kind: BlockKind::Divider,
        id: "divider",
        group: BlockGroup::Insert,
        title: "Divider",
        hint: "A line between sections",
        icon: EditorIcon::Divider,
        keywords: "rule hr separator line",
        is_list: false,
        node_match: None,
    },
    BlockDescriptor {
        kind: BlockKind::Callout,
        id: "callout",
        group: BlockGroup::Insert,
        title: "Callout",
        hint: "Make writing stand out",
        icon: EditorIcon::Callout,
        keywords: "note tip aside highlight box",
        is_list: false,
        node_match: Some(("callout", None)),
    },
    BlockDescriptor {
        kind: BlockKind::Columns2,
        id: "columns2",
        group: BlockGroup::Insert,
        title: "2 columns",
        hint: "Two blocks side by side",
        icon: EditorIcon::Columns,
        keywords: "column columns layout split side two 2",
        is_list: false,
        node_match: None,
    },
    BlockDescriptor {
        kind: BlockKind::Columns3,
        id: "columns3",
        group: BlockGroup::Insert,
        title: "3 columns",
        hint: "Three blocks side by side",
        icon: EditorIcon::Columns,
        keywords: "column columns layout split side three 3",
        is_list: false,
        node_match: None,
    },
    BlockDescriptor {
        kind: BlockKind::Toggle,
        id: "toggle",
        group: BlockGroup::Insert,
        title: "Toggle",
        hint: "Hide and show what is inside",
        icon: EditorIcon::ToggleChevron,
        keywords: "collapse fold details expand",
        is_list: false,
        node_match: Some(("toggle", None)),
    },
    BlockDescriptor {
        kind: BlockKind::Table,
        id: "table",
        group: BlockGroup::Insert,
        title: "Table",
        hint: "Rows and columns",
        icon: EditorIcon::Table,
        keywords: "grid spreadsheet",
        is_list: false,
        node_match: Some(("table", None)),
    },
    BlockDescriptor {
        kind: BlockKind::Image,
        id: "image",
        group: BlockGroup::Insert,
        title: "Image",
        hint: "Embed a picture or diagram",
        icon: EditorIcon::Image,
        keywords: "img photo picture media",
        is_list: false,
        node_match: Some(("image", None)),
    },
];

/// Blocks displayed directly in the wide floating selection toolbar.
pub const BAR_BLOCKS: &[BlockKind] = &[
    BlockKind::Heading1,
    BlockKind::Heading2,
    BlockKind::Heading3,
    BlockKind::BulletList,
    BlockKind::TodoList,
];

/// Blocks displayed in the "Turn into" section of the block context menu.
pub const TURN_INTO_BLOCKS: &[BlockKind] = &[
    BlockKind::Text,
    BlockKind::Heading1,
    BlockKind::Heading2,
    BlockKind::Heading3,
    BlockKind::Heading4,
    BlockKind::Quote,
    BlockKind::BulletList,
    BlockKind::NumberedList,
    BlockKind::TodoList,
];

/// Returns the static [`BlockDescriptor`] for `kind`.
pub fn block_descriptor(kind: BlockKind) -> &'static BlockDescriptor {
    for desc in BLOCKS {
        if desc.kind == kind {
            return desc;
        }
    }
    &BLOCKS[0]
}

/// Filters [`BLOCKS`] by a case-insensitive substring match against title, id, and keywords.
pub fn filter_blocks(query: &str) -> Vec<&'static BlockDescriptor> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return BLOCKS.iter().collect();
    }
    BLOCKS
        .iter()
        .filter(|b| {
            b.title.to_ascii_lowercase().contains(&q)
                || b.id.to_ascii_lowercase().contains(&q)
                || b.keywords.to_ascii_lowercase().contains(&q)
        })
        .collect()
}

/// Inline formatting marks toggled from the floating format bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MarkKind {
    Bold,
    Italic,
    Underline,
    Strike,
    Code,
    Highlight,
}

impl MarkKind {
    /// Every inline mark in toolbar order.
    pub const ALL: [MarkKind; 6] = [
        MarkKind::Bold,
        MarkKind::Italic,
        MarkKind::Underline,
        MarkKind::Strike,
        MarkKind::Code,
        MarkKind::Highlight,
    ];

    /// ProseMirror schema mark name.
    pub const fn name(self) -> &'static str {
        match self {
            MarkKind::Bold => "bold",
            MarkKind::Italic => "italic",
            MarkKind::Underline => "underline",
            MarkKind::Strike => "strike",
            MarkKind::Code => "code",
            MarkKind::Highlight => "highlight",
        }
    }

    /// Human-readable accessible label.
    pub const fn label(self) -> &'static str {
        match self {
            MarkKind::Bold => "Bold",
            MarkKind::Italic => "Italic",
            MarkKind::Underline => "Underline",
            MarkKind::Strike => "Strikethrough",
            MarkKind::Code => "Code",
            MarkKind::Highlight => "Highlight",
        }
    }

    /// Tiptap command name used to toggle this mark.
    pub const fn toggle_command(self) -> &'static str {
        match self {
            MarkKind::Bold => "toggleBold",
            MarkKind::Italic => "toggleItalic",
            MarkKind::Underline => "toggleUnderline",
            MarkKind::Strike => "toggleStrike",
            MarkKind::Code => "toggleCode",
            MarkKind::Highlight => "toggleHighlight",
        }
    }

    /// Phosphor icon for this mark.
    pub const fn icon(self) -> EditorIcon {
        match self {
            MarkKind::Bold => EditorIcon::Bold,
            MarkKind::Italic => EditorIcon::Italic,
            MarkKind::Underline => EditorIcon::Underline,
            MarkKind::Strike => EditorIcon::Strike,
            MarkKind::Code => EditorIcon::InlineCode,
            MarkKind::Highlight => EditorIcon::Highlight,
        }
    }
}

/// Semantic Tinto text color roles supported by `textStyle[color=<name>]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextColorKind {
    Muted,
    Danger,
    Warning,
    Success,
    Info,
    Primary,
}

impl TextColorKind {
    /// All semantic text color choices in picker order.
    pub const ALL: [TextColorKind; 6] = [
        TextColorKind::Muted,
        TextColorKind::Danger,
        TextColorKind::Warning,
        TextColorKind::Success,
        TextColorKind::Info,
        TextColorKind::Primary,
    ];

    /// Value stored in the `textStyle` mark's `color` attribute.
    pub const fn name(self) -> &'static str {
        match self {
            TextColorKind::Muted => "muted",
            TextColorKind::Danger => "danger",
            TextColorKind::Warning => "warning",
            TextColorKind::Success => "success",
            TextColorKind::Info => "info",
            TextColorKind::Primary => "primary",
        }
    }

    /// Accessible label shown for this semantic color swatch.
    pub const fn label(self) -> &'static str {
        match self {
            TextColorKind::Muted => "Muted",
            TextColorKind::Danger => "Danger",
            TextColorKind::Warning => "Warning",
            TextColorKind::Success => "Success",
            TextColorKind::Info => "Info",
            TextColorKind::Primary => "Primary",
        }
    }

    /// Tinto role-named text color class matching `theme::rich_editor_classes`.
    pub const fn class(self) -> &'static str {
        match self {
            TextColorKind::Muted => "text-surface-text-muted",
            TextColorKind::Danger => "text-surface-text-danger",
            TextColorKind::Warning => "text-surface-text-warning",
            TextColorKind::Success => "text-surface-text-success",
            TextColorKind::Info => "text-surface-text-info",
            TextColorKind::Primary => "text-intent-primary-accent",
        }
    }
}

/// Block actions exposed in the mobile / touch action bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TouchActionKind {
    AddBelow,
    Outdent,
    Indent,
    MoveUp,
    MoveDown,
    Duplicate,
    Delete,
    Undo,
    Redo,
}

impl TouchActionKind {
    /// All touch bar actions in toolbar order.
    pub const ALL: [TouchActionKind; 9] = [
        TouchActionKind::AddBelow,
        TouchActionKind::Outdent,
        TouchActionKind::Indent,
        TouchActionKind::MoveUp,
        TouchActionKind::MoveDown,
        TouchActionKind::Duplicate,
        TouchActionKind::Delete,
        TouchActionKind::Undo,
        TouchActionKind::Redo,
    ];

    /// Accessible label for this action.
    pub const fn label(self) -> &'static str {
        match self {
            TouchActionKind::AddBelow => "Add a block below",
            TouchActionKind::Outdent => "Outdent",
            TouchActionKind::Indent => "Indent",
            TouchActionKind::MoveUp => "Move block up",
            TouchActionKind::MoveDown => "Move block down",
            TouchActionKind::Duplicate => "Duplicate block",
            TouchActionKind::Delete => "Delete block",
            TouchActionKind::Undo => "Undo",
            TouchActionKind::Redo => "Redo",
        }
    }

    /// Phosphor icon for this action.
    pub const fn icon(self) -> EditorIcon {
        match self {
            TouchActionKind::AddBelow => EditorIcon::Plus,
            TouchActionKind::Outdent => EditorIcon::Outdent,
            TouchActionKind::Indent => EditorIcon::Indent,
            TouchActionKind::MoveUp => EditorIcon::MoveUp,
            TouchActionKind::MoveDown => EditorIcon::MoveDown,
            TouchActionKind::Duplicate => EditorIcon::Copy,
            TouchActionKind::Delete => EditorIcon::Trash,
            TouchActionKind::Undo => EditorIcon::Undo,
            TouchActionKind::Redo => EditorIcon::Redo,
        }
    }
}

/// One candidate displayed in the `@` mention suggestion popup.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct MentionItem {
    /// Stable identifier persisted in the ProseMirror `mention` node's `id` attribute.
    pub id: String,
    /// Display label rendered inline (`@<label>`) and in the popup list.
    pub label: String,
    /// Optional secondary line in the popup (e.g. role, email, or handle).
    #[prop(skip_none)]
    pub subtitle: Option<String>,
}

/// Filters `items` by a case-insensitive match against `label`, `id`, or `subtitle`.
pub fn filter_mentions(items: &[MentionItem], query: &str) -> Vec<MentionItem> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return items.to_vec();
    }
    items
        .iter()
        .filter(|item| {
            item.label.to_ascii_lowercase().contains(&q)
                || item.id.to_ascii_lowercase().contains(&q)
                || item
                    .subtitle
                    .as_deref()
                    .is_some_and(|s| s.to_ascii_lowercase().contains(&q))
        })
        .cloned()
        .collect()
}
