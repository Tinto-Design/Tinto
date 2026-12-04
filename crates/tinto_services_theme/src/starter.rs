//! Clean 3-tier starter theme template for Tinto workspaces (`tinto new`, examples, and tools).
//!
//! - [`STARTER_THEME_JSON`]: role-free 3-tier NSH theme document (`assets/themes/default.theme.json`)
//!   with hidden primitives, scoped semantics (`surface-*`, `intent-*`, `interaction-*`, `gap1`..`gap8`,
//!   `inset1`..`inset8`, `radius-*`, typography), `colorMode` / `accent` / `density` modifiers, and
//!   `tinto.*` component-token aliases.

/// Clean 3-tier starter theme document (`assets/themes/default.theme.json`), zero `"roles"`.
pub const STARTER_THEME_JSON: &str = include_str!("../assets/default.theme.json");
