//! Tinto's component library for [NSH](https://github.com/dXnSix/nsh) apps: typed component looks,
//! look providers, machine-readable look schemas, and components on `nsh-base`'s behavior, for
//! Rust views and TSX screens alike.
//!
//! - [`theme`]: [`ComponentSize`](theme::ComponentSize), [`TintoLookProvider`](theme::TintoLookProvider),
//!   [`DefaultTintoLookProvider`](theme::DefaultTintoLookProvider), [`use_tinto_look`](theme::use_tinto_look),
//!   and [`look_schemas`](theme::look_schemas). Components ship sensible neutral Rust `Default`
//!   looks and never embed a theme document or hardcoded role names; workspaces bind their own
//!   design tokens to component looks via `*.look.json` or a custom [`TintoLookProvider`].
//! - The components, each built on `nsh-base` primitives (behavior, focus, keyboard and
//!   accessibility from `nsh-base`; visuals from its `*Look` struct via [`TintoLookProvider`]):
//!   [`Button`](button::Button), [`Select`](select::Select), [`Combobox`](combobox::Combobox),
//!   [`Dialog`](dialog::Dialog), [`HoverCard`](hover_card::HoverCard), [`Menu`](menu::Menu),
//!   [`SegmentedControl`](segmented_control::SegmentedControl), [`Tree`](tree::Tree),
//!   [`KeymapEditor`](keymap_editor::KeymapEditor), [`Icon`](icon::Icon).
//! - The layout components: [`AutoLayout`](auto_layout::AutoLayout) (resolving workspace spacing
//!   tokens directly via `nsh_core::element::token` as well as explicit point values) and
//!   [`Slot`](slot::Slot).
//! - [`meta`]: `ComponentMeta<C>`, `ComponentMetaExport`, `ComponentEditableMode`,
//!   `ComponentEditable`, `ComponentScope`, `ComponentStatus`, `MetaSection<P>`, `MetaState<P>`
//!   and `MetaServices`, the types of a component's previews declared in a `*.meta.tsx` file.
//!
//! The library is a UI set of its own, [`set`], imported as [`SPECIFIER`] (`tinto/components`):
//! the components, the meta files' types, and the library's [`look_schemas`](theme::look_schemas).
//!
//! ```no_run
//! use nsh_core::prelude::*;
//!
//! #[native_module("my-app/native")]
//! fn native(registry: &mut Registry) {
//!     registry.serve(tinto_components::set());
//! }
//! # fn main() {}
//! ```
//!
//! ```tsx
//! import { Button } from "tinto/components";
//!
//! <Button text="Save changes" variant="primary" onPress={save} />
//! ```
//!
//! Rust views use the constructors: `button().text("Save changes").variant(ButtonVariant::Primary)`.

pub mod auto_layout;
pub mod button;
pub mod combobox;
pub mod dialog;
pub mod hover_card;
pub mod icon;
pub mod keymap_editor;
pub mod menu;
pub mod meta;
pub mod segmented_control;
pub mod select;
pub mod slot;
pub mod theme;
pub mod tree;

use nsh_core::element::Registry;

/// What a Tinto view uses: the components and their props/look types, [`ComponentSize`](theme::ComponentSize),
/// [`TintoLookProvider`](theme::TintoLookProvider), and [`use_tinto_look`](theme::use_tinto_look). Names
/// that NSH's prelude also has (`Size`, `Components`, `Slot`, `SlotElement`) are not in it: `slot()`
/// makes Tinto's `Slot`, whose type is [`slot::Slot`] by its path.
pub mod prelude {
    pub use crate::auto_layout::{
        AutoLayout, AutoLayoutAlign, AutoLayoutDirection, AutoLayoutElement, AutoLayoutProps,
        AutoLayoutSizing, SpacingGap, SpacingInset, auto_layout,
    };
    pub use crate::button::{
        Button, ButtonElement, ButtonEvent, ButtonLook, ButtonProps, ButtonQuery, ButtonVariant,
        button,
    };
    pub use crate::combobox::{
        Combobox, ComboboxElement, ComboboxEvent, ComboboxItem, ComboboxLook, ComboboxProps,
        ComboboxQuery, combobox,
    };
    pub use crate::dialog::{
        Dialog, DialogElement, DialogEvent, DialogLook, DialogProps, dialog,
    };
    pub use crate::hover_card::{
        HoverCard, HoverCardElement, HoverCardEvent, HoverCardLook, HoverCardProps, hover_card,
    };
    pub use crate::icon::{Icon, IconElement, IconProps, IconSize, icon};
    pub use crate::keymap_editor::{
        KeymapEditor, KeymapEditorElement, KeymapEditorEvent, KeymapEditorLook, KeymapEditorProps,
        KeymapRecording, KeymapRow, KeymapSource, KeymapSourceFilter, keymap_editor,
    };
    pub use crate::menu::{
        ContextMenu, ContextMenuElement, ContextMenuEvent, ContextMenuProps, Menu, MenuElement,
        MenuEvent, MenuItem, MenuItemElement, MenuItemEvent, MenuItemLook, MenuItemProps,
        MenuItemQuery, MenuItemVariant, MenuPopupLook, MenuProps, MenuSeparator,
        MenuSeparatorElement, MenuSeparatorLook, MenuSeparatorProps, OpenChangeReason,
        context_menu, menu, menu_item, menu_separator,
    };
    pub use crate::segmented_control::{
        SegmentedControl, SegmentedControlElement, SegmentedControlEvent, SegmentedControlLook,
        SegmentedControlProps, SegmentedControlQuery, SegmentedItem, segmented_control,
    };
    pub use crate::select::{
        Select, SelectElement, SelectEvent, SelectLook, SelectOption, SelectProps, SelectQuery,
        SelectValue, select,
    };
    pub use crate::slot::{SlotLook, SlotProps, slot};
    pub use crate::theme::{
        ComponentSize, DefaultTintoLookProvider, TintoLookProvider, look_schemas, use_tinto_look,
        use_tinto_look_provider,
    };
    pub use crate::tree::{
        Tree, TreeApi, TreeElement, TreeEntry, TreeEvent, TreeItem, TreeLook, TreeProps, TreeQuery,
        tree,
    };
}

/// The specifier Tinto's component library is imported by, in apps and in the library's own
/// files: `import { Button } from "tinto/components"`.
pub const SPECIFIER: &str = "tinto/components";

/// Tinto's component library as a UI set of its own, [`SPECIFIER`]: its look schemas, the meta
/// files' types ([`meta`]), and the components. An app's set serves it
/// (`registry.serve(tinto_components::set())`; `#[tinto::native_module]` does).
pub fn set() -> Registry {
    let mut set = Registry::ui_set(SPECIFIER);
    set.look_schemas(theme::look_schemas())
        .ts_alias(meta::COMPONENT_EDITABLE_MODE)
        .ts_alias(meta::COMPONENT_EDITABLE)
        .ts_alias(meta::COMPONENT_SCOPE)
        .ts_alias(meta::COMPONENT_STATUS)
        .ts_alias(meta::COMPONENT_META)
        .ts_alias(meta::COMPONENT_META_EXPORT)
        .ts_alias(meta::META_SECTION)
        .ts_alias(meta::META_STATE)
        .ts_alias(meta::META_SERVICES)
        .ts_alias(meta::ICON_SRC)
        .ts_alias(meta::ILLUSTRATION_SRC)
        .ts_alias(meta::ASSET_REF)
        .register::<button::Button>()
        .register::<combobox::Combobox>()
        .register::<auto_layout::AutoLayout>()
        .register::<slot::Slot>()
        .register::<keymap_editor::KeymapEditor>()
        .register::<segmented_control::SegmentedControl>()
        .register::<menu::Menu>()
        .register::<menu::ContextMenu>()
        .register::<menu::MenuItem>()
        .register::<menu::MenuSeparator>()
        .register::<dialog::Dialog>()
        .register::<hover_card::HoverCard>()
        .register::<icon::Icon>()
        .register::<select::Select>()
        .register::<tree::Tree>();
    set
}
