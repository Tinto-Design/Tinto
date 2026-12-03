//! Tinto's theme service on NSH: Tinto's implementation of
//! [`tinto_app::services::theme::ThemeService`], 3-layer token resolution
//! (`nsh_theme::resolve_layered`), `O(1)` token-baked look providers, and a clean 3-tier starter
//! theme template.
//!
//! On each surface it:
//! - picks the active theme document's modifier contexts (`set_context`: `accent`, `density`,
//!   `os`, …) and keeps the light/dark modifier in step with the color scheme shown;
//! - resolves Layer 1 module defaults (`tinto.*`, `tinto.blockeditor.*`, plus any `nshm`
//!   `"tokens"` documents or [`ThemeOptions::module_tokens`]) beneath Layer 2 workspace base
//!   tokens & overrides and Layer 3 workspace modifiers via [`nsh_theme::resolve_layered`];
//! - bakes `O(1)` lookup tables ([`CompiledLookProvider`], [`CompiledLooks`]) for
//!   `CoreLookProvider`, `BaseLookProvider`, `TintoLookProvider`, and `BlockEditorLookProvider`
//!   once per theme/modifier change;
//! - supports live hot-reload via `ThemeService::set_theme_json` (`setThemeJson` in TS) and
//!   `ThemeService::set_module_tokens` (`setModuleTokens` in TS).
//!
//! - Rust: `TintoAppBuilder::new().add_theme(|options| { .. })` ([`ThemeAppBuilderExt`]), then
//!   `services.required_service::<dyn ThemeService>()`.
//! - TS: `new TintoAppBuilder().addTheme((options) => { .. })`, with the class [`ThemeService`]
//!   over whichever `dyn ThemeService` is registered (the contract's token).
//! - The app's set: [`register`].

#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

mod builder;
mod nsh;
mod options;
mod options_ts;
pub mod provider;
mod service;
pub mod starter;
mod theme_ts;

use nsh_core::element::{Registry, TsAlias};
use tinto_app::StateCell;
use tinto_app::services::theme::*;
use tinto_app_nsh::ts::ContractRegistryExt as _;

pub use builder::{ThemeAppBuilderExt, ThemeBuilder};
pub use options::{ColorModeOptions, THEME_CONFIG_PATH, ThemeOptions};
pub use options_ts::ThemeOptions as TsThemeOptions;
pub use provider::{CompiledLookProvider, CompiledLooks, builtin_module_defaults};
pub use starter::STARTER_THEME_JSON;
pub use theme_ts::ThemeService;

tinto_app_nsh::contract_nsh!(tinto_app::services::theme::ThemeService as ThemeContract);

/// The light/dark choice in TS.
pub const COLOR_MODE_CHOICE: TsAlias = TsAlias {
    name: "ColorModeChoice",
    ts: "\"System\" | \"Light\" | \"Dark\"",
    doc: "Whether the theme's light/dark modifier follows the color scheme shown (`System`) or shows its light or dark context: the JSON of Rust's `ColorModeChoice`.",
};

/// One of the theme document's modifiers in TS.
pub const THEME_MODIFIER: TsAlias = TsAlias {
    name: "ThemeModifier",
    ts: "{ name?: string; contexts?: string[]; default?: string; selected?: string }",
    doc: "One of the active theme document's modifiers: its contexts, its default and the context it shows: the JSON of Rust's `ThemeModifier` (a field left out is its default).",
};

/// The theme's snapshot in TS.
pub const THEME_SNAPSHOT: TsAlias = TsAlias {
    name: "ThemeSnapshot",
    ts: "{ modifiers?: ThemeModifier[]; color_mode?: ColorModeChoice; revision?: number }",
    doc: "The active theme document's modifiers with the context each shows, the light/dark choice and a revision counting the snapshots: the JSON of Rust's `ThemeSnapshot` (a field left out is its default).",
};

/// Adds the theme service's TS side to an app's set: its class [`ThemeService`], its options
/// class (`ThemeOptions` in TS), the contract a TS implementation follows (the TS interface
/// `ThemeServiceContract`, [`ThemeContract`] in Rust, whose token is the class) and
/// `builder.addTheme(..)`, with a setup that follows the surface's color scheme and document for
/// `addTheme`'s pick, which reaches the app's first frame.
pub fn register(registry: &mut Registry) {
    registry
        .ts_alias(COLOR_MODE_CHOICE)
        .ts_alias(THEME_MODIFIER)
        .ts_alias(THEME_SNAPSHOT)
        .class::<TsThemeOptions>()
        .contract_class::<ThemeContract, ThemeService>()
        .class_extension::<ThemeBuilder>()
        // What `addTheme`'s pick reads in a JS app's synchronous call (NSH's runtime is not
        // entered there): the surface's scheme and document, from before the app's first op.
        .setup(nsh::follow_shown);
}
