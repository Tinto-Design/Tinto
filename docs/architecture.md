# Architecture

Tinto is a set of crates released together under one version. An app depends on the umbrella `tinto`, with a feature per
service it registers; an app's own crate of NSH-free services depends on `tinto_app` alone.

| Crate | What it holds | NSH |
| --- | --- | --- |
| `tinto_app` | The core: dependency injection (singleton, scoped and transient services, scopes, async startup, required services and declared dependencies), configuration sources, .NET's options model, the `TintoAppBuilder`, every service's contract (`tinto_app::services::<name>`) and a fake of each (`tinto_app::testing`) | no |
| `tinto_app_nsh` | The NSH host: the app's start on each surface (requiring the platform, suspension, asset and font services), a root provider per surface, a scope per screen, view-model activation and binding, `add_app_settings`, the dev tools' agent, and the TS side (`tinto_app_nsh::ts`: TS's `TintoAppBuilder`, its `ServiceProvider`, services written in TS, contracts with `ContractState` and `ContractEvents`) | yes |
| `tinto_services_<name>` | Tinto's implementation of one core service contract each, on NSH, with its builder extension, its TS class and its set: `tinto_services_platform`, `tinto_services_suspension`, `tinto_services_assets`, `tinto_services_fonts`, `tinto_services_storage`, `tinto_services_navigation` (with its regions as NSH navigation stacks), `tinto_services_i18n` (with `tr!`), `tinto_services_operations`, `tinto_services_history`, `tinto_services_selection`, `tinto_services_input_map`, `tinto_services_application_configuration`, `tinto_services_theme` (the theme's modifier contexts, light/dark with the color scheme) | yes |
| `tinto_components` | The component library: the design system's roles (`roles.json`, typed handles in `theme::roles`), Tinto's default theme that maps them (`theme.json`, an NSH theme document exported from the design system's DTCG by Tinto.Dtcg, its modes the document's modifiers), and the components (`Button`) on nsh-base, reading roles only, each with its meta file (`button.meta.tsx`), for Rust and TSX, where it is the UI set `tinto/components` (`set()`) every app's set serves | yes |
| `tinto_devtools_protocol` | The agent protocol of the dev tools: the JSON-RPC messages between an app's dev-build agent and a tool's hub ([Dev tools](devtools.md)); serde and serde_json alone | no |
| `tinto_app_macros` | `#[derive(AppService)]`, re-exported by `tinto_app`, `tinto_app_nsh` and `tinto`; `#[app_extension]` and `#[contract]`, re-exported by `tinto_app_nsh` and `tinto`; `contract_nsh!`, re-exported by `tinto_app_nsh`; `#[native_module]`, used as `#[tinto::native_module]` | no |
| `tinto` | The umbrella and Rust `nshm` (`#[nsh_core::element::native_module("tinto")]`): re-exports the other crates (each service crate behind a feature of its name, the four the host requires by default) and dXn.I18n and dXn.Intl, with a prelude, exports Tinto's TS classes under `"tinto"` and `"tinto/components"` as its submodule, and re-exports `#[tinto::native_module]` for mixed-Rust app crates | yes |
| `tinto-cli` | The `tinto` command-line tool | no (runs the `nsh` CLI) |

## Two layers

The core has no NSH dependency: it builds for every target, `wasm32-unknown-unknown` included, and holds each service's
contract (a `#[contract]` trait in `tinto_app::services`) with a fake of each in `tinto_app::testing`. Tinto's
implementations are the service crates, one per service, on NSH; an app registers its own implementation of any
contract, in Rust or TS, in place of Tinto's ([App services](services.md#replacing-a-service)).

`tinto_app_nsh` ties the core's lifetimes to what NSH runs (see
[Dependency injection](dependency-injection.md#lifetimes-on-nsh)) and gives TSX the same builder and container (see
[TSX](tsx.md)): a TSX app builds and starts itself in TS, its services written in TS live in the one container, and
Rust reaches them through contracts. It registers no service for the app; it requires the four it starts with.

## Dependency rules

| Crate | May depend on | Never on |
| --- | --- | --- |
| `tinto_app` | `tinto_app_macros`, dXn.I18n and dXn.Intl, plain Rust crates | NSH, any other Tinto crate; it keeps building for `wasm32-unknown-unknown` |
| `tinto_app_nsh` | `tinto_app`, `tinto_app_macros`, `tinto_devtools_protocol`, NSH, dXn.Reactive | a service crate |
| `tinto_services_<name>` | `tinto_app`, `tinto_app_nsh`, `nsh-core` (and what its service needs: dXn.I18n and dXn.Intl for i18n) | another service crate: a service it needs is resolved by trait and declared (`require_for`) |
| `tinto_components` | `nsh-core`, `nsh-base` | the other Tinto crates |
| `tinto_devtools_protocol` | serde, serde_json | Tinto, NSH, sockets, threads, clocks; it builds for `wasm32-unknown-unknown` |
| `tinto` | every crate above, each service crate optional | |
| `tinto-cli` | its own tools | any Tinto, NSH, gpux or GPUI crate (it runs the `nsh` CLI) |

`crates/tinto/tests/crate_layout.rs` checks the packages, their folders and these rules over `cargo metadata`, and the
CLI's `tests/library_guard.rs` its dependency tree.

## The umbrella

`tinto` re-exports:

- `tinto::app`: `tinto_app`, the core, with every service's contract at `tinto::app::services::<name>`
- `tinto::app_nsh`: `tinto_app_nsh`
- `tinto::services::<name>`: `tinto_services_<name>`, for each service crate its feature enables
- `tinto::components`: `tinto_components` (not in the prelude: a view imports `tinto::components::prelude::*`, the
  components, `ComponentSize`, the role groups, `roles` and `value`)
- `tinto::devtools_protocol`: `tinto_devtools_protocol`
- `tinto::i18n` and `tinto::intl`: [dXn.I18n](https://github.com/dXnSix/dXn.I18n) and
  [dXn.Intl](https://github.com/dXnSix/dXn.Intl), for their message, number and date types
- `tinto::checked` (`checked::tr!`, checked against the app's messages when it builds), with `i18n`

### Features

Each service crate is an optional dependency of the umbrella behind one feature named after the service:
`application_configuration`, `assets`, `fonts`, `history`, `i18n`, `input_map`, `navigation`, `operations`,
`platform`, `selection`, `storage`, `suspension` and `theme`. A feature enables its crate and nothing else; no feature implies
another, so a service that needs one the app did not register (history over operations, i18n over the platform and
asset services) fails the app's start with the missing service's hint, as any missing dependency does.

The defaults are the four services the host requires: `platform`, `suspension`, `assets` and `fonts`. Everything
else is opt-in, and a feature off keeps its crate out of the build:

```toml
[dependencies]
tinto = { version = "…", features = ["i18n", "storage", "operations", "history"] }
```

`use tinto::prelude::*;` brings the builder and its extensions (`start()` among them), each enabled service crate's
builder extension (`add_platform`, `add_fonts(..)`, `add_i18n(..)` with `tr!`, `add_navigation(..)` with
`navigation_region` and `navigation_view`, …), the hooks, contract registration (`registry.contract::<dyn Trait>()`),
`Registry` and the dev tools.

`#[tinto::native_module("my-app")]` on a TSX app's registry function is its UI set: NSH's `#[native_module]` whose body
first calls the umbrella's registration (`tinto::__private::register`, compiled with the umbrella's features), which
adds Tinto's TS classes and the set of each enabled service crate (its classes, its contract's interface and its
builder method), and serves Tinto's component library as its own set, `tinto/components` (`registry.serve(tinto::components::set())`:
TSX imports `Button` and `ComponentMeta` from there), then runs the function's body. With the default features a TS `TintoAppBuilder` has
`addPlatform`, `addSuspension`, `addAssets` and `addFonts` and no `addI18n`; the `i18n` feature adds it.
`#[tinto::app_extension]` and `#[tinto::contract]` are the umbrella's other attributes.

## Dependencies

- View-model state comes from [dXn.Reactive](https://github.com/dXnSix/dXn.Reactive) (`dxn_reactive`); translations
  use MessageFormat 2 messages from dXn.I18n and dXn.Intl.
- NSH comes from an integration tag `nshx-*` of the fork [dXnSix/nsh](https://github.com/dXnSix/nsh), through
  `[patch.crates-io]` in `Cargo.toml`. A consumer's own patch decides which NSH it builds with.
- Every dependency is a git tag: no path, branch or commit dependencies.

## Releases

release-plz releases every crate under one version and one tag `vX.Y.Z`, and cargo-dist builds the `tinto` binaries for
that tag. See [Releasing Tinto](releasing.md).
