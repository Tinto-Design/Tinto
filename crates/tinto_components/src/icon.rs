//! `Icon`: Tinto's icon primitive (Figma `primitives/Icon`).
//!
//! Renders a single SVG glyph in a square box that inherits the surrounding text color via
//! `currentColor`. Works with both tree-shaken `data:image/svg+xml,...` constants from any
//! `nsh-icon-*` set (such as `nsh-icon-phosphor`) and `asset:/@<pkg>/...` URIs from `assets.toml`,
//! with zero dependency on `nsh-icon`.

use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

/// Square edge length preset for [`Icon`] (Figma `primitives/Icon`'s `size`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PropEnum)]
pub enum IconSize {
    /// 16 pt: dense UI and inline with small text.
    Small,
    /// 24 pt: standalone icons and comfortable layouts (the default).
    #[default]
    Default,
    /// 32 pt: empty states, app tiles, and prominent placements.
    Large,
    /// Explicit square edge length from [`IconProps::custom_size`] (defaults to 24 pt when unset).
    Custom,
}

impl IconSize {
    /// Every size preset, in Figma's order.
    pub const ALL: [IconSize; 4] = [
        IconSize::Small,
        IconSize::Default,
        IconSize::Large,
        IconSize::Custom,
    ];

    /// Square edge length in points for this preset, using `custom` (or `24.0` when unset or not
    /// a positive finite number) for [`IconSize::Custom`].
    pub fn points(self, custom: Option<f32>) -> f32 {
        match self {
            IconSize::Small => 16.0,
            IconSize::Default => 24.0,
            IconSize::Large => 32.0,
            IconSize::Custom => custom.filter(|v| v.is_finite() && *v > 0.0).unwrap_or(24.0),
        }
    }
}

/// The props of [`Icon`]: Figma's `primitives/Icon` properties plus optional stroke-width override
/// and accessibility label.
#[derive(Debug, Clone, PartialEq, Props)]
pub struct IconProps {
    /// Icon URI (`IconSrc`): a `data:image/svg+xml,...` constant from any `nsh-icon-*` set (such
    /// as `nsh-icon-phosphor`) or an `asset:/@<pkg>/...` URI from `assets.toml`.
    pub icon: Prop<SharedString>,
    /// Square size preset: `small` (16 pt), `default` (24 pt), `large` (32 pt), or `custom`.
    #[prop(default)]
    pub size: Prop<IconSize>,
    /// Explicit width and height in points when `size` is `custom` (defaults to 24 pt when
    /// omitted).
    pub custom_size: Prop<Option<f32>>,
    /// Optional `stroke-width` override for stroked SVG `data:` URIs (such as Lucide or Tabler);
    /// ignored on filled icons (such as Phosphor) and `asset:/` URIs.
    pub stroke_width: Prop<Option<f32>>,
    /// Accessible label when the icon stands alone and carries meaning; when omitted, the icon is
    /// decorative and hidden from assistive technologies.
    pub label: Prop<Option<SharedString>>,
}

/// A single symbol in a square box that takes the text color of its surroundings (`currentColor`).
///
/// Accepts either a `data:image/svg+xml,...` constant from any `nsh-icon-*` set (such as
/// `nsh-icon-phosphor`) or an `asset:/@<pkg>/...` URI from `assets.toml`. Icons are not
/// interactive on their own; place them inside a button or interactive container to make them
/// clickable.
///
/// When `label` is omitted, the icon is marked decorative and hidden from assistive technologies.
/// Provide `label` when the icon stands alone and communicates meaning without adjacent text.
///
/// # Rust
///
/// ```no_run
/// use nsh_core::prelude::*;
/// use tinto_components::icon::{IconSize, icon};
///
/// const DOT: &str = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' \
///     viewBox='0 0 24 24' fill='currentColor'%3E%3Ccircle cx='12' cy='12' r='4'/%3E%3C/svg%3E";
///
/// let _ = icon().icon(DOT).size(IconSize::Small);
/// ```
#[component]
pub fn Icon(props: IconProps) -> impl IntoElement {
    svg(move || {
        let src = props.icon.get();
        match props
            .stroke_width
            .get()
            .and_then(|width| with_stroke_width(&src, width))
        {
            Some(uri) => ImageSrc::from(uri),
            None => ImageSrc::from(src),
        }
    })
    .size(move || px(props.size.get().points(props.custom_size.get())))
    .flex_shrink_0()
    .accessible(move || {
        props
            .label
            .get()
            .as_deref()
            .is_some_and(|label| !label.is_empty())
    })
    .accessibility_elements_hidden(move || props.label.get().as_deref().is_none_or(str::is_empty))
    .role(AccessibilityRole::Image)
    .optional_label(move || props.label.get().filter(|label| !label.is_empty()))
}

/// Rewrites every `stroke-width='…'` (or `stroke-width="…"`) attribute on an inline SVG `data:`
/// URI to `width`. Returns `None` for non-SVG/non-`data:` URIs (such as `asset:/`), filled SVGs
/// without a `stroke-width` attribute, unchanged widths, or non-positive / non-finite widths.
pub(crate) fn with_stroke_width(uri: &str, width: f32) -> Option<String> {
    if !(width.is_finite() && width > 0.0) || !uri.starts_with("data:image/svg+xml") {
        return None;
    }
    const PREFIX: &str = "stroke-width=";
    if !uri.contains(PREFIX) {
        return None;
    }
    let width_str = width.to_string();
    let mut out = String::with_capacity(uri.len() + 8);
    let mut rest = uri;
    let mut changed = false;
    while let Some(start) = rest.find(PREFIX) {
        let after_prefix = start + PREFIX.len();
        let quote = match rest.as_bytes().get(after_prefix) {
            Some(b'\'') => '\'',
            Some(b'"') => '"',
            _ => {
                out.push_str(&rest[..after_prefix]);
                rest = &rest[after_prefix..];
                continue;
            }
        };
        let value_start = after_prefix + 1;
        let value_end = value_start + rest[value_start..].find(quote)?;
        changed |= rest[value_start..value_end] != width_str;
        out.push_str(&rest[..value_start]);
        out.push_str(&width_str);
        rest = &rest[value_end..];
    }
    out.push_str(rest);
    changed.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::{IconSize, with_stroke_width};

    #[test]
    fn size_presets_resolve_to_figma_points() {
        assert_eq!(IconSize::Small.points(None), 16.0);
        assert_eq!(IconSize::Default.points(None), 24.0);
        assert_eq!(IconSize::Large.points(None), 32.0);
        assert_eq!(IconSize::Custom.points(None), 24.0);
        assert_eq!(IconSize::Custom.points(Some(20.0)), 20.0);
        assert_eq!(IconSize::Custom.points(Some(0.0)), 24.0);
        assert_eq!(IconSize::Custom.points(Some(-4.0)), 24.0);
        assert_eq!(IconSize::Custom.points(Some(f32::NAN)), 24.0);
    }

    #[test]
    fn stroke_width_rewrites_only_stroked_svg_data_uris() {
        let stroked =
            "data:image/svg+xml,%3Csvg stroke-width='2'%3E%3Cpath stroke-width='2'/%3E%3C/svg%3E";
        assert_eq!(
            with_stroke_width(stroked, 1.5).as_deref(),
            Some(
                "data:image/svg+xml,%3Csvg stroke-width='1.5'%3E%3Cpath stroke-width='1.5'/%3E%3C/svg%3E"
            )
        );
        assert_eq!(with_stroke_width(stroked, 2.0), None);
        assert_eq!(with_stroke_width(stroked, 0.0), None);
        assert_eq!(with_stroke_width(stroked, -1.0), None);
        assert_eq!(with_stroke_width(stroked, f32::NAN), None);
        assert_eq!(with_stroke_width(stroked, f32::INFINITY), None);

        let double_quoted = "data:image/svg+xml,%3Csvg stroke-width=\"2\"%3E%3Cpath/%3E%3C/svg%3E";
        assert_eq!(
            with_stroke_width(double_quoted, 1.25).as_deref(),
            Some("data:image/svg+xml,%3Csvg stroke-width=\"1.25\"%3E%3Cpath/%3E%3C/svg%3E")
        );

        let filled = "data:image/svg+xml,%3Csvg viewBox='0 0 256 256' fill='currentColor'%3E%3Cpath d='M0 0'/%3E%3C/svg%3E";
        assert_eq!(with_stroke_width(filled, 1.5), None);

        let asset_uri = "asset:/@demo/icons/search.svg?stroke-width='2'";
        assert_eq!(with_stroke_width(asset_uri, 1.5), None);
    }
}
