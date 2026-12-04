//! Parser, validator, and value resolver for workspace `*.look.json` files.
//!
//! A `*.look.json` file maps workspace design tokens (via `{tokenName}` references or concrete
//! `nsh-theme` JSON literals) directly onto component `*Look` fields using orthogonal `when`/`set`
//! rules:
//!
//! ```json
//! {
//!   "$schema": "https://tinto.dev/schemas/look-v1.json",
//!   "components": {
//!     "Button": [
//!       { "when": {}, "set": { "border": "{surface-border}" } },
//!       { "when": { "variant": "primary" }, "set": { "bg": "{intent-primary-bg}" } }
//!     ]
//!   }
//! }
//! ```
//!
//! Unqualified component keys (`"Button"`) normalize to `"tinto/components::Button"`. Qualified
//! keys use `"<library>::<Component>"` (e.g. `"nsh/base::Base"`,
//! `"tinto/components/blockeditor::BlockEditor"`).

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use nsh_core::color::{Hsla, Rgba};
use nsh_core::element::{
    Blur, BlurKind, Border, ComponentLookSchema, LookFieldType, Tokens, Typography,
};
use nsh_core::geometry::px;
use nsh_core::{BorderStyle, BoxShadow, Color, LineHeight, Points};
use nsh_theme::{Member, ThemeDocument, Value, ValueType};
use serde::{Deserialize, Serialize};

/// Default library prefix applied to unqualified component keys (`"Button"` ->
/// `"tinto/components::Button"`).
pub const DEFAULT_COMPONENT_LIBRARY: &str = "tinto/components";

/// A parsed `*.look.json` document.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LookDocument {
    /// Optional `$schema` URI.
    pub schema: Option<String>,
    /// Normalized component key (`"<library>::<Component>"`) -> ordered list of rules.
    pub components: BTreeMap<String, Vec<LookRule>>,
}

impl LookDocument {
    /// Returns the rules for `component_key` (accepting either qualified or unqualified keys).
    pub fn rules_for(&self, component_key: &str) -> &[LookRule] {
        let normalized = normalize_component_key(component_key);
        self.components
            .get(&normalized)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

/// One `when`/`set` rule for a component in `*.look.json`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LookRule {
    /// Axis predicates that must all match (`"variant" => "primary"`, `"outlined" => "true"`).
    pub when: BTreeMap<String, String>,
    /// CamelCase field assignments applied in order when `when` matches.
    pub set: BTreeMap<String, LookValueExpr>,
}

/// A field value expression in a `*.look.json` rule's `"set"` object.
#[derive(Debug, Clone, PartialEq)]
pub enum LookValueExpr {
    /// A `{tokenName}` reference resolved against the active [`Tokens`].
    Reference(String),
    /// A concrete JSON literal matching `nsh-theme` value syntax (`"#RRGGBBAA"`, `12`, typography
    /// object, shadow array, etc.).
    Literal(serde_json::Value),
}

/// A validation diagnostic emitted by [`validate_look_json`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LookDiagnostic {
    /// Diagnostic code:
    /// - `"look-invalid-json"`
    /// - `"look-unknown-component"`
    /// - `"look-unknown-axis"`
    /// - `"look-unknown-field"`
    /// - `"look-missing-token"`
    /// - `"look-type-mismatch"`
    pub code: String,
    /// Human-readable diagnostic description.
    pub message: String,
    /// Component key where the problem occurred, if applicable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component: Option<String>,
    /// Field or axis name where the problem occurred, if applicable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}

/// Normalizes a component key: unqualified names (`"Button"`) become
/// `"tinto/components::Button"`; qualified keys (`"nsh/base::Base"`) are kept as-is.
pub fn normalize_component_key(key: &str) -> String {
    if key.contains("::") {
        key.to_owned()
    } else {
        format!("{DEFAULT_COMPONENT_LIBRARY}::{key}")
    }
}

/// Parses a `*.look.json` string into a [`LookDocument`].
pub fn parse_look_json(json: &str) -> Result<LookDocument, String> {
    let root: serde_json::Value =
        serde_json::from_str(json).map_err(|error| format!("invalid JSON: {error}"))?;
    let Some(root_obj) = root.as_object() else {
        return Err("look document root must be a JSON object".to_owned());
    };

    let schema = match root_obj.get("$schema") {
        None | Some(serde_json::Value::Null) => None,
        Some(serde_json::Value::String(s)) => Some(s.clone()),
        Some(_) => return Err("`$schema` must be a string".to_owned()),
    };

    let components_val = root_obj
        .get("components")
        .ok_or_else(|| "look document must contain a `components` object".to_owned())?;
    let Some(components_obj) = components_val.as_object() else {
        return Err("`components` must be a JSON object".to_owned());
    };

    let mut components = BTreeMap::new();
    for (raw_key, rules_val) in components_obj {
        if raw_key.trim().is_empty() {
            return Err("component key in `components` must not be empty".to_owned());
        }
        let Some(rules_arr) = rules_val.as_array() else {
            return Err(format!(
                "component `{raw_key}` must map to an array of rules"
            ));
        };
        let mut parsed_rules = Vec::with_capacity(rules_arr.len());
        for (idx, rule_val) in rules_arr.iter().enumerate() {
            let Some(rule_obj) = rule_val.as_object() else {
                return Err(format!("rule #{idx} for `{raw_key}` must be a JSON object"));
            };
            let mut when = BTreeMap::new();
            if let Some(when_val) = rule_obj.get("when") {
                let Some(when_obj) = when_val.as_object() else {
                    return Err(format!(
                        "`when` in rule #{idx} for `{raw_key}` must be a JSON object"
                    ));
                };
                for (axis, expected) in when_obj {
                    let expected_str = match expected {
                        serde_json::Value::String(s) => s.clone(),
                        serde_json::Value::Bool(b) => b.to_string(),
                        _ => {
                            return Err(format!(
                                "`when.{axis}` in rule #{idx} for `{raw_key}` must be a string or boolean"
                            ));
                        }
                    };
                    when.insert(axis.clone(), expected_str);
                }
            }

            let set_val = rule_obj.get("set").ok_or_else(|| {
                format!("rule #{idx} for `{raw_key}` must contain a `set` object")
            })?;
            let Some(set_obj) = set_val.as_object() else {
                return Err(format!(
                    "`set` in rule #{idx} for `{raw_key}` must be a JSON object"
                ));
            };
            let mut set = BTreeMap::new();
            for (field, value) in set_obj {
                set.insert(field.clone(), parse_value_expr(value));
            }
            parsed_rules.push(LookRule { when, set });
        }
        let normalized = normalize_component_key(raw_key);
        components
            .entry(normalized)
            .or_insert_with(Vec::new)
            .extend(parsed_rules);
    }

    Ok(LookDocument { schema, components })
}

fn parse_value_expr(value: &serde_json::Value) -> LookValueExpr {
    if let serde_json::Value::String(s) = value
        && let Some(inner) = s.strip_prefix('{').and_then(|rest| rest.strip_suffix('}'))
        && !inner.is_empty()
        && !inner.contains('{')
        && !inner.contains('}')
    {
        return LookValueExpr::Reference(inner.to_owned());
    }
    LookValueExpr::Literal(value.clone())
}

/// Validates a `*.look.json` string against exported [`ComponentLookSchema`]s and (optionally)
/// the workspace's active [`ThemeDocument`].
pub fn validate_look_json(
    json: &str,
    schemas: &[ComponentLookSchema],
    theme: Option<&ThemeDocument>,
) -> Vec<LookDiagnostic> {
    let doc = match parse_look_json(json) {
        Ok(doc) => doc,
        Err(reason) => {
            return vec![LookDiagnostic {
                code: "look-invalid-json".to_owned(),
                message: reason,
                component: None,
                field: None,
            }];
        }
    };

    let schema_map: HashMap<String, &ComponentLookSchema> = schemas
        .iter()
        .map(|s| (format!("{}::{}", s.library, s.component), s))
        .collect();

    let mut diagnostics = Vec::new();
    for (component_key, rules) in &doc.components {
        let Some(schema) = schema_map.get(component_key) else {
            diagnostics.push(LookDiagnostic {
                code: "look-unknown-component".to_owned(),
                message: format!("unknown component `{component_key}` in look mapping"),
                component: Some(component_key.clone()),
                field: None,
            });
            continue;
        };

        let axes: HashMap<&str, &[String]> = schema
            .axes
            .iter()
            .map(|a| (a.name.as_str(), a.values.as_slice()))
            .collect();
        let fields: HashMap<&str, LookFieldType> = schema
            .fields
            .iter()
            .map(|f| (f.name.as_str(), f.field_type))
            .collect();

        for rule in rules {
            for (axis, expected) in &rule.when {
                match axes.get(axis.as_str()) {
                    None => diagnostics.push(LookDiagnostic {
                        code: "look-unknown-axis".to_owned(),
                        message: format!(
                            "component `{component_key}` has no axis `{axis}` in `when`"
                        ),
                        component: Some(component_key.clone()),
                        field: Some(axis.clone()),
                    }),
                    Some(allowed) if !allowed.iter().any(|v| v == expected) => {
                        diagnostics.push(LookDiagnostic {
                            code: "look-unknown-axis".to_owned(),
                            message: format!(
                                "invalid value `{expected}` for axis `{axis}` on `{component_key}` (expected one of: {})",
                                allowed.join(", ")
                            ),
                            component: Some(component_key.clone()),
                            field: Some(axis.clone()),
                        });
                    }
                    _ => {}
                }
            }

            for (field, expr) in &rule.set {
                let Some(&field_type) = fields.get(field.as_str()) else {
                    diagnostics.push(LookDiagnostic {
                        code: "look-unknown-field".to_owned(),
                        message: format!("component `{component_key}` has no look field `{field}`"),
                        component: Some(component_key.clone()),
                        field: Some(field.clone()),
                    });
                    continue;
                };

                let expected_vt = value_type_for(field_type);
                match expr {
                    LookValueExpr::Reference(token_name) => {
                        if let Some(theme) = theme {
                            match theme.token(token_name) {
                                None => diagnostics.push(LookDiagnostic {
                                    code: "look-missing-token".to_owned(),
                                    message: format!(
                                        "token `{{{token_name}}}` referenced by `{component_key}.{field}` is not declared in the workspace theme"
                                    ),
                                    component: Some(component_key.clone()),
                                    field: Some(field.clone()),
                                }),
                                Some(tok) if tok.value_type != expected_vt => {
                                    diagnostics.push(LookDiagnostic {
                                        code: "look-type-mismatch".to_owned(),
                                        message: format!(
                                            "`{component_key}.{field}` expects `{}` but token `{{{token_name}}}` has kind `{}`",
                                            expected_vt.name(),
                                            tok.value_type.name()
                                        ),
                                        component: Some(component_key.clone()),
                                        field: Some(field.clone()),
                                    });
                                }
                                Some(_) => {}
                            }
                        }
                    }
                    LookValueExpr::Literal(val) => {
                        if let Err(reason) = Value::from_json(expected_vt, val) {
                            diagnostics.push(LookDiagnostic {
                                code: "look-type-mismatch".to_owned(),
                                message: format!(
                                    "literal for `{component_key}.{field}` is not a valid `{}`: {reason}",
                                    expected_vt.name()
                                ),
                                component: Some(component_key.clone()),
                                field: Some(field.clone()),
                            });
                        }
                    }
                }
            }
        }
    }

    diagnostics
}

/// Maps a [`LookFieldType`] to its corresponding [`nsh_theme::ValueType`].
pub const fn value_type_for(field_type: LookFieldType) -> ValueType {
    match field_type {
        LookFieldType::Color => ValueType::Color,
        LookFieldType::Number => ValueType::Number,
        LookFieldType::Typography => ValueType::Typography,
        LookFieldType::Font => ValueType::Font,
        LookFieldType::Shadow => ValueType::Shadow,
        LookFieldType::Blur => ValueType::Blur,
        LookFieldType::Border => ValueType::Border,
    }
}

/// Returns `true` if every predicate in `rule.when` matches `query`.
pub fn rule_matches(rule: &LookRule, query: &[(&str, &str)]) -> bool {
    rule.when.iter().all(|(axis, expected)| {
        query
            .iter()
            .any(|(q_axis, q_val)| *q_axis == axis.as_str() && *q_val == expected.as_str())
    })
}

/// Applies all rules in `rules` matching `query` in array order, invoking `apply(field, expr)`
/// for each entry in `rule.set`.
pub fn eval_rules<'a>(
    rules: &'a [LookRule],
    query: &[(&str, &str)],
    mut apply: impl FnMut(&str, &'a LookValueExpr),
) {
    for rule in rules {
        if rule_matches(rule, query) {
            for (field, expr) in &rule.set {
                apply(field.as_str(), expr);
            }
        }
    }
}

/// Resolves a color expression against `tokens`.
pub fn resolve_color(expr: &LookValueExpr, tokens: &Tokens) -> Option<Hsla> {
    match expr {
        LookValueExpr::Reference(name) => tokens.color(name),
        LookValueExpr::Literal(val) => match Value::from_json(ValueType::Color, val).ok()? {
            Value::Color(c) => Some(theme_color_to_hsla(c)),
            Value::Reference(name) => tokens.color(&name),
            _ => None,
        },
    }
}

/// Resolves a numeric expression against `tokens`.
pub fn resolve_number(expr: &LookValueExpr, tokens: &Tokens) -> Option<f32> {
    match expr {
        LookValueExpr::Reference(name) => tokens.number(name),
        LookValueExpr::Literal(val) => match Value::from_json(ValueType::Number, val).ok()? {
            Value::Number(n) if n.is_finite() => Some(n as f32),
            Value::Reference(name) => tokens.number(&name),
            _ => None,
        },
    }
}

/// Resolves a font family expression against `tokens`.
pub fn resolve_font(expr: &LookValueExpr, tokens: &Tokens) -> Option<Arc<str>> {
    match expr {
        LookValueExpr::Reference(name) => tokens.font(name).cloned(),
        LookValueExpr::Literal(val) => match Value::from_json(ValueType::Font, val).ok()? {
            Value::Font(f) => Some(Arc::from(f.as_str())),
            Value::Reference(name) => tokens.font(&name).cloned(),
            _ => None,
        },
    }
}

/// Resolves a typography expression against `tokens`.
pub fn resolve_typography(expr: &LookValueExpr, tokens: &Tokens) -> Option<Typography> {
    match expr {
        LookValueExpr::Reference(name) => tokens.typography(name).cloned(),
        LookValueExpr::Literal(val) => match Value::from_json(ValueType::Typography, val).ok()? {
            Value::Reference(name) => tokens.typography(&name).cloned(),
            Value::Typography(t) => {
                let size = resolve_member_f32(&t.font_size, tokens)?;
                let mut out = Typography::new(px(size));
                if let Some(family) = t.font_family.as_ref().and_then(|m| match m {
                    Member::Value(f) => Some(Arc::from(f.as_str())),
                    Member::Reference(name) => tokens.font(name).cloned(),
                }) {
                    out = out.with_font_family(family);
                }
                if let Some(weight) = t
                    .font_weight
                    .as_ref()
                    .and_then(|m| resolve_member_f32(m, tokens))
                {
                    out = out.with_font_weight(weight);
                }
                if let Some(lh) = t.line_height.as_ref().and_then(|m| match m {
                    Member::Value(nsh_theme::LineHeight::Multiple(v)) => {
                        Some(LineHeight::Multiple(*v as f32))
                    }
                    Member::Value(nsh_theme::LineHeight::Px(v)) => {
                        Some(LineHeight::Points(Points(*v as f32)))
                    }
                    Member::Reference(name) => {
                        tokens.number(name).map(|v| LineHeight::Points(px(v)))
                    }
                    _ => None,
                }) {
                    out = out.with_line_height(lh);
                }
                if let Some(ls) = t
                    .letter_spacing
                    .as_ref()
                    .and_then(|m| resolve_member_f32(m, tokens))
                {
                    out = out.with_letter_spacing(px(ls));
                }
                Some(out)
            }
            _ => None,
        },
    }
}

/// Resolves a shadow stack expression against `tokens`.
pub fn resolve_shadow(expr: &LookValueExpr, tokens: &Tokens) -> Option<Arc<[BoxShadow]>> {
    match expr {
        LookValueExpr::Reference(name) => tokens.shadow(name).cloned(),
        LookValueExpr::Literal(val) => match Value::from_json(ValueType::Shadow, val).ok()? {
            Value::Reference(name) => tokens.shadow(&name).cloned(),
            Value::Shadow(shadow) => {
                let mut layers = Vec::with_capacity(shadow.0.len());
                for layer in &shadow.0 {
                    let x = resolve_member_f32(&layer.x, tokens)?;
                    let y = resolve_member_f32(&layer.y, tokens)?;
                    let blur = resolve_member_f32(&layer.blur, tokens)?;
                    let spread = resolve_member_f32(&layer.spread, tokens)?;
                    let color = resolve_member_color(&layer.color, tokens)?;
                    layers.push(BoxShadow {
                        offset_x: px(x),
                        offset_y: px(y),
                        blur: px(blur),
                        spread: px(spread),
                        color,
                        inset: layer.inset,
                    });
                }
                Some(Arc::from(layers))
            }
            _ => None,
        },
    }
}

/// Resolves a blur expression against `tokens`.
pub fn resolve_blur(expr: &LookValueExpr, tokens: &Tokens) -> Option<Blur> {
    match expr {
        LookValueExpr::Reference(name) => tokens.blur(name),
        LookValueExpr::Literal(val) => match Value::from_json(ValueType::Blur, val).ok()? {
            Value::Reference(name) => tokens.blur(&name),
            Value::Blur(blur) => {
                let radius = resolve_member_f32(&blur.radius, tokens)?;
                let kind = match blur.kind {
                    nsh_theme::BlurKind::Layer => BlurKind::Layer,
                    nsh_theme::BlurKind::Background => BlurKind::Background,
                    _ => BlurKind::Layer,
                };
                Some(Blur::new(kind, px(radius)))
            }
            _ => None,
        },
    }
}

/// Resolves a border expression against `tokens`.
pub fn resolve_border(expr: &LookValueExpr, tokens: &Tokens) -> Option<Border> {
    match expr {
        LookValueExpr::Reference(name) => tokens.border(name),
        LookValueExpr::Literal(val) => match Value::from_json(ValueType::Border, val).ok()? {
            Value::Reference(name) => tokens.border(&name),
            Value::Border(border) => {
                let color = match &border.color {
                    Member::Value(c) => theme_color_to_hsla(*c),
                    Member::Reference(name) => tokens.color(name)?,
                };
                let width = resolve_member_f32(&border.width, tokens)?;
                let style = match border.style {
                    nsh_theme::BorderStyle::Solid => BorderStyle::Solid,
                    nsh_theme::BorderStyle::Dashed => BorderStyle::Dashed,
                    nsh_theme::BorderStyle::Dotted => BorderStyle::Dotted,
                    _ => BorderStyle::Solid,
                };
                Some(Border::new(color, px(width), style))
            }
            _ => None,
        },
    }
}

fn theme_color_to_hsla(c: nsh_theme::Color) -> Hsla {
    Hsla::from(Color::rgba(c.r, c.g, c.b, c.a))
}

fn resolve_member_f32(member: &Member<f64>, tokens: &Tokens) -> Option<f32> {
    match member {
        Member::Value(n) if n.is_finite() => Some(*n as f32),
        Member::Reference(name) => tokens.number(name),
        _ => None,
    }
}

fn resolve_member_color(member: &Member<nsh_theme::Color>, tokens: &Tokens) -> Option<Color> {
    match member {
        Member::Value(c) => Some(Color::rgba(c.r, c.g, c.b, c.a)),
        Member::Reference(name) => {
            let hsla = tokens.color(name)?;
            let rgba = Rgba::from(hsla);
            let packed = u32::from(rgba);
            Some(Color::rgba(
                ((packed >> 24) & 0xff) as u8,
                ((packed >> 16) & 0xff) as u8,
                ((packed >> 8) & 0xff) as u8,
                (packed & 0xff) as u8,
            ))
        }
    }
}
