---
agentx:
  kind: decision
  scope: decisions/components/library-set
  status: current
  created: 2026-11-20T12:00:00+01:00
  updated: 2026-11-20T12:00:00+01:00
  topics:
    - tinto_components
    - tinto/components
    - library-set
    - previews
    - assets
    - native_module
  supersedes: []
  superseded_by: []
---
# Decision: Tinto's components are the library set `tinto/components`, served by every app

**Date:** 2026-11-20, decided with the owner. **Status:** current. It builds on the roles
decision ([role list and role map](../roles/2026-11-19-components-roles-role-list-and-map.md):
the library carries Tinto's roles and default theme) and on NSH's library sets
(`Registry::serve`, the fork's `docs/dev/rust-modules.md` "A library's set"). A clean end state,
not a stopgap.

## Context

`#[tinto::native_module("app/native")]` registered Tinto's components, roles and theme document
into each app's own UI set, so TSX imported `Button` from an app-specific specifier, and
`ComponentMeta<C>` came from the app's set too. Nothing written once (a component's meta file, the
docs, a design tool) could name Tinto's components the same way in every app, and a library could
not ship its own previews. NSH now lets a library's crate make a set under its own fixed
specifier that apps serve (`Registry::serve`), refuses two sets registering one component, lets
TSX import a file a served set ships (`import x from "asset:/@pkg/path"`), and lists the files
every served set ships while the engine runs (`served_asset_files()`).

## Decision

- **One set, one name.** `tinto_components` makes its own UI set, `tinto/components`
  (`SPECIFIER`, `set()`: the theme document, Tinto's roles, `ComponentMeta<C>` and `MetaState<P>`,
  the components). It still depends on `nsh-core` and `nsh-base` alone; there is no
  `register(registry)` into another set any more.
- **Every app serves it.** `tinto::__private::register` (what `#[tinto::native_module]` expands to)
  calls `registry.serve(tinto_components::set())` and registers none of it in the app's set; a
  hand-written `#[native_module]` does the same. Nothing is listed in `nsh.json`; Rust users keep
  the prelude. Tinto's theme document stays the app's theme unless the app's own set has one.
- **Every TSX file imports Tinto's components and the previews' types from `tinto/components`**
  (apps, Tinto's docs, the gallery, the `tinto new` templates' wording, the skills).
- **Libraries ship their previews beside their components.** Each component of Tinto has
  `src/<snake_name>.meta.tsx` beside its source, literal data typed with `ComponentMeta<C>`,
  importing from `tinto/components`, with an `id` unique in the crate; a new component lands with
  it (`crates/tinto_components/tests/meta_files.rs`). Preview ids are unique within their package.
- **Libraries ship their files beside their components**, listed by their set
  (`registry.assets(assets!())`). TSX names a file it needs checked at build time
  (`import x from "asset:/@pkg/path"`); Tinto's asset catalog takes every served set's files when it
  loads (`served_asset_files()` through the surface's engine runner), after the app's own packages,
  so an app finds a library's files without naming its package.

## Alternatives considered

- Keep registering the components into each app's set: rejected, an app-specific import breaks
  every file written once for all apps (previews, docs, a design tool's stage).
- Listing `tinto_components` in each app's `nsh.json` `"rust"`: rejected; NSH's library sets need
  no listing, and an app names Tinto once, in Cargo.

## Trade-offs accepted

A breaking change for every app's TSX (`import { Button } from "tinto/components"`) and for
hand-written sets (`registry.serve(tinto::components::set())` in place of
`tinto_components::register`). An app registering a Tinto component in its own set is refused when
described. Host test harnesses must give the bundler `Registry::served_sets(..)`, not the app's
set alone.

## Supersedes

None.
