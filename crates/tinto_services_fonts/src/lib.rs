//! Tinto's font service on NSH: the app's fonts registered with NSH (the asset catalog's font
//! files when the app starts, others from their data while it runs, from any thread through the
//! surface's engine runner) and the aliases the app names fonts by, published by Tinto's
//! implementation of [`tinto_app::services::fonts::FontService`]. It reads the font files
//! through the app's `dyn AssetService`, which it requires.
//!
//! - Rust: `TintoAppBuilder::new().add_assets(|_| {}).add_fonts(|options| { .. })`
//!   ([`FontAppBuilderExt`]).
//! - TS: `new TintoAppBuilder().addAssets().addFonts((options) => { .. })`, with the class
//!   [`FontService`] over whichever `dyn FontService` is registered.
//! - The app's set: [`register`].

#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

mod builder;
mod fonts_ts;
mod nsh_registrar;
mod options;
mod options_ts;
mod registrar;
mod service;

use nsh_core::element::{Registry, TsAlias};
use tinto_app::StateCell;
use tinto_app::services::fonts::*;
use tinto_app_nsh::ts::ContractRegistryExt as _;

pub use builder::{FontAppBuilderExt, FontBuilder};
pub use fonts_ts::FontService;
pub use options::{
    FONT_CONFIG_PATH, FontAlias, FontLoadFallback, FontLoadFallbackKind, FontOptions,
    FontOptionsError,
};
pub use options_ts::{FontAliasOptions, FontOptions as TsFontOptions};

tinto_app_nsh::contract_nsh!(tinto_app::services::fonts::FontService as FontContract);

/// The font state in TS.
pub const FONT_STATE: TsAlias = TsAlias {
    name: "FontState",
    ts: "Record<string, unknown>",
    doc: "The fonts registered and the aliases resolved: the JSON of Rust's `FontState`.",
};

/// A resolved alias in TS.
pub const RESOLVED_FONT_ALIAS: TsAlias = TsAlias {
    name: "ResolvedFontAlias",
    ts: "{ alias: string; requested_family: string; resolved_family: string; glyph_fallback_families: string[] }",
    doc: "An alias resolved against the fonts that loaded (`resolved_family`: the family, or its load fallback's when it did not load): the JSON of Rust's `ResolvedFontAlias`.",
};

/// Adds the font service's TS side to an app's set: its class [`FontService`], its options
/// classes, the contract a TS implementation follows (the TS interface `FontServiceContract`,
/// [`FontContract`] in Rust) and `builder.addFonts(..)`.
pub fn register(registry: &mut Registry) {
    registry
        .ts_alias(FONT_STATE)
        .ts_alias(RESOLVED_FONT_ALIAS)
        .class::<TsFontOptions>()
        .class::<FontAliasOptions>()
        .contract_class::<FontContract, FontService>()
        .class_extension::<FontBuilder>();
}

/// Tinto's font service over a registrar of the test's own, for the crate's tests and an app's.
#[doc(hidden)]
pub mod testing {
    use std::sync::Arc;

    use tinto_app::AppBuilder;

    use crate::FontOptions;
    pub use crate::registrar::FontRegistrar;

    /// `add_fonts`, registering through `registrar` in place of NSH.
    pub fn add_fonts_with<B: AppBuilder>(
        builder: B,
        configure: impl Fn(&mut FontOptions) + Send + Sync + 'static,
        registrar: Arc<dyn FontRegistrar>,
    ) -> B {
        crate::builder::add_fonts_with(builder, configure, move |_| Arc::clone(&registrar))
    }
}
