//! Clean starter theme and look mapping templates for RayX workspaces (`rayx new`, examples,
//! and design tools).
//!
//! - [`STARTER_THEME_JSON`]: role-free NSH theme document with clean semantic token names
//!   (`surface-*`, `intent-*`, `interaction-*`, `gap1`..`gap8`, `inset1`..`inset8`,
//!   `small-lvl1-height`..`large-lvl7-adornment-size`, `radius-*`, `h1`..`body2`, etc.) and
//!   `colorMode` / `accent` / `density` / `os` modifiers.
//! - [`STARTER_LOOK_JSON`]: `*.look.json` mapping those semantic tokens onto `nsh/core::Core`,
//!   `nsh/base::Base`, every styled `rayx/components` component, `BlockEditor`, and `NodeEditor`.

/// Clean starter theme document (`assets/themes/default.theme.json`), zero `"roles"`.
pub const STARTER_THEME_JSON: &str = include_str!("../assets/default.theme.json");

/// Clean starter component look mapping (`assets/themes/rayx.look.json`).
pub const STARTER_LOOK_JSON: &str = include_str!("../assets/rayx.look.json");
