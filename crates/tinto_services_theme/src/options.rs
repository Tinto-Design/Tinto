//! [`ThemeOptions`]: the light/dark modifier and the choice it starts with, the contexts to pick
//! when the app starts, and Layer 1 module default token documents.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use nsh_core::element::Registry;
use serde::{Deserialize, Serialize};
use tinto_app::services::platform::ColorScheme;
use tinto_app::services::theme::ColorModeChoice;

/// The configuration section [`ThemeOptions`] bind from.
pub const THEME_CONFIG_PATH: &str = "Tinto:Services:Theme";

/// The theme's light/dark modifier: its name, its light and dark contexts, and the choice the app
/// starts with.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorModeOptions {
    /// The modifier's name (`colorMode`).
    pub modifier: String,
    /// Its light context (`light`).
    pub light: String,
    /// Its dark context (`dark`).
    pub dark: String,
    /// Whether it follows the color scheme shown (`System`, the default) or shows one context.
    pub choice: ColorModeChoice,
}

impl Default for ColorModeOptions {
    fn default() -> Self {
        Self {
            modifier: "colorMode".to_owned(),
            light: "light".to_owned(),
            dark: "dark".to_owned(),
            choice: ColorModeChoice::System,
        }
    }
}

impl ColorModeOptions {
    /// The context the modifier shows for `choice` while the color scheme shown is `scheme`:
    /// `System` maps the scheme to the light or dark context, `Light` and `Dark` give theirs.
    pub fn context_for(&self, choice: ColorModeChoice, scheme: ColorScheme) -> &str {
        match (choice, scheme) {
            (ColorModeChoice::Light, _) | (ColorModeChoice::System, ColorScheme::Light) => {
                &self.light
            }
            (ColorModeChoice::Dark, _) | (ColorModeChoice::System, ColorScheme::Dark) => &self.dark,
        }
    }

    /// The choice that shows `context`: `Light` or `Dark`, `None` for any other context.
    pub fn choice_of(&self, context: &str) -> Option<ColorModeChoice> {
        if context == self.light {
            Some(ColorModeChoice::Light)
        } else if context == self.dark {
            Some(ColorModeChoice::Dark)
        } else {
            None
        }
    }

    /// Hint tuple `(modifier, light, dark)` for [`nsh_theme::resolve_layered`].
    pub fn as_hint(&self) -> Option<(&str, &str, &str)> {
        if self.modifier.trim().is_empty()
            || self.light.trim().is_empty()
            || self.dark.trim().is_empty()
        {
            None
        } else {
            Some((&self.modifier, &self.light, &self.dark))
        }
    }

    /// Owned hint triple `(modifier, light, dark)` for [`nsh_theme::resolve_layered`].
    pub(crate) fn owned_hint(&self) -> Option<(String, String, String)> {
        self.as_hint()
            .map(|(m, l, d)| (m.to_owned(), l.to_owned(), d.to_owned()))
    }
}

/// Tinto's theme service's options, bound from [`THEME_CONFIG_PATH`] and then changed by
/// `add_theme`'s `configure`.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ThemeOptions {
    /// The light/dark modifier and its starting choice.
    pub color_mode: ColorModeOptions,
    /// The contexts to pick when the app starts, by modifier (`{ "accent": "cyan" }`); not the
    /// light/dark modifier's, which [`ColorModeOptions::choice`] sets.
    pub contexts: BTreeMap<String, String>,
    /// Additional Layer 1 module default `*.theme.json` documents resolved beneath the workspace
    /// theme (`nsh_theme::resolve_layered`). Built-in `tinto` and `tinto_components_blockeditor`
    /// defaults are always included automatically.
    pub module_tokens: Vec<String>,
    /// Optional app directory whose `nsh.lock` `"tokens"` files are automatically loaded into
    /// Layer 1 at startup.
    pub app_dir: Option<PathBuf>,
}

impl ThemeOptions {
    /// Starts the light/dark modifier at `choice`.
    pub fn color_mode(&mut self, choice: ColorModeChoice) -> &mut Self {
        self.color_mode.choice = choice;
        self
    }

    /// Names the light/dark modifier and its light and dark contexts.
    pub fn color_mode_modifier(
        &mut self,
        modifier: impl Into<String>,
        light: impl Into<String>,
        dark: impl Into<String>,
    ) -> &mut Self {
        self.color_mode.modifier = modifier.into();
        self.color_mode.light = light.into();
        self.color_mode.dark = dark.into();
        self
    }

    /// Picks `context` for `modifier` when the app starts.
    pub fn context(
        &mut self,
        modifier: impl Into<String>,
        context: impl Into<String>,
    ) -> &mut Self {
        self.contexts.insert(modifier.into(), context.into());
        self
    }

    /// Adds a Layer 1 module default `*.theme.json` document resolved beneath the workspace theme.
    pub fn module_tokens(&mut self, json: impl Into<String>) -> &mut Self {
        self.module_tokens.push(json.into());
        self
    }

    /// Collects all [`ModuleTokens`](nsh_core::element::ModuleTokens) registered on `registry`
    /// (including any sets it serves) into Layer 1.
    pub fn module_tokens_from_registry(&mut self, registry: &Registry) -> &mut Self {
        for set in registry.sets() {
            for mt in set.registered_module_tokens() {
                self.module_tokens.push(mt.theme_json.clone());
            }
        }
        self
    }

    /// Sets the app directory whose `nsh.lock` `"tokens"` files will be loaded into Layer 1 at
    /// startup.
    pub fn app_dir(&mut self, dir: impl Into<PathBuf>) -> &mut Self {
        self.app_dir = Some(dir.into());
        self
    }

    /// Loads any `"tokens"` files declared in `<app_dir>/nsh.lock` into Layer 1 immediately.
    pub fn module_tokens_from_nsh_lock(
        &mut self,
        app_dir: impl AsRef<Path>,
    ) -> Result<&mut Self, String> {
        for json in read_lock_module_tokens(app_dir.as_ref())? {
            self.module_tokens.push(json);
        }
        Ok(self)
    }

    /// Whether the options are valid; the error names the entry that is not: an empty name, a
    /// `contexts` entry for the light/dark modifier, or an invalid `moduleTokens` document.
    pub fn validate(&self) -> Result<(), String> {
        for (entry, value) in [
            ("colorMode.modifier", &self.color_mode.modifier),
            ("colorMode.light", &self.color_mode.light),
            ("colorMode.dark", &self.color_mode.dark),
        ] {
            if value.trim().is_empty() {
                return Err(format!("the theme option `{entry}` is empty"));
            }
        }
        if self.color_mode.light == self.color_mode.dark {
            return Err(format!(
                "the theme options `colorMode.light` and `colorMode.dark` are both `{}`",
                self.color_mode.light
            ));
        }
        for (modifier, context) in &self.contexts {
            if modifier.trim().is_empty() {
                return Err("the theme option `contexts` has an entry with an empty name".into());
            }
            if context.trim().is_empty() {
                return Err(format!("the theme option `contexts.{modifier}` is empty"));
            }
            if *modifier == self.color_mode.modifier {
                return Err(format!(
                    "the theme option `contexts.{modifier}` picks the light/dark modifier: set \
                     `colorMode.choice` instead"
                ));
            }
        }
        for (idx, json) in self.module_tokens.iter().enumerate() {
            let read = nsh_theme::read(json);
            let errors: Vec<String> = read
                .diagnostics
                .iter()
                .filter(|d| d.is_error())
                .map(ToString::to_string)
                .collect();
            if !errors.is_empty() {
                return Err(format!(
                    "the theme option `moduleTokens[{idx}]` is invalid: {}",
                    errors.join("; ")
                ));
            }
        }
        Ok(())
    }

    /// The `contexts` entries the options would apply: the valid ones.
    pub(crate) fn valid_contexts(&self) -> impl Iterator<Item = (&str, &str)> {
        self.contexts
            .iter()
            .filter(|(modifier, context)| {
                !modifier.trim().is_empty()
                    && !context.trim().is_empty()
                    && **modifier != self.color_mode.modifier
            })
            .map(|(modifier, context)| (modifier.as_str(), context.as_str()))
    }
}

/// Reads `"tokens"` files declared in `<app_dir>/nsh.lock` packages. Returns an empty `Vec` if no
/// `nsh.lock` exists.
pub(crate) fn read_lock_module_tokens(app_dir: &Path) -> Result<Vec<String>, String> {
    let lock_path = app_dir.join("nsh.lock");
    let Ok(text) = std::fs::read_to_string(&lock_path) else {
        return Ok(Vec::new());
    };
    let lock: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("nsh.lock is not JSON: {e}"))?;
    let Some(packages) = lock.get("packages").and_then(|p| p.as_array()) else {
        return Ok(Vec::new());
    };
    let nsh_home = || -> Option<PathBuf> {
        if let Some(dir) = std::env::var_os("NSH_HOME").filter(|d| !d.is_empty()) {
            return Some(PathBuf::from(dir));
        }
        let home = if cfg!(windows) {
            std::env::var_os("USERPROFILE")
        } else {
            std::env::var_os("HOME")
        };
        home.filter(|h| !h.is_empty())
            .map(|h| PathBuf::from(h).join(".nsh"))
    };
    let mut out = Vec::new();
    for package in packages {
        let Some(tokens_val) = package.get("tokens") else {
            continue;
        };
        let Some(file) = tokens_val.as_str() else {
            continue;
        };
        if file.is_empty()
            || Path::new(file).is_absolute()
            || file.split(['/', '\\']).any(|p| p == "..")
        {
            continue;
        }
        let dir = match (package["path"].as_str(), package["dir"].as_str()) {
            (Some(path), _) => app_dir.join(path),
            (None, Some(dir)) => match nsh_home() {
                Some(h) => h.join("nshms").join(dir),
                None => continue,
            },
            (None, None) => continue,
        };
        let full = dir.join(file);
        if let Ok(json) = std::fs::read_to_string(&full) {
            out.push(json);
        }
    }
    Ok(out)
}
