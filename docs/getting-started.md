# Getting started

## Install the CLI

`tinto` is Tinto's command-line tool. It sets a machine up for NSH work, runs every NSH app through the `nsh` its project
pins, and creates new Tinto apps. On macOS and Linux:

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/Tinto-Design/Tinto/releases/latest/download/tinto-cli-installer.sh | sh
```

The Windows one-liner, and every command, is in the [CLI's README](../crates/tinto_cli/README.md#install).

## Create an app

```bash
tinto new my-app
```

`tinto new` creates an app on the CLI's own release: its `tinto` dependency and NSH pin already match.

## Add Tinto to an existing crate

Releases are git tags `vX.Y.Z` (the latest is on the repository's Releases page); nothing is published to a registry.
Depend on a tag, the same one for every Tinto crate:

```toml
[dependencies]
tinto = { git = "https://github.com/Tinto-Design/Tinto", tag = "vX.Y.Z", features = ["i18n"] } # apps, with a prelude
tinto_app = { git = "https://github.com/Tinto-Design/Tinto", tag = "vX.Y.Z" }     # crates of NSH-free services and contracts
tinto_app_nsh = { git = "https://github.com/Tinto-Design/Tinto", tag = "vX.Y.Z" } # crates with an NSH side
```

A crate that needs one of Tinto's services without the umbrella depends on its crate from the same tag
(`tinto_services_storage = { git = "…", tag = "vX.Y.Z" }`).

`tinto` has one feature per service crate, named after the service (`application_configuration`, `assets`, `fonts`,
`history`, `i18n`, `input_map`, `navigation`, `operations`, `platform`, `selection`, `storage`, `suspension`); each
enables its crate alone, at `tinto::services::<name>`, with its builder extension in the prelude and its TS side in the
app's set. The defaults are the four the host requires (`platform`, `suspension`, `assets`, `fonts`); list every other
service the app registers. No feature implies another: an app on history lists `operations` too, and an app on i18n
registers the platform and asset services it reads (the defaults).

NSH comes from an integration tag `nshx-*` of the fork [dXnSix/nsh](https://github.com/dXnSix/nsh), through
`[patch.crates-io]`. An app takes the same tag as the Tinto release it depends on: copy the `[patch.crates-io]` table
from Tinto's `Cargo.toml` at that tag.

## A first app

An app has one composition root: a `TintoAppBuilder` with its configuration and services, started once on each NSH
surface, which builds its own root provider from it.

**Pure TSX (`nshm`):** `tinto` is a Rust `nshm`, so a TSX app needs no Rust crate of its own — list `tinto` in `nsh.json`
`"dependencies"` with the service features it uses beyond the defaults (`platform`, `suspension`, `assets`, `fonts`),
import `TintoAppBuilder` and service classes from `"tinto"`, and import components from `"tinto/components"` (see
`examples/tsx-nshm-example/`).

**Mixed Rust + TSX:** A TSX app with its own Rust crate builds the same chain in TS, with the same methods in camelCase;
its Rust crate is its UI set: Tinto's attribute on one function (or a plain `#[native_module("my-app")]` alongside the
`tinto` `nshm`), with Tinto's TS classes and the TS side of every service its features enable, serving Tinto's components
as the set `tinto/components`. For the app below, `tinto`'s features are `["storage", "operations", "history", "i18n"]`
beside the defaults:

```rust
// src/lib.rs
use tinto::prelude::*;

#[tinto::native_module("my-app")]
fn native(registry: &mut Registry) {}
```

```tsx
// App.tsx
import { I18nService, TintoAppBuilder } from "my-app";

new TintoAppBuilder()
  .addPlatform()            // the four the host requires (the default features);
  .addSuspension()          // each can be replaced by the app's own
  .addAssets()
  .addFonts()
  .addAppSettings("my-app") // assets/appsettings.json
  .addStorage()
  .addOperations()
  .addHistory()
  .addI18n((options) => options.defaultLanguage("en"))
  .start()                  // rejects if a startup service failed
  .then((services) => {
    const i18n = services.getRequiredService(I18nService);
    const scope = services.createScope(); // one scope per screen
  });
```

`start()` is chained with `.then` (or awaited inside an `async` function), never awaited at a module's top level:
`nsh run`'s development bundle is CommonJS, which has no top-level `await`.

A Rust UI builds the same chain in its root component and starts it there:

```rust
use tinto::prelude::*;

#[component]
pub fn App() -> impl IntoElement {
    TintoAppBuilder::new()
        .add_platform()
        .add_suspension()
        .add_assets(|_| {})
        .add_fonts(|_| {})
        .add_app_settings("my-app")
        .add_storage()
        .add_operations()
        .add_history()
        .add_i18n(|options| {
            options.default_language("en");
        })
        .start();
    dynamic(|| match tinto::app_nsh::app_state() {
        AppState::Ready => home().into_element(),
        AppState::Failed(message) => error_screen(message).into_element(),
        _ => splash().into_element(),
    })
}
```

The app's own Rust services reach TS as [app extensions](tsx.md#app-extensions), and services written in TS live in
the same container ([TSX](tsx.md)).

Next: [TSX](tsx.md), [Dependency injection](dependency-injection.md), [Configuration and options](configuration.md)
and [Startup](startup.md).

## Upgrading

Tinto is 0.x: a minor release (`0.5` → `0.6`) may break the API. Each breaking change has a `Migration:` note in
[CHANGELOG.md](../CHANGELOG.md).

- From `v0.11`: Tinto's services are crates of their own behind `tinto`'s features, the defaults being `platform`,
  `suspension`, `assets` and `fonts`: add the features of every other service the app registers (`storage`,
  `operations`, `history`, `i18n`, …), and use `tinto::services::<name>` for a service crate's items
  (`tinto::navigation` is `tinto::services::navigation`, likewise `history`, `operations` and `selection`).
- From `v0.11`: the core is `tinto_app` and the NSH layer `tinto_app_nsh` (the NSH layer was `tinto_app` before);
  rename the dependencies and their paths (`tinto::core` is `tinto::app`, the old `tinto::app` is `tinto::app_nsh`).
- The crates' earlier names, and the renames from `nsh-app` `v0.3.0`, are in [Releasing Tinto](releasing.md) and the
  `Migration:` notes of [CHANGELOG.md](../CHANGELOG.md).
