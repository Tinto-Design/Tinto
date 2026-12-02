//! Phosphor icon catalog for [`tinto_components_blockeditor`](crate).
//!
//! Every icon used by the block editor is enumerated here and mapped statically to a
//! `nsh_icon_phosphor::Phosphor::*` constant. Because `nsh-icon-phosphor`'s `all` feature is
//! never enabled, LLVM dead-code elimination compiles only these referenced glyphs into binaries.

use nsh_core::prelude::SharedString;
use nsh_icon_phosphor::{Icon, Phosphor};

/// Typed icon identifiers for all block editor chrome, menus, and toolbars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EditorIcon {
    // Block types
    Paragraph,
    Heading1,
    Heading2,
    Heading3,
    Heading4,
    Quote,
    BulletList,
    NumberedList,
    TodoList,
    CodeBlock,
    Divider,
    Callout,
    Columns,
    ToggleChevron,
    Table,
    Image,
    Mention,

    // Inline formatting & links
    Bold,
    Italic,
    Underline,
    Strike,
    InlineCode,
    Highlight,
    Link,
    Unlink,
    Palette,
    TextColor,
    Pencil,
    ExternalLink,

    // Controls, navigation & block actions
    Check,
    Close,
    ChevronLeft,
    ChevronRight,
    Plus,
    Grip,
    GripHorizontal,
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    Copy,
    Trash,
    Undo,
    Redo,
    Indent,
    Outdent,

    // ClickUp-style column controls
    AddColumnLeft,
    AddColumnRight,
    DistributeColumns,
}

impl EditorIcon {
    /// All icon variants defined by the block editor.
    pub const ALL: [EditorIcon; 49] = [
        EditorIcon::Paragraph,
        EditorIcon::Heading1,
        EditorIcon::Heading2,
        EditorIcon::Heading3,
        EditorIcon::Heading4,
        EditorIcon::Quote,
        EditorIcon::BulletList,
        EditorIcon::NumberedList,
        EditorIcon::TodoList,
        EditorIcon::CodeBlock,
        EditorIcon::Divider,
        EditorIcon::Callout,
        EditorIcon::Columns,
        EditorIcon::ToggleChevron,
        EditorIcon::Table,
        EditorIcon::Image,
        EditorIcon::Mention,
        EditorIcon::Bold,
        EditorIcon::Italic,
        EditorIcon::Underline,
        EditorIcon::Strike,
        EditorIcon::InlineCode,
        EditorIcon::Highlight,
        EditorIcon::Link,
        EditorIcon::Unlink,
        EditorIcon::Palette,
        EditorIcon::TextColor,
        EditorIcon::Pencil,
        EditorIcon::ExternalLink,
        EditorIcon::Check,
        EditorIcon::Close,
        EditorIcon::ChevronLeft,
        EditorIcon::ChevronRight,
        EditorIcon::Plus,
        EditorIcon::Grip,
        EditorIcon::GripHorizontal,
        EditorIcon::MoveUp,
        EditorIcon::MoveDown,
        EditorIcon::MoveLeft,
        EditorIcon::MoveRight,
        EditorIcon::Copy,
        EditorIcon::Trash,
        EditorIcon::Undo,
        EditorIcon::Redo,
        EditorIcon::Indent,
        EditorIcon::Outdent,
        EditorIcon::AddColumnLeft,
        EditorIcon::AddColumnRight,
        EditorIcon::DistributeColumns,
    ];

    /// Resolves this editor icon to its compile-time Phosphor [`Icon`] constant.
    pub const fn icon(self) -> Icon {
        match self {
            EditorIcon::Paragraph => Phosphor::Paragraph,
            EditorIcon::Heading1 => Phosphor::TextHOne,
            EditorIcon::Heading2 => Phosphor::TextHTwo,
            EditorIcon::Heading3 => Phosphor::TextHThree,
            EditorIcon::Heading4 => Phosphor::TextHFour,
            EditorIcon::Quote => Phosphor::Quotes,
            EditorIcon::BulletList => Phosphor::ListBullets,
            EditorIcon::NumberedList => Phosphor::ListNumbers,
            EditorIcon::TodoList => Phosphor::ListChecks,
            EditorIcon::CodeBlock => Phosphor::CodeBlock,
            EditorIcon::Divider => Phosphor::Minus,
            EditorIcon::Callout => Phosphor::Info,
            EditorIcon::Columns => Phosphor::Columns,
            EditorIcon::ToggleChevron => Phosphor::CaretRight,
            EditorIcon::Table => Phosphor::Table,
            EditorIcon::Image => Phosphor::Image,
            EditorIcon::Mention => Phosphor::At,
            EditorIcon::Bold => Phosphor::TextB,
            EditorIcon::Italic => Phosphor::TextItalic,
            EditorIcon::Underline => Phosphor::TextUnderline,
            EditorIcon::Strike => Phosphor::TextStrikethrough,
            EditorIcon::InlineCode => Phosphor::Code,
            EditorIcon::Highlight => Phosphor::Highlighter,
            EditorIcon::Link => Phosphor::Link,
            EditorIcon::Unlink => Phosphor::LinkBreak,
            EditorIcon::Palette => Phosphor::Palette,
            EditorIcon::TextColor => Phosphor::TextAa,
            EditorIcon::Pencil => Phosphor::PencilSimple,
            EditorIcon::ExternalLink => Phosphor::ArrowSquareOut,
            EditorIcon::Check => Phosphor::Check,
            EditorIcon::Close => Phosphor::X,
            EditorIcon::ChevronLeft => Phosphor::CaretLeft,
            EditorIcon::ChevronRight => Phosphor::CaretRight,
            EditorIcon::Plus => Phosphor::Plus,
            EditorIcon::Grip => Phosphor::DotsSixVertical,
            EditorIcon::GripHorizontal => Phosphor::DotsSix,
            EditorIcon::MoveUp => Phosphor::ArrowUp,
            EditorIcon::MoveDown => Phosphor::ArrowDown,
            EditorIcon::MoveLeft => Phosphor::ArrowLeft,
            EditorIcon::MoveRight => Phosphor::ArrowRight,
            EditorIcon::Copy => Phosphor::Copy,
            EditorIcon::Trash => Phosphor::Trash,
            EditorIcon::Undo => Phosphor::ArrowCounterClockwise,
            EditorIcon::Redo => Phosphor::ArrowClockwise,
            EditorIcon::Indent => Phosphor::TextIndent,
            EditorIcon::Outdent => Phosphor::TextOutdent,
            EditorIcon::AddColumnLeft => Phosphor::ColumnsPlusLeft,
            EditorIcon::AddColumnRight => Phosphor::ColumnsPlusRight,
            EditorIcon::DistributeColumns => Phosphor::SplitHorizontal,
        }
    }

    /// The `data:image/svg+xml,...` URI for this Phosphor glyph, ready for
    /// [`tinto_components::icon::icon`].
    pub const fn data_uri(self) -> &'static str {
        self.icon().data_uri()
    }

    /// Borrowed [`SharedString`] wrapping [`Self::data_uri`].
    pub fn shared_uri(self) -> SharedString {
        SharedString::from(self.data_uri())
    }
}
