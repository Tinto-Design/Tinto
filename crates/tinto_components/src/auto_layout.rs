//! `AutoLayout`: Tinto's container for several things, laid out as Figma's auto layout lays out a
//! frame.
//!
//! A thin wrapper: one view whose flex properties its props set, holding the app's children as
//! they are. Its props are Figma's auto layout properties: the direction, the gap between the
//! children (or `spaceBetween`, Figma's "Auto" spacing), the padding on every side or on each, the
//! alignment (Figma's nine positions), wrapping, and its own sizing along each axis (hug, fill or
//! fixed). Gap and padding accept either theme spacing roles (`gap1` … `gap8`, `inset1` … `inset8`,
//! `none`) or explicit point values (`Px(f32)`, JS numbers like `12`, or strings like `"12px"` /
//! `"12"`).
//!
//! **A child's sizing.** In Figma, hug, fill and fixed are each child's own, read against the auto
//! layout around it. JSX has no prop of a parent per child, so here they are each child's too:
//!
//! - An `AutoLayout` child sizes itself with its own `width` and `height` (`hug`, `fill`,
//!   `fixed` with `fixedWidth` / `fixedHeight`), read against the `AutoLayout` around it: `fill`
//!   along that one's direction grows to take the space left (`flex: 1`), across it stretches
//!   (`align-self: stretch`). It learns the direction from the context the `AutoLayout` around it
//!   provides, so nesting auto layouts is Figma's.
//! - Any other child (a `Button`, an app's component) hugs, at its natural size, as a component
//!   does in Figma. It fills or is fixed by the layout classes its `class` (Rust: its styles)
//!   gives it, which place a component without restyling it: `flex-1` fills along the
//!   `AutoLayout`'s direction, `self-stretch` fills across it, `w-[120px]` / `h-[40px]` fix it.
//!   A design tool writes them from the direction it reads in the `AutoLayout`'s props.

use nsh_core::element::{
    JsHost, JsIn, JsOwned, JsValue, PropError, StyleRefinement, Token, TsTypes,
};
use nsh_core::prelude::*;

/// The direction an [`AutoLayout`] puts its children in (Figma's direction).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PropEnum)]
pub enum AutoLayoutDirection {
    /// Top to bottom, a column: the default.
    #[default]
    Vertical,
    /// Start to end (left to right, or right to left in a right-to-left layout), a row.
    Horizontal,
}

/// Where an [`AutoLayout`] puts its children (Figma's nine alignment positions): the first word
/// is the vertical position, the second the horizontal one. With `spaceBetween`, the position
/// along the direction is the spread's, and only the one across it applies. Left and right are
/// the start and the end in a right-to-left layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PropEnum)]
pub enum AutoLayoutAlign {
    /// Top left: the default.
    #[default]
    TopLeft,
    /// Top, centered horizontally.
    Top,
    /// Top right.
    TopRight,
    /// Left, centered vertically.
    Left,
    /// Centered on both axes.
    Center,
    /// Right, centered vertically.
    Right,
    /// Bottom left.
    BottomLeft,
    /// Bottom, centered horizontally.
    Bottom,
    /// Bottom right.
    BottomRight,
}

impl AutoLayoutAlign {
    /// Every position, row by row from the top left.
    pub const ALL: [AutoLayoutAlign; 9] = [
        AutoLayoutAlign::TopLeft,
        AutoLayoutAlign::Top,
        AutoLayoutAlign::TopRight,
        AutoLayoutAlign::Left,
        AutoLayoutAlign::Center,
        AutoLayoutAlign::Right,
        AutoLayoutAlign::BottomLeft,
        AutoLayoutAlign::Bottom,
        AutoLayoutAlign::BottomRight,
    ];

    /// Its horizontal and vertical positions.
    pub const fn axes(self) -> (Place, Place) {
        use AutoLayoutAlign::*;
        let horizontal = match self {
            TopLeft | Left | BottomLeft => Place::Start,
            Top | Center | Bottom => Place::Center,
            TopRight | Right | BottomRight => Place::End,
        };
        let vertical = match self {
            TopLeft | Top | TopRight => Place::Start,
            Left | Center | Right => Place::Center,
            BottomLeft | Bottom | BottomRight => Place::End,
        };
        (horizontal, vertical)
    }
}

/// A position along one axis: an [`AutoLayoutAlign`]'s horizontal or vertical part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Place {
    /// The top, or the left (the start).
    Start,
    /// The middle.
    Center,
    /// The bottom, or the right (the end).
    End,
}

/// How an [`AutoLayout`] sizes itself along one axis (Figma's resizing), read against the
/// `AutoLayout` around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PropEnum)]
pub enum AutoLayoutSizing {
    /// As large as its content and padding: the default.
    #[default]
    Hug,
    /// Fills the `AutoLayout` around it: along its direction, the space its other children
    /// leave (`flex: 1`); across it, its whole breadth (`align-self: stretch`). Outside an
    /// `AutoLayout`, the parent is taken for a column, as a view is.
    Fill,
    /// The size `fixedWidth` or `fixedHeight` gives, in points (none given: its content's).
    Fixed,
}

/// Parses an explicit point length written as a number or `<number>px` string (`"12"`, `"12px"`,
/// `"12.5px"`). Negative lengths clamp to `0.0`; non-finite or non-numeric strings return `None`.
fn parse_px_str(text: &str) -> Option<f32> {
    let trimmed = text.trim();
    let num_str = trimmed
        .strip_suffix("px")
        .or_else(|| trimmed.strip_suffix("PX"))
        .unwrap_or(trimmed)
        .trim();
    let n: f32 = num_str.parse().ok()?;
    n.is_finite().then_some(n.max(0.0))
}

/// Resolves a named spacing token directly from the active NSH theme tokens, checking `<name>`
/// first and then `spacing-<name>`, falling back to `fallback` if not defined (or outside an
/// active runtime).
fn resolve_spacing_token(name: &str, fallback: f32) -> f32 {
    if nsh_core::element::runtime_entered() {
        if let Some(Token::Number(n)) = nsh_core::element::token(name) {
            return if n.is_finite() { n.max(0.0) } else { 0.0 };
        }
        let prefixed = format!("spacing-{name}");
        if let Some(Token::Number(n)) = nsh_core::element::token(&prefixed) {
            return if n.is_finite() { n.max(0.0) } else { 0.0 };
        }
    }
    fallback
}

/// The space between an [`AutoLayout`]'s children: a named spacing token (`gap1` … `gap8`, or any
/// custom workspace token name), an explicit length in points (`Px`), or none.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum SpacingGap {
    /// No space: the default.
    #[default]
    None,
    /// `gap1` / `spacing-gap1`: tightly related components.
    Gap1,
    /// `gap2` / `spacing-gap2`: related components.
    Gap2,
    /// `gap3` / `spacing-gap3`: form rows.
    Gap3,
    /// `gap4` / `spacing-gap4`: form rows and small groups.
    Gap4,
    /// `gap5` / `spacing-gap5`: groups.
    Gap5,
    /// `gap6` / `spacing-gap6`: sections.
    Gap6,
    /// `gap7` / `spacing-gap7`: large sections.
    Gap7,
    /// `gap8` / `spacing-gap8`: page regions.
    Gap8,
    /// Any custom workspace spacing token name resolved via `nsh_core::element::token`.
    Token(SharedString),
    /// An explicit gap in points (non-negative; negative values resolve to `0`).
    Px(f32),
}

impl SpacingGap {
    /// Every standard named gap step, none first.
    pub const ALL: [SpacingGap; 9] = [
        SpacingGap::None,
        SpacingGap::Gap1,
        SpacingGap::Gap2,
        SpacingGap::Gap3,
        SpacingGap::Gap4,
        SpacingGap::Gap5,
        SpacingGap::Gap6,
        SpacingGap::Gap7,
        SpacingGap::Gap8,
    ];

    /// The token name it looks up (`<name>`, then `spacing-<name>`); none for `None` and `Px`.
    pub fn token_name(&self) -> Option<&str> {
        match self {
            SpacingGap::None | SpacingGap::Px(_) => None,
            SpacingGap::Gap1 => Some("gap1"),
            SpacingGap::Gap2 => Some("gap2"),
            SpacingGap::Gap3 => Some("gap3"),
            SpacingGap::Gap4 => Some("gap4"),
            SpacingGap::Gap5 => Some("gap5"),
            SpacingGap::Gap6 => Some("gap6"),
            SpacingGap::Gap7 => Some("gap7"),
            SpacingGap::Gap8 => Some("gap8"),
            SpacingGap::Token(name) => Some(name.as_str()),
        }
    }

    /// Resolves to points: `0.0` for `None`, clamped non-negative points for `Px`, or the active
    /// theme's token value (with neutral spacing fallbacks for `gap1`..`gap8`).
    pub fn resolve(&self) -> f32 {
        match self {
            SpacingGap::None => 0.0,
            SpacingGap::Px(n) => {
                if n.is_finite() {
                    n.max(0.0)
                } else {
                    0.0
                }
            }
            SpacingGap::Gap1 => resolve_spacing_token("gap1", 2.0),
            SpacingGap::Gap2 => resolve_spacing_token("gap2", 4.0),
            SpacingGap::Gap3 => resolve_spacing_token("gap3", 8.0),
            SpacingGap::Gap4 => resolve_spacing_token("gap4", 12.0),
            SpacingGap::Gap5 => resolve_spacing_token("gap5", 16.0),
            SpacingGap::Gap6 => resolve_spacing_token("gap6", 24.0),
            SpacingGap::Gap7 => resolve_spacing_token("gap7", 32.0),
            SpacingGap::Gap8 => resolve_spacing_token("gap8", 48.0),
            SpacingGap::Token(name) => resolve_spacing_token(name.as_str(), 0.0),
        }
    }

    /// Parses a JS string spelling: `"none"`, `"gap1"` … `"gap8"`, a numeric/`px` string, or a
    /// custom workspace token name.
    pub fn from_js_str(text: &str) -> Option<Self> {
        let trimmed = text.trim();
        match trimmed {
            "" => None,
            "none" => Some(Self::None),
            "gap1" => Some(Self::Gap1),
            "gap2" => Some(Self::Gap2),
            "gap3" => Some(Self::Gap3),
            "gap4" => Some(Self::Gap4),
            "gap5" => Some(Self::Gap5),
            "gap6" => Some(Self::Gap6),
            "gap7" => Some(Self::Gap7),
            "gap8" => Some(Self::Gap8),
            other => {
                if let Some(px) = parse_px_str(other) {
                    Some(Self::Px(px))
                } else if !other.chars().any(char::is_whitespace) {
                    Some(Self::Token(SharedString::from(other.to_owned())))
                } else {
                    None
                }
            }
        }
    }
}

impl From<f32> for SpacingGap {
    fn from(points: f32) -> Self {
        Self::Px(if points.is_finite() {
            points.max(0.0)
        } else {
            0.0
        })
    }
}

impl JsValue for SpacingGap {
    fn ts_type(types: &mut TsTypes) -> String {
        types.declare("SpacingGap", |_| {
            "/** The space between an `AutoLayout`'s children: a spacing token (`gap1` … `gap8` or any custom workspace token), `none`, or an explicit point length (`number` or `\"12px\"`). */\nexport type SpacingGap = \"none\" | \"gap1\" | \"gap2\" | \"gap3\" | \"gap4\" | \"gap5\" | \"gap6\" | \"gap7\" | \"gap8\" | number | `${number}px` | (string & {});\n".to_owned()
        })
    }

    fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
        if let Some(n) = value.as_number() {
            if n.is_finite() {
                return Ok(Self::Px((n as f32).max(0.0)));
            }
            return Err(value.expected("a finite point number or a spacing token"));
        }
        if let Some(s) = value.as_string() {
            return Self::from_js_str(&s).ok_or_else(|| {
                value.expected(
                    "a spacing token (\"none\", \"gap1\"..\"gap8\", or a custom token name) or a point length (12, \"12px\")",
                )
            });
        }
        Err(value.expected(
            "a spacing token (\"none\", \"gap1\"..\"gap8\", or a custom token name) or a point length (12, \"12px\")",
        ))
    }

    fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
        let name = match self {
            Self::Px(n) => return n.to_js(host),
            Self::None => "none",
            Self::Gap1 => "gap1",
            Self::Gap2 => "gap2",
            Self::Gap3 => "gap3",
            Self::Gap4 => "gap4",
            Self::Gap5 => "gap5",
            Self::Gap6 => "gap6",
            Self::Gap7 => "gap7",
            Self::Gap8 => "gap8",
            Self::Token(name) => name.as_str(),
        };
        Ok(JsOwned::new(host, host.new_string(name)?))
    }
}

/// The padding inside an [`AutoLayout`], on one side or every side: a named spacing token
/// (`inset1` … `inset8`, or any custom workspace token name), an explicit length in points (`Px`),
/// or none.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum SpacingInset {
    /// No padding: the default.
    #[default]
    None,
    /// `inset1` / `spacing-inset1`.
    Inset1,
    /// `inset2` / `spacing-inset2`.
    Inset2,
    /// `inset3` / `spacing-inset3`.
    Inset3,
    /// `inset4` / `spacing-inset4`.
    Inset4,
    /// `inset5` / `spacing-inset5`.
    Inset5,
    /// `inset6` / `spacing-inset6`.
    Inset6,
    /// `inset7` / `spacing-inset7`.
    Inset7,
    /// `inset8` / `spacing-inset8`.
    Inset8,
    /// Any custom workspace spacing token name resolved via `nsh_core::element::token`.
    Token(SharedString),
    /// An explicit inset in points (non-negative; negative values resolve to `0`).
    Px(f32),
}

impl SpacingInset {
    /// Every standard named inset step, none first.
    pub const ALL: [SpacingInset; 9] = [
        SpacingInset::None,
        SpacingInset::Inset1,
        SpacingInset::Inset2,
        SpacingInset::Inset3,
        SpacingInset::Inset4,
        SpacingInset::Inset5,
        SpacingInset::Inset6,
        SpacingInset::Inset7,
        SpacingInset::Inset8,
    ];

    /// The token name it looks up (`<name>`, then `spacing-<name>`); none for `None` and `Px`.
    pub fn token_name(&self) -> Option<&str> {
        match self {
            SpacingInset::None | SpacingInset::Px(_) => None,
            SpacingInset::Inset1 => Some("inset1"),
            SpacingInset::Inset2 => Some("inset2"),
            SpacingInset::Inset3 => Some("inset3"),
            SpacingInset::Inset4 => Some("inset4"),
            SpacingInset::Inset5 => Some("inset5"),
            SpacingInset::Inset6 => Some("inset6"),
            SpacingInset::Inset7 => Some("inset7"),
            SpacingInset::Inset8 => Some("inset8"),
            SpacingInset::Token(name) => Some(name.as_str()),
        }
    }

    /// Resolves to points: `0.0` for `None`, clamped non-negative points for `Px`, or the active
    /// theme's token value (with neutral spacing fallbacks for `inset1`..`inset8`).
    pub fn resolve(&self) -> f32 {
        match self {
            SpacingInset::None => 0.0,
            SpacingInset::Px(n) => {
                if n.is_finite() {
                    n.max(0.0)
                } else {
                    0.0
                }
            }
            SpacingInset::Inset1 => resolve_spacing_token("inset1", 4.0),
            SpacingInset::Inset2 => resolve_spacing_token("inset2", 8.0),
            SpacingInset::Inset3 => resolve_spacing_token("inset3", 12.0),
            SpacingInset::Inset4 => resolve_spacing_token("inset4", 16.0),
            SpacingInset::Inset5 => resolve_spacing_token("inset5", 20.0),
            SpacingInset::Inset6 => resolve_spacing_token("inset6", 24.0),
            SpacingInset::Inset7 => resolve_spacing_token("inset7", 32.0),
            SpacingInset::Inset8 => resolve_spacing_token("inset8", 48.0),
            SpacingInset::Token(name) => resolve_spacing_token(name.as_str(), 0.0),
        }
    }

    /// Parses a JS string spelling: `"none"`, `"inset1"` … `"inset8"`, a numeric/`px` string, or a
    /// custom workspace token name.
    pub fn from_js_str(text: &str) -> Option<Self> {
        let trimmed = text.trim();
        match trimmed {
            "" => None,
            "none" => Some(Self::None),
            "inset1" => Some(Self::Inset1),
            "inset2" => Some(Self::Inset2),
            "inset3" => Some(Self::Inset3),
            "inset4" => Some(Self::Inset4),
            "inset5" => Some(Self::Inset5),
            "inset6" => Some(Self::Inset6),
            "inset7" => Some(Self::Inset7),
            "inset8" => Some(Self::Inset8),
            other => {
                if let Some(px) = parse_px_str(other) {
                    Some(Self::Px(px))
                } else if !other.chars().any(char::is_whitespace) {
                    Some(Self::Token(SharedString::from(other.to_owned())))
                } else {
                    None
                }
            }
        }
    }
}

impl From<f32> for SpacingInset {
    fn from(points: f32) -> Self {
        Self::Px(if points.is_finite() {
            points.max(0.0)
        } else {
            0.0
        })
    }
}

impl JsValue for SpacingInset {
    fn ts_type(types: &mut TsTypes) -> String {
        types.declare("SpacingInset", |_| {
            "/** The padding inside an `AutoLayout`: a spacing token (`inset1` … `inset8` or any custom workspace token), `none`, or an explicit point length (`number` or `\"16px\"`). */\nexport type SpacingInset = \"none\" | \"inset1\" | \"inset2\" | \"inset3\" | \"inset4\" | \"inset5\" | \"inset6\" | \"inset7\" | \"inset8\" | number | `${number}px` | (string & {});\n".to_owned()
        })
    }

    fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
        if let Some(n) = value.as_number() {
            if n.is_finite() {
                return Ok(Self::Px((n as f32).max(0.0)));
            }
            return Err(value.expected("a finite point number or an inset token"));
        }
        if let Some(s) = value.as_string() {
            return Self::from_js_str(&s).ok_or_else(|| {
                value.expected(
                    "an inset token (\"none\", \"inset1\"..\"inset8\", or a custom token name) or a point length (16, \"16px\")",
                )
            });
        }
        Err(value.expected(
            "an inset token (\"none\", \"inset1\"..\"inset8\", or a custom token name) or a point length (16, \"16px\")",
        ))
    }

    fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
        let name = match self {
            Self::Px(n) => return n.to_js(host),
            Self::None => "none",
            Self::Inset1 => "inset1",
            Self::Inset2 => "inset2",
            Self::Inset3 => "inset3",
            Self::Inset4 => "inset4",
            Self::Inset5 => "inset5",
            Self::Inset6 => "inset6",
            Self::Inset7 => "inset7",
            Self::Inset8 => "inset8",
            Self::Token(name) => name.as_str(),
        };
        Ok(JsOwned::new(host, host.new_string(name)?))
    }
}

/// The props of [`AutoLayout`]: Figma's auto layout properties.
#[derive(Debug, Clone, PartialEq, Props)]
pub struct AutoLayoutProps {
    /// The direction: `vertical` (the default, a column) or `horizontal` (a row).
    #[prop(default)]
    pub direction: Prop<AutoLayoutDirection>,
    /// The space between the children: a gap role (`gap1` … `gap8`), or `none` (the default).
    #[prop(default)]
    pub gap: Prop<SpacingGap>,
    /// Figma's "Auto" spacing: the children spread along the direction, the first and the last
    /// at the edges, and `gap` is the least space between them; `align` then places them across
    /// the direction only.
    #[prop(default)]
    pub space_between: Prop<bool>,
    /// The padding on every side: an inset role (`inset1` … `inset8`), or `none` (the default).
    #[prop(default)]
    pub padding: Prop<SpacingInset>,
    /// The padding at the top, instead of `padding`'s.
    pub padding_top: Prop<Option<SpacingInset>>,
    /// The padding on the right, instead of `padding`'s.
    pub padding_right: Prop<Option<SpacingInset>>,
    /// The padding at the bottom, instead of `padding`'s.
    pub padding_bottom: Prop<Option<SpacingInset>>,
    /// The padding on the left, instead of `padding`'s.
    pub padding_left: Prop<Option<SpacingInset>>,
    /// Where the children go: one of Figma's nine positions, `topLeft` by default.
    #[prop(default)]
    pub align: Prop<AutoLayoutAlign>,
    /// Wraps the children onto further lines when the next does not fit (Figma's wrap), the
    /// lines placed by `align` across the direction.
    #[prop(default)]
    pub wrap: Prop<bool>,
    /// The space between wrapped lines (Figma's spacing between rows); `gap`'s when unset.
    pub wrap_gap: Prop<Option<SpacingGap>>,
    /// Its width: `hug` its content (the default), `fill` the `AutoLayout` around it, or
    /// `fixed` at `fixedWidth`.
    #[prop(default)]
    pub width: Prop<AutoLayoutSizing>,
    /// Its height: `hug` its content (the default), `fill` the `AutoLayout` around it, or
    /// `fixed` at `fixedHeight`.
    #[prop(default)]
    pub height: Prop<AutoLayoutSizing>,
    /// Its width in points while `width` is `fixed`.
    pub fixed_width: Prop<Option<f32>>,
    /// Its height in points while `height` is `fixed`.
    pub fixed_height: Prop<Option<f32>>,
    /// The children, any number of them, laid out in order.
    pub children: Prop<Children>,
}

/// Tinto's container for several things: its children in a row or a column, spaced, padded and
/// aligned as Figma's auto layout lays out a frame.
///
/// A thin wrapper: one view whose flex properties its props set, holding the children as they
/// are. Its props are Figma's: `direction`, `gap` (a gap role) or `spaceBetween`, `padding` (an
/// inset role, on every side or each: `paddingTop` …), `align` (nine positions), `wrap` (and
/// `wrapGap`), and its own `width` and `height`: `hug`, `fill` or `fixed` (`fixedWidth`,
/// `fixedHeight`), read against the `AutoLayout` around it.
///
/// A child that is not an `AutoLayout` hugs; its `class` makes it fill (`flex-1` along the
/// direction, `self-stretch` across it) or fixes it (`w-[120px]`): see the module's docs. Several
/// things go into a component's slot through an `AutoLayout` put into it.
///
/// ```tsx
/// <AutoLayout direction="horizontal" gap="gap2" padding="inset3" align="left" width="fill">
///   <Button text="Cancel" />
///   <Button text="Save" variant="primary" />
/// </AutoLayout>
/// ```
///
/// # Rust
///
/// ```no_run
/// use nsh_core::prelude::*;
/// use tinto_components::auto_layout::{AutoLayoutDirection, SpacingGap, SpacingInset, auto_layout};
/// use tinto_components::button::button;
///
/// let _ = auto_layout()
///     .direction(AutoLayoutDirection::Horizontal)
///     .gap(SpacingGap::Gap2)
///     .padding(SpacingInset::Inset3)
///     .child(button().text("Cancel"))
///     .child(button().text("Save"));
/// ```
#[component]
pub fn AutoLayout(props: AutoLayoutProps) -> impl IntoElement {
    // The direction of the `AutoLayout` around this one (none outside one), read before this one
    // provides its own to its children.
    let parent = use_context::<ParentLayout>().and_then(|p| p.0);
    provide_context(ParentLayout(Some(props.direction)));

    // One memo of the spacing tokens it reads; it runs again when the theme or a spacing prop changes.
    let look = computed(move || {
        let pad = props.padding.get();
        Look::of(
            props.gap.get(),
            props.wrap_gap.get(),
            [
                props.padding_top.get(),
                props.padding_right.get(),
                props.padding_bottom.get(),
                props.padding_left.get(),
            ]
            .map(|side| side.unwrap_or_else(|| pad.clone())),
        )
    });

    view()
        .style_with(move |s| {
            let horizontal = props.direction.get() == AutoLayoutDirection::Horizontal;
            let (x, y) = props.align.get().axes();
            let (main, cross) = if horizontal { (x, y) } else { (y, x) };
            let s = if horizontal {
                s.flex_row()
            } else {
                s.flex_col()
            };
            let s = if props.space_between.get() {
                s.justify_between()
            } else {
                match main {
                    Place::Start => s.justify_start(),
                    Place::Center => s.justify_center(),
                    Place::End => s.justify_end(),
                }
            };
            let s = match cross {
                Place::Start => s.items_start(),
                Place::Center => s.items_center(),
                Place::End => s.items_end(),
            };
            let s = if props.wrap.get() {
                let s = s.flex_wrap();
                match cross {
                    Place::Start => s.content_start(),
                    Place::Center => s.content_center(),
                    Place::End => s.content_end(),
                }
            } else {
                s
            };
            let s = look.with(|l| {
                let (along, between) = (px(l.gap), px(l.wrap_gap));
                let s = if horizontal {
                    s.gap_x(along).gap_y(between)
                } else {
                    s.gap_y(along).gap_x(between)
                };
                let [top, right, bottom, left] = l.padding;
                s.pt(px(top)).pr(px(right)).pb(px(bottom)).pl(px(left))
            });
            // Its own size, against the `AutoLayout` around it (outside one, a column's).
            let in_row = parent.is_some_and(|p| p.get() == AutoLayoutDirection::Horizontal);
            let s = sized(
                s,
                props.width.get(),
                props.fixed_width.get(),
                in_row,
                Axis::Width,
            );
            sized(
                s,
                props.height.get(),
                props.fixed_height.get(),
                !in_row,
                Axis::Height,
            )
        })
        .child(props.children)
}

/// The direction of the `AutoLayout` a view is in, as each `AutoLayout` provides it to its
/// children (none: not directly in one; a `Slot` provides none, being the box around what it
/// holds).
#[derive(Clone, Copy)]
pub(crate) struct ParentLayout(pub(crate) Option<Prop<AutoLayoutDirection>>);

/// One axis of a box.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    Width,
    Height,
}

/// `s` sized along `axis` as `sizing` says: `along` when the axis is the direction of the
/// `AutoLayout` around it.
fn sized(
    s: StyleRefinement,
    sizing: AutoLayoutSizing,
    fixed: Option<f32>,
    along: bool,
    axis: Axis,
) -> StyleRefinement {
    match sizing {
        AutoLayoutSizing::Hug => s,
        AutoLayoutSizing::Fill if along => s.flex_1(),
        AutoLayoutSizing::Fill => s.self_stretch(),
        AutoLayoutSizing::Fixed => match (fixed, axis) {
            (None, _) => s,
            (Some(size), Axis::Width) => s.w(px(size)),
            (Some(size), Axis::Height) => s.h(px(size)),
        },
    }
}

/// The spacing an [`AutoLayout`] lays out with, for its gap and padding props: each field the
/// value of one of Tinto's roles (`theme::value`), or 0 for none. Public for the crate's tests
/// (`tests/auto_layout_roles.rs`), not API.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// The gap's role, between the children.
    pub gap: f32,
    /// The wrap gap's role (the gap's when unset), between wrapped lines.
    pub wrap_gap: f32,
    /// The padding's roles: top, right, bottom, left.
    pub padding: [f32; 4],
}

impl Look {
    /// The spacing of these props, read where the layout is (reactive in a binding): spacing tokens
    /// resolve directly from NSH's active tokens, raw `Px(n)` values pass through directly, and
    /// `None` is `0`.
    pub fn of(gap: SpacingGap, wrap_gap: Option<SpacingGap>, padding: [SpacingInset; 4]) -> Self {
        let resolved_gap = gap.resolve();
        let resolved_wrap = wrap_gap.as_ref().map_or(resolved_gap, SpacingGap::resolve);
        Look {
            gap: resolved_gap,
            wrap_gap: resolved_wrap,
            padding: [
                padding[0].resolve(),
                padding[1].resolve(),
                padding[2].resolve(),
                padding[3].resolve(),
            ],
        }
    }
}
