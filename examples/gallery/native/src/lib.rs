//! The Tinto gallery's crate: what its TSX screens import from `tinto-gallery/native`.
//!
//! - Tinto's UI set (`#[tinto::native_module]`): every Tinto TS class and the sets of the services
//!   the crate's `tinto` features enable (the four the host requires and the theme service, which
//!   `App.tsx` starts Tinto with: `addPlatform`, `addSuspension`, `addAssets`, `addFonts`,
//!   `addTheme`). It serves Tinto's component library, the set `tinto/components` the screens
//!   import from: the components (`Button`), Tinto's roles (the names the app's classes read:
//!   `bg-surface-panel1`, `h-default-lvl6-height`) and Tinto's default theme document, which maps
//!   them, its modes the modifiers the theme service picks.
//! - [`Glyph`](glyph::Glyph): the icons the examples put in the components' icon slots, drawn in
//!   the color of the text around them. Tinto's own `Icon` (Figma `primitives/Icon`) takes its
//!   place once it is built.

pub mod glyph;

use tinto::prelude::*;

/// The gallery's UI set: Tinto's, and the glyphs.
#[tinto::native_module("tinto-gallery/native")]
fn native(registry: &mut Registry) {
    registry
        .theme_document(tinto::services::theme::STARTER_THEME_JSON)
        .register::<glyph::Glyph>();
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_set_exports_tinto_s_set_the_services_and_the_glyphs_documented() {
        let set = super::registry();
        assert_eq!(set.undocumented(), Vec::<String>::new());
        let ts = nsh_core::element::declarations(&set, &[]);
        // Tinto's components are the library's set, which the gallery's serves.
        assert!(!ts.contains("export declare const Button:"));
        let library = set.sets()[1];
        assert_eq!(library.specifier(), Some("tinto/components"));
        assert!(
            nsh_core::element::declarations(library, &[]).contains("export declare const Button:")
        );
        for export in [
            "export declare const Glyph:",
            "export declare class TintoAppBuilder",
            // The four services the host requires and the theme service, which `App.tsx` starts
            // Tinto with.
            "addPlatform(",
            "addSuspension(",
            "addAssets(",
            "addFonts(",
            "addTheme(",
            "export declare class ThemeService",
        ] {
            assert!(ts.contains(export), "no `{export}`");
        }
    }
}
