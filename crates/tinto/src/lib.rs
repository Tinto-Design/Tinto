//! Tinto, the app framework for [NSH](https://github.com/dXnSix/nsh) apps, in one dependency: an app
//! crate depends on `tinto` and writes `use tinto::prelude::*;`.
//!
//! - [`app`] ([`tinto_app`]): the core: dependency injection, configuration, .NET's options model,
//!   the [`TintoAppBuilder`](app::TintoAppBuilder) and every service's contract
//!   (`tinto::app::services::<name>`, the trait an app resolves and may implement itself), without
//!   NSH.
//! - [`app_nsh`] ([`tinto_app_nsh`]): the NSH host: a root provider per surface, a scope per
//!   screen, the app's start (`TintoAppBuilder::start`) and the TSX classes (`tinto::app_nsh::ts`:
//!   `TintoAppBuilder`, `ServiceProvider`, the startup and options classes).
//! - [`services`]: Tinto's implementations of the services, one crate and one feature each, an
//!   enabled crate at `tinto::services::<name>` with its builder extension in the prelude.
//! - [`components`] ([`tinto_components`]): Tinto's component library: typed `*Look` structs with
//!   sensible neutral `Default`s, [`TintoLookProvider`](components::theme::TintoLookProvider),
//!   [`look_schemas`](components::theme::look_schemas), its components (`Button`, `Select`,
//!   `Combobox`, `Dialog`, `HoverCard`, `Menu`, `SegmentedControl`, `Tree`, `KeymapEditor`,
//!   `AutoLayout`, `Slot`, `Icon`) with their meta files, and the meta files' types
//!   (`ComponentMeta<C>`), for Rust views and TSX. In TSX it is the UI set `tinto/components`
//!   ([`components::set`]), which every app's set serves.
//! - [`devtools_protocol`] ([`tinto_devtools_protocol`]): the agent protocol of the dev tools, the
//!   messages between an app's dev-build agent and a tool's hub, for a tool written in Rust.
//! - [`i18n`] and [`intl`]: [dXn.I18n](https://github.com/dXnSix/dXn.I18n) and
//!   [dXn.Intl](https://github.com/dXnSix/dXn.Intl), which the i18n service wraps, for their
//!   message, number and date types.
//!
//! # Features
//!
//! One per service crate, named after the service, each enabling that crate alone; none implies
//! another (a service that needs one the app did not register fails the app's start, naming it):
//!
//! | Feature | Crate, at `tinto::services::<name>` | Builder extension in the prelude | Default |
//! | --- | --- | --- | --- |
//! | `platform` | `tinto_services_platform` | `PlatformAppBuilderExt` (`add_platform`) | yes |
//! | `suspension` | `tinto_services_suspension` | `SuspensionAppBuilderExt` (`add_suspension`) | yes |
//! | `assets` | `tinto_services_assets` | `AssetAppBuilderExt` (`add_assets`) | yes |
//! | `fonts` | `tinto_services_fonts` | `FontAppBuilderExt` (`add_fonts`) | yes |
//! | `application_configuration` | `tinto_services_application_configuration` | `ApplicationConfigurationAppBuilderExt` | |
//! | `history` | `tinto_services_history` | `HistoryAppBuilderExt` | |
//! | `i18n` | `tinto_services_i18n`, with `tr!` in the prelude and `tinto::checked` | `I18nAppBuilderExt` | |
//! | `input_map` | `tinto_services_input_map` | `InputMapAppBuilderExt` | |
//! | `logging` | `tinto_services_logging` | `LoggingAppBuilderExt` | |
//! | `navigation` | `tinto_services_navigation`, with `navigation_region`/`navigation_view` in the prelude | `NavigationAppBuilderExt` | |
//! | `operations` | `tinto_services_operations` | `OperationsAppBuilderExt` | |
//! | `selection` | `tinto_services_selection` | `SelectionAppBuilderExt` | |
//! | `storage` | `tinto_services_storage` | `StorageAppBuilderExt` | |
//! | `theme` | `tinto_services_theme` | `ThemeAppBuilderExt` (`add_theme`) | |
//!
//! The defaults are the four services the host requires; a feature off removes its crate from
//! the build. With `theme`'s service registered, the theme's light/dark changes through it (with
//! the color scheme, or the app's choice); without it, Tinto's theme shows its `colorMode`
//! default, `light`. Density, OS and contrast are never followed from the platform: an app picks
//! them with the service's `set_context`. `tinto = { version = "…", features = ["i18n", "storage"] }` adds two.
//!
//! A TSX app's crate is one attribute at its root, its UI set with Tinto's TS classes and every
//! enabled service's set, serving Tinto's components as the set `tinto/components`
//! ([`native_module`]); an app's own Rust services reach TS as [`app_extension`]s.
//!
//! ```no_run
//! # #[cfg(all(feature = "platform", feature = "suspension", feature = "assets", feature = "fonts"))]
//! # mod app {
//! use tinto::prelude::*;
//!
//! /// Starts the app from the root component.
//! fn start() {
//!     TintoAppBuilder::new()
//!         .add_platform()
//!         .add_suspension()
//!         .add_assets(|_| {})
//!         .add_fonts(|_| {})
//!         .add_app_settings("my-app")
//!         .start();
//! }
//! # }
//! ```

pub use tinto_app as app;
pub use tinto_app_nsh as app_nsh;
pub use tinto_components as components;
pub use tinto_devtools_protocol as devtools_protocol;

pub use dxn_i18n as i18n;
pub use dxn_intl as intl;

/// Tinto's implementations of the services, one crate per service, each behind the feature of its
/// name: an enabled crate is `tinto::services::<name>`, its builder extension is in the
/// [`prelude`], and its TS side is in every [`native_module`]'s set. The traits they implement
/// are the core's, `tinto::app::services::<name>`.
pub mod services {
    #[cfg(feature = "application_configuration")]
    pub use tinto_services_application_configuration as application_configuration;
    #[cfg(feature = "assets")]
    pub use tinto_services_assets as assets;
    #[cfg(feature = "commands")]
    pub use tinto_services_commands as commands;
    #[cfg(feature = "fonts")]
    pub use tinto_services_fonts as fonts;
    #[cfg(feature = "history")]
    pub use tinto_services_history as history;
    #[cfg(feature = "i18n")]
    pub use tinto_services_i18n as i18n;
    #[cfg(feature = "input_map")]
    pub use tinto_services_input_map as input_map;
    #[cfg(feature = "logging")]
    pub use tinto_services_logging as logging;
    #[cfg(feature = "navigation")]
    pub use tinto_services_navigation as navigation;
    #[cfg(feature = "operations")]
    pub use tinto_services_operations as operations;
    #[cfg(feature = "platform")]
    pub use tinto_services_platform as platform;
    #[cfg(feature = "selection")]
    pub use tinto_services_selection as selection;
    #[cfg(feature = "sqlite")]
    pub use tinto_services_sqlite as sqlite;
    #[cfg(feature = "storage")]
    pub use tinto_services_storage as storage;
    #[cfg(feature = "storage_sqlite")]
    pub use tinto_services_storage_sqlite as storage_sqlite;
    #[cfg(feature = "suspension")]
    pub use tinto_services_suspension as suspension;
    #[cfg(feature = "theme")]
    pub use tinto_services_theme as theme;
}

/// Exports a Rust extension of the app builder to TS (`#[tinto::app_extension] fn
/// add_weather(builder: TintoAppBuilder) -> TintoAppBuilder` is TS's builder method
/// `builder.addWeather()`); register it in the [`native_module`] function's body
/// (`registry.class_extension::<add_weather>()`).
pub use tinto_app_nsh::app_extension;

/// Makes a Rust trait implementable from TS while Rust resolves it as `Arc<dyn Trait>`; register
/// it in the [`native_module`] function's body (`registry.contract::<dyn WeatherSource>()`).
pub use tinto_app_nsh::contract;

/// The UI set of an app's crate: NSH's `#[native_module("my-app")]` on the function, whose body
/// first registers Tinto's TS classes (`tinto::app_nsh::register`: the builder, the provider and
/// its tokens, the startup and options classes), the set of every service crate the umbrella's
/// features enable (its classes, its contract's interface and its builder method:
/// `addFonts`, `addI18n`, …), and serves Tinto's component library, the set `tinto/components`
/// (`registry.serve(tinto::components::set())`: the components, the meta files' types, Tinto's roles
/// and theme document), then runs the function's own body, the app's exports:
///
/// ```ignore
/// use tinto::prelude::*;
///
/// #[tinto::native_module("my-app")]
/// fn native(registry: &mut Registry) {}
///
/// #[tinto::native_module("my-app")]
/// fn native(registry: &mut Registry) {
///     registry.register::<Glyph>().class_extension::<add_weather>();
/// }
/// ```
///
/// With the default features a TS `TintoAppBuilder` has `addPlatform`, `addSuspension`,
/// `addAssets` and `addFonts`; `features = ["i18n"]` adds `addI18n` and the `I18nService` class.
/// TSX imports the set by the specifier (`import { TintoAppBuilder } from "my-app"`), and Tinto's
/// components by the library's (`import { Button } from "tinto/components"`). The crate
/// gains `pub fn registry()`, as with NSH's attribute, and NSH's CLI reads the specifier from the
/// attribute's line in the crate's source, so the set is found on every target.
#[doc(inline)]
pub use tinto_app_nsh::native_module;

/// `tr!` with the call checked against the app's messages when it builds: `use
/// tinto::checked::tr;` after the prelude's glob import uses it in place of the prelude's
/// (feature `i18n`).
#[cfg(feature = "i18n")]
pub use tinto_services_i18n::checked;

/// What [`native_module`] expands to; not part of the API.
#[doc(hidden)]
pub mod __private {
    use tinto_app_nsh::__private::nsh_core::element::Registry;

    /// Registers Tinto's TS classes and the set of each service crate the umbrella's features
    /// enable, in that order, and serves Tinto's component library (`tinto/components`): what an
    /// app's set holds and serves before its own exports.
    pub fn register(registry: &mut Registry) {
        tinto_app_nsh::register(registry);
        #[cfg(feature = "application_configuration")]
        tinto_services_application_configuration::register(registry);
        #[cfg(feature = "assets")]
        tinto_services_assets::register(registry);
        #[cfg(feature = "commands")]
        tinto_services_commands::register(registry);
        #[cfg(feature = "fonts")]
        tinto_services_fonts::register(registry);
        #[cfg(feature = "history")]
        tinto_services_history::register(registry);
        #[cfg(feature = "i18n")]
        tinto_services_i18n::register(registry);
        #[cfg(feature = "input_map")]
        tinto_services_input_map::register(registry);
        #[cfg(feature = "logging")]
        tinto_services_logging::register(registry);
        #[cfg(feature = "navigation")]
        tinto_services_navigation::register(registry);
        #[cfg(feature = "operations")]
        tinto_services_operations::register(registry);
        #[cfg(feature = "platform")]
        tinto_services_platform::register(registry);
        #[cfg(feature = "selection")]
        tinto_services_selection::register(registry);
        #[cfg(feature = "sqlite")]
        tinto_services_sqlite::register(registry);
        #[cfg(feature = "storage")]
        tinto_services_storage::register(registry);
        #[cfg(feature = "storage_sqlite")]
        tinto_services_storage_sqlite::register(registry);
        #[cfg(feature = "suspension")]
        tinto_services_suspension::register(registry);
        #[cfg(feature = "theme")]
        tinto_services_theme::register(registry);
        let components = tinto_components::set();
        if registry.specifier() == Some("tinto") {
            registry.submodule(components);
        } else {
            registry.serve(components);
        }
    }
}

/// Tinto's Rust `nshm` UI set (`"tinto"`): registers Tinto's TS classes and every enabled service
/// feature's set, and serves Tinto's component library under `"tinto/components"`.
#[nsh_core::element::native_module("tinto")]
fn native(registry: &mut nsh_core::element::Registry) {
    crate::__private::register(registry);
}

/// What an app uses most: the core's prelude, the NSH layer's classes, hooks and builder
/// extensions, and each enabled service crate's builder extension (with `tr!` and the i18n
/// contracts for `i18n`, `navigation_region` and `navigation_view` for `navigation`).
pub mod prelude {
    pub use tinto_app::prelude::*;

    #[cfg(feature = "i18n")]
    pub use tinto_app::services::i18n::{I18nService, MessageFormatter};
    /// The registry a [`native_module`](crate::native_module) function adds the app's exports to.
    pub use tinto_app_nsh::__private::nsh_core::element::Registry;
    pub use tinto_app_nsh::ts::ContractRegistryExt;
    pub use tinto_app_nsh::{ActivatableViewModel, ActivationToken, ViewModelActivator};
    pub use tinto_app_nsh::{
        AppError, AppSettingsAppBuilderExt, AppState, Observable, ReactiveCommand, ScreenScope,
        StartAppBuilderExt, UiCommand, app_services, app_state, install, provide_services,
        services, use_command, use_event_stream, use_list, use_reactive, use_screen_scope,
        use_state_cell, use_stream, use_two_way, use_view_model,
    };
    pub use tinto_app_nsh::{DevLayer, DevTools, dev_layer};
    #[cfg(feature = "application_configuration")]
    pub use tinto_services_application_configuration::ApplicationConfigurationAppBuilderExt;
    #[cfg(feature = "assets")]
    pub use tinto_services_assets::AssetAppBuilderExt;
    #[cfg(feature = "commands")]
    pub use tinto_services_commands::CommandsAppBuilderExt;
    #[cfg(feature = "fonts")]
    pub use tinto_services_fonts::FontAppBuilderExt;
    #[cfg(feature = "history")]
    pub use tinto_services_history::HistoryAppBuilderExt;
    #[cfg(feature = "i18n")]
    pub use tinto_services_i18n::{Args, I18nAppBuilderExt, tr};
    #[cfg(feature = "input_map")]
    pub use tinto_services_input_map::InputMapAppBuilderExt;
    #[cfg(feature = "logging")]
    pub use tinto_services_logging::LoggingAppBuilderExt;
    #[cfg(feature = "navigation")]
    pub use tinto_services_navigation::{
        NavigationAppBuilderExt, navigation_region, navigation_view,
    };
    #[cfg(feature = "operations")]
    pub use tinto_services_operations::OperationsAppBuilderExt;
    #[cfg(feature = "platform")]
    pub use tinto_services_platform::PlatformAppBuilderExt;
    #[cfg(feature = "selection")]
    pub use tinto_services_selection::SelectionAppBuilderExt;
    #[cfg(feature = "sqlite")]
    pub use tinto_services_sqlite::SQLiteAppBuilderExt;
    #[cfg(feature = "storage")]
    pub use tinto_services_storage::StorageAppBuilderExt;
    #[cfg(feature = "storage_sqlite")]
    pub use tinto_services_storage_sqlite::StorageSQLiteAppBuilderExt;
    #[cfg(feature = "suspension")]
    pub use tinto_services_suspension::SuspensionAppBuilderExt;
    #[cfg(feature = "theme")]
    pub use tinto_services_theme::{
        CompiledLookProvider, LookTableCompiler, STARTER_LOOK_JSON, STARTER_THEME_JSON,
        ThemeAppBuilderExt,
    };
}
