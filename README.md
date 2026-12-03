# Tinto

Tinto is an app framework for [Native Shell (NSH)](https://github.com/dXnSix/nsh) apps, written in Rust and used from
Rust and TSX.

- **Dependency injection, configuration and options** with the API of .NET's `Microsoft.Extensions`: singleton, scoped
  and transient services, services that initialize asynchronously at startup, and typed options bound from
  configuration.
- **App services:** storage, operations with undo and redo, navigation, input maps, platform and lifecycle state,
  assets, fonts, and translations with MessageFormat 2 messages.
- **NSH integration:** a scope per screen, view models bound to NSH signals, navigation regions as native navigation
  stacks, and a TSX class for every service.
- **Components:** the Tinto design system in code: its roles, a default theme that maps them onto its Figma tokens
  (any NSH theme document that maps them draws the components), and its components written in Rust on NSH's base
  components, for Rust and for TSX as the set `tinto/components` every app serves, each with its meta file
  ([Components and theme](docs/components.md), [Meta files](docs/component-meta.md),
  the [gallery](examples/gallery/README.md)).
- **The `tinto` CLI:** sets a machine up for NSH work, runs apps through the NSH their project pins, and creates new Tinto
  apps.

## Quick start

Install the CLI (macOS and Linux; Windows is in the [CLI's README](crates/tinto_cli/README.md#install)) and create an
app:

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/Tinto-Design/Tinto/releases/latest/download/tinto-cli-installer.sh | sh
tinto new my-app
```

Or add Tinto to an existing crate. Releases are git tags `vX.Y.Z`; nothing is published to a registry:

```toml
[dependencies]
tinto = { git = "https://github.com/Tinto-Design/Tinto", tag = "vX.Y.Z", features = ["storage", "operations", "history"] }
```

Each service is a crate behind a `tinto` feature of its name (`tinto::services::<name>`); the defaults are the four the
host requires, `platform`, `suspension`, `assets` and `fonts`, and the app lists the others it uses. An app builds its
services with `TintoAppBuilder` and starts them, the same way in Rust and in TSX:

```rust
use tinto::prelude::*;

// In the root component: the four the host requires, then the app's own choice.
TintoAppBuilder::new()
    .add_platform()
    .add_suspension()
    .add_assets(|_| {})
    .add_fonts(|_| {})
    .add_app_settings("my-app")
    .add_storage()
    .add_operations()
    .add_history()
    .start();
```

```tsx
// The crate's src/lib.rs: `#[tinto::native_module("my-app")] fn native(registry: &mut Registry) {}`
import { KeyValueStore, TintoAppBuilder } from "my-app";

new TintoAppBuilder()
  .addPlatform()
  .addSuspension()
  .addAssets()
  .addFonts()
  .addAppSettings("my-app")
  .addStorage()
  .addOperations()
  .addHistory()
  .start() // resolves once every startup service is ready
  .then((services) => {
    const store = services.getRequiredService(KeyValueStore);
  });
```

[Getting started](docs/getting-started.md) walks through it.

## Crates

| Crate | What it is |
| --- | --- |
| `tinto` | The umbrella an app depends on, with `use tinto::prelude::*;`, `#[tinto::native_module]` and one feature per service crate (defaults `platform`, `suspension`, `assets`, `fonts`) |
| `tinto_app` | The core: dependency injection, configuration, options, the app builder, every service's contract (`tinto_app::services::<name>`) and a fake of each (`tinto_app::testing`); no NSH, builds for wasm32 |
| `tinto_app_nsh` | The NSH host: the app's start (requiring the platform, suspension, asset and font services), surfaces, screens, view-model binding, and the TS side: TS's `TintoAppBuilder` and `ServiceProvider`, TS services, contracts |
| `tinto_services_<name>` | Tinto's implementation of one service each (platform, suspension, assets, fonts, storage, navigation, i18n, operations, history, selection, input map, application configuration), on NSH, with its TS class |
| `tinto_components` | The component library and its theme, for Rust and TSX |
| `tinto_devtools_protocol` | The dev tools' agent protocol |
| `tinto_app_macros` | `#[derive(AppService)]`, `#[app_extension]`, `#[contract]`, `contract_nsh!`, `#[native_module]` |
| `tinto-cli` | The `tinto` command-line tool |

## Documentation

The [documentation index](docs/INDEX.md) lists every guide:

- [Getting started](docs/getting-started.md)
- [Architecture](docs/architecture.md)
- [Dependency injection](docs/dependency-injection.md)
- [Configuration and options](docs/configuration.md)
- [Startup](docs/startup.md)
- [View models](docs/view-models.md)
- [Navigation](docs/navigation.md)
- [TSX](docs/tsx.md)
- [App services](docs/services.md)
- [Components and theme](docs/components.md)
- [Dev tools](docs/devtools.md)
- [The `tinto` CLI](crates/tinto_cli/README.md)

## Status

0.x, on NSH 0.8 (the fork's `nshx-*` tags). A minor release (`0.5` → `0.6`) may break the API; [CHANGELOG.md](CHANGELOG.md) lists every release,
with `Migration:` notes for each break.

## License

Tinto is licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or the [MIT license](LICENSE-MIT),
at your option. Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in Tinto,
as defined in the Apache-2.0 license, is dual licensed as above, without any additional terms or conditions.
