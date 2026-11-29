//! RayX semantic role-based theme look, `RichEditorClasses`, and `RichEditorStyles`.
//!
//! Every color, border, radius, spacing step, shadow, and typography is read exclusively from
//! [`rayx_components::theme::roles`] — zero hardcoded hex colors.

use std::collections::BTreeMap;
use std::sync::Arc;

use nsh_base::rich_editor::view::{PartStyles, RichEditorClasses, RichEditorStyles};
use nsh_core::element::{Style, Typography};
use nsh_core::prelude::*;
use nsh_core::{BoxShadow, StyleDecl, StyleKey};
use rayx_components::theme::{IntentRoles, roles, value};

/// RayX role classes applied to inline code padding widget decorations (`CodePadsPlugin`).
pub const CODE_PAD_START_CLASS: &str = "w-1 h-4 bg-intent-neutral-bg-translucent rounded-l";
/// RayX role classes applied to the trailing inline code padding widget (`CodePadsPlugin`).
pub const CODE_PAD_END_CLASS: &str = "w-1 h-4 bg-intent-neutral-bg-translucent rounded-r";
/// RayX role classes applied to multi-block selection node decorations (`BlockRangePlugin`).
pub const BLOCK_RANGE_NODE_CLASS: &str = "bg-intent-primary-bg-translucent rounded-small";
/// RayX role classes applied to the active `/` slash suggestion range.
pub const SLASH_DECORATION_CLASS: &str = "text-surface-text-muted";
/// RayX role classes applied to the active `@` mention suggestion range.
pub const MENTION_DECORATION_CLASS: &str = "text-intent-primary-accent";

/// Minimum quantized column flex weight registered in [`rich_editor_styles`].
pub const MIN_STYLE_COLUMN_WIDTH: u32 = 8;
/// Maximum quantized column flex weight registered in [`rich_editor_styles`].
pub const MAX_STYLE_COLUMN_WIDTH: u32 = 100;

/// Snapshot of RayX semantic role values for BlockEditor chrome, popups, handles, and bars.
///
/// Read inside a `computed(|| BlockEditorLook::current())` memo so UI components react
/// automatically to color mode, accent, density, or custom theme overrides.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockEditorLook {
    // Surfaces
    pub surface_app: Hsla,
    pub surface_panel: Hsla,
    pub surface_panel_alt: Hsla,
    pub surface_overlay: Hsla,

    // Borders
    pub border: Hsla,
    pub border_muted: Hsla,

    // Text & semantic text roles
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_subtle: Hsla,
    pub link: Hsla,
    pub link_hover: Hsla,
    pub text_danger: Hsla,
    pub text_warning: Hsla,
    pub text_success: Hsla,
    pub text_info: Hsla,

    // Intents
    pub neutral_bg: Hsla,
    pub neutral_bg_hover: Hsla,
    pub neutral_bg_active: Hsla,
    pub neutral_bg_selected: Hsla,
    pub neutral_bg_translucent: Hsla,
    pub neutral_text: Hsla,

    pub primary_bg: Hsla,
    pub primary_bg_hover: Hsla,
    pub primary_bg_translucent: Hsla,
    pub primary_text: Hsla,
    pub primary_accent: Hsla,

    pub danger_bg: Hsla,
    pub danger_bg_hover: Hsla,
    pub danger_bg_translucent: Hsla,
    pub danger_text: Hsla,

    pub success_bg_translucent: Hsla,
    pub success_accent: Hsla,

    pub info_bg_translucent: Hsla,
    pub info_accent: Hsla,

    pub warning_bg_translucent: Hsla,
    pub warning_accent: Hsla,

    // Interaction
    pub focus_ring: Hsla,
    pub drag_border: Hsla,
    pub drop_target: Hsla,
    pub caret: Hsla,
    pub selection_bg: Hsla,

    // Spacing
    pub gap1: f32,
    pub gap2: f32,
    pub gap3: f32,
    pub gap4: f32,
    pub gap5: f32,
    pub gap6: f32,
    pub inset1: f32,
    pub inset2: f32,
    pub inset3: f32,
    pub inset4: f32,

    // Component level dimensions
    pub control_height_sm: f32,
    pub control_height: f32,
    pub row_height: f32,
    pub adornment_sm: f32,
    pub adornment: f32,

    // Radii
    pub radius_small: f32,
    pub radius_default: f32,
    pub radius_large: f32,
    pub radius_inner: f32,
    pub radius_popup: f32,
    pub radius_full: f32,

    // Border widths
    pub border_width_outline: f32,
    pub border_width_separator: f32,
    pub border_width_focus_ring: f32,

    // Elevation
    pub shadow_popup: Arc<[BoxShadow]>,
    pub shadow_sm: Arc<[BoxShadow]>,

    // Typography
    pub text_body: Typography,
    pub text_body_small: Typography,
    pub text_regular: Typography,
    pub text_small: Typography,
    pub text_label_bold: Typography,
    pub text_title_bold: Typography,
    pub text_code: Typography,
}

impl BlockEditorLook {
    /// Reads all semantic roles from the currently active RayX theme (reactive inside a binding).
    pub fn current() -> Self {
        let neutral = IntentRoles::NEUTRAL;
        let primary = IntentRoles::PRIMARY;
        let danger = IntentRoles::DANGER;
        let success = IntentRoles::SUCCESS;
        let info = IntentRoles::ALERT_INFO;
        let warning = IntentRoles::ALERT_WARNING;

        Self {
            surface_app: value(roles::SURFACE_APP),
            surface_panel: value(roles::SURFACE_PANEL1),
            surface_panel_alt: value(roles::SURFACE_PANEL2),
            surface_overlay: value(roles::SURFACE_OVERLAY),

            border: value(roles::SURFACE_BORDER),
            border_muted: value(roles::SURFACE_BORDER_MUTED),

            text: value(roles::SURFACE_TEXT),
            text_muted: value(roles::SURFACE_TEXT_MUTED),
            text_subtle: value(roles::SURFACE_TEXT_SUBTLE),
            link: value(roles::SURFACE_LINK),
            link_hover: value(roles::SURFACE_LINK_HOVER),
            text_danger: value(roles::SURFACE_TEXT_DANGER),
            text_warning: value(roles::SURFACE_TEXT_WARNING),
            text_success: value(roles::SURFACE_TEXT_SUCCESS),
            text_info: value(roles::SURFACE_TEXT_INFO),

            neutral_bg: value(neutral.bg),
            neutral_bg_hover: value(neutral.bg_hover),
            neutral_bg_active: value(neutral.bg_active),
            neutral_bg_selected: value(neutral.bg_selected),
            neutral_bg_translucent: value(neutral.bg_translucent),
            neutral_text: value(neutral.text),

            primary_bg: value(primary.bg),
            primary_bg_hover: value(primary.bg_hover),
            primary_bg_translucent: value(primary.bg_translucent),
            primary_text: value(primary.text),
            primary_accent: value(primary.accent),

            danger_bg: value(danger.bg),
            danger_bg_hover: value(danger.bg_hover),
            danger_bg_translucent: value(danger.bg_translucent),
            danger_text: value(danger.text),

            success_bg_translucent: value(success.bg_translucent),
            success_accent: value(success.accent),

            info_bg_translucent: value(info.bg_translucent),
            info_accent: value(info.accent),

            warning_bg_translucent: value(warning.bg_translucent),
            warning_accent: value(warning.accent),

            focus_ring: value(roles::INTERACTION_FOCUS_RING),
            drag_border: value(roles::INTERACTION_DRAG_BORDER),
            drop_target: value(roles::INTERACTION_DROP_TARGET),
            caret: value(roles::INTERACTION_CARET),
            selection_bg: value(roles::INTERACTION_TEXT_SELECTION_BG),

            gap1: value(roles::SPACING_GAP1),
            gap2: value(roles::SPACING_GAP2),
            gap3: value(roles::SPACING_GAP3),
            gap4: value(roles::SPACING_GAP4),
            gap5: value(roles::SPACING_GAP5),
            gap6: value(roles::SPACING_GAP6),
            inset1: value(roles::SPACING_INSET1),
            inset2: value(roles::SPACING_INSET2),
            inset3: value(roles::SPACING_INSET3),
            inset4: value(roles::SPACING_INSET4),

            control_height_sm: value(roles::SPACING_SMALL_LVL5_HEIGHT),
            control_height: value(roles::SPACING_DEFAULT_LVL5_HEIGHT),
            row_height: value(roles::SPACING_DEFAULT_LVL6_HEIGHT),
            adornment_sm: value(roles::SPACING_SMALL_LVL5_ADORNMENT_SIZE),
            adornment: value(roles::SPACING_DEFAULT_LVL5_ADORNMENT_SIZE),

            radius_small: value(roles::RADIUS_SMALL),
            radius_default: value(roles::RADIUS_DEFAULT),
            radius_large: value(roles::RADIUS_LARGE),
            radius_inner: value(roles::RADIUS_SMALL_INNER),
            radius_popup: value(roles::RADIUS_3),
            radius_full: value(roles::RADIUS_FULL),

            border_width_outline: value(roles::BORDER_WIDTH_OUTLINE),
            border_width_separator: value(roles::BORDER_WIDTH_SEPARATOR),
            border_width_focus_ring: value(roles::BORDER_WIDTH_FOCUS_RING),

            shadow_popup: value(roles::SHADOW_LG),
            shadow_sm: value(roles::SHADOW_SM),

            text_body: value(roles::TEXT_BODY1),
            text_body_small: value(roles::TEXT_BODY2),
            text_regular: value(roles::TEXT_DEFAULT_REGULAR),
            text_small: value(roles::TEXT_SMALL_REGULAR),
            text_label_bold: value(roles::TEXT_SMALL_TITLE1_BOLD),
            text_title_bold: value(roles::TEXT_DEFAULT_TITLE1_BOLD),
            text_code: value(roles::TEXT_DEFAULT_CODE),
        }
    }
}

/// RayX role-named Tailwind classes for every `RichEditor` part, node, and mark.
///
/// `pointer == true` leaves a left gutter (`pl-16`) for the hover block handle and toggle
/// chevrons; touch layouts use compact symmetric padding.
pub fn rich_editor_classes(pointer: bool) -> RichEditorClasses {
    let mut nodes = BTreeMap::new();
    nodes.insert("paragraph".into(), "text-body1 text-surface-text".into());
    nodes.insert("heading".into(), "text-surface-text".into());
    nodes.insert("heading[level=1]".into(), "text-h1".into());
    nodes.insert("heading[level=2]".into(), "text-h2".into());
    nodes.insert("heading[level=3]".into(), "text-h3".into());
    nodes.insert("heading[level=4]".into(), "text-h4".into());
    nodes.insert(
        "blockquote".into(),
        "border-l-2 border-surface-border pl-inset4 py-inset1 text-surface-text-muted gap-gap2"
            .into(),
    );
    nodes.insert(
        "codeBlock".into(),
        "rounded-default border border-surface-border-muted bg-surface-panel2 px-inset4 py-inset3 text-default-code text-surface-text"
            .into(),
    );
    nodes.insert("bulletList".into(), "pl-6 gap-gap1".into());
    nodes.insert("orderedList".into(), "pl-6 gap-gap1".into());
    nodes.insert("taskList".into(), "gap-gap1".into());
    nodes.insert("listItem".into(), "gap-gap1".into());
    nodes.insert("taskItem".into(), "gap-gap2 items-start".into());
    nodes.insert(
        "horizontalRule".into(),
        "h-px bg-surface-border-muted my-1".into(),
    );
    nodes.insert(
        "callout".into(),
        "gap-gap2 rounded-default border border-intent-primary-accent bg-intent-primary-bg-translucent px-inset4 py-inset3"
            .into(),
    );
    nodes.insert("columns".into(), "flex-row gap-gap4 items-start".into());
    nodes.insert("column".into(), "flex-1 min-w-0 gap-gap3".into());
    nodes.insert("toggle".into(), "gap-gap1 pl-7".into());
    nodes.insert(
        "toggleTitle".into(),
        "text-body1 font-medium text-surface-text".into(),
    );
    nodes.insert("toggleBody".into(), "gap-gap3".into());
    nodes.insert("toggleBody[open=false]".into(), "hidden".into());
    nodes.insert(
        "mention".into(),
        "rounded-small bg-intent-primary-bg-translucent px-1 text-intent-primary-accent font-medium"
            .into(),
    );
    nodes.insert("image".into(), "rounded-default max-w-full".into());
    nodes.insert(
        "table".into(),
        "border border-surface-border-muted rounded-small overflow-hidden".into(),
    );
    nodes.insert(
        "tableRow".into(),
        "border-b border-surface-border-muted".into(),
    );
    nodes.insert(
        "tableHeader".into(),
        "bg-surface-panel2 px-inset3 py-inset2 border-r border-surface-border-muted text-default-title1-bold text-surface-text"
            .into(),
    );
    nodes.insert(
        "tableCell".into(),
        "px-inset3 py-inset2 border-r border-surface-border-muted text-body1 text-surface-text"
            .into(),
    );

    let mut marks = BTreeMap::new();
    marks.insert("bold".into(), "font-bold".into());
    marks.insert("italic".into(), "italic".into());
    marks.insert("underline".into(), "underline".into());
    marks.insert("strike".into(), "line-through".into());
    marks.insert(
        "code".into(),
        "font-mono text-small-code bg-intent-neutral-bg-translucent".into(),
    );
    marks.insert(
        "highlight".into(),
        "bg-intent-primary-bg-translucent rounded-small-inner".into(),
    );
    marks.insert("link".into(), "text-surface-link underline".into());
    marks.insert(
        "textStyle[color=muted]".into(),
        "text-surface-text-muted".into(),
    );
    marks.insert(
        "textStyle[color=danger]".into(),
        "text-surface-text-danger".into(),
    );
    marks.insert(
        "textStyle[color=warning]".into(),
        "text-surface-text-warning".into(),
    );
    marks.insert(
        "textStyle[color=success]".into(),
        "text-surface-text-success".into(),
    );
    marks.insert(
        "textStyle[color=info]".into(),
        "text-surface-text-info".into(),
    );
    marks.insert(
        "textStyle[color=primary]".into(),
        "text-intent-primary-accent".into(),
    );

    let mut classes = RichEditorClasses::default();
    classes.root = Some(SharedString::from(
        "flex-1 bg-surface-panel1 text-surface-text",
    ));
    classes.content = Some(SharedString::from(if pointer {
        "gap-gap3 pl-16 pr-10 py-8"
    } else {
        "gap-gap3 px-inset5 py-inset6"
    }));
    classes.caret = Some(SharedString::from("bg-interaction-caret"));
    classes.selection = Some(SharedString::from("bg-interaction-text-selection-bg"));
    classes.placeholder = Some(SharedString::from("text-surface-text-subtle"));
    classes.gap_cursor = Some(SharedString::from("bg-interaction-caret"));
    classes.drop_cursor = Some(SharedString::from("bg-intent-primary-bg rounded-full"));
    classes.selected_node = Some(SharedString::from(BLOCK_RANGE_NODE_CLASS));
    classes.selected_cell = Some(SharedString::from("bg-intent-primary-bg-translucent"));
    classes.list_marker = Some(SharedString::from("text-surface-text-muted"));
    classes.task_checkbox = Some(SharedString::from(
        "w-4 h-4 rounded-small-inner border border-surface-border checked:bg-intent-primary-bg checked:border-intent-primary-bg",
    ));
    classes.table_grip = Some(SharedString::from(
        "bg-intent-neutral-bg-hover hover:bg-intent-primary-bg rounded-full",
    ));
    classes.table_resize_handle = Some(SharedString::from("bg-intent-primary-accent"));
    classes.table_drop_indicator = Some(SharedString::from("bg-intent-primary-bg rounded-full"));
    classes.nodes = Some(nodes);
    classes.marks = Some(marks);
    classes
}

/// Inline styles for `RichEditor`, pre-populating quantized ClickUp column widths
/// `column[width=8]`..`column[width=100]` with proportional `flex_grow`, `flex_basis: 0`,
/// and `min_width: 0`.
pub fn rich_editor_styles() -> RichEditorStyles {
    let mut node_styles = BTreeMap::new();
    let zero_basis = StyleKey::FlexBasis.length_value(Length::from(px(0.0))).ok();
    let zero_min_w = StyleKey::MinWidth.length_value(Length::from(px(0.0))).ok();

    for width in MIN_STYLE_COLUMN_WIDTH..=MAX_STYLE_COLUMN_WIDTH {
        let mut decls = Vec::with_capacity(3);
        if let Ok(grow) = StyleKey::FlexGrow.number_value(width as f32) {
            decls.push(StyleDecl::Set(StyleKey::FlexGrow, grow));
        }
        if let Some(basis) = zero_basis.clone() {
            decls.push(StyleDecl::Set(StyleKey::FlexBasis, basis));
        }
        if let Some(min_w) = zero_min_w.clone() {
            decls.push(StyleDecl::Set(StyleKey::MinWidth, min_w));
        }
        node_styles.insert(format!("column[width={width}]"), Style::from_decls(decls));
    }

    let mut styles = RichEditorStyles::default();
    styles.nodes = Some(PartStyles(node_styles));
    styles
}
