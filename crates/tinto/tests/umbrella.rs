//! The umbrella crate: one dependency and one prelude reach the core, the services the features
//! enable (`tinto::services::<name>`, their builder extensions in the prelude), the NSH layer and
//! the component library. Its groups run under the default features (the four services the host
//! requires) and under every feature.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use tinto::prelude::*;

#[cfg(all(
    feature = "platform",
    feature = "suspension",
    feature = "assets",
    feature = "fonts"
))]
#[test]
fn the_defaults_bring_the_four_services_the_host_requires() {
    use tinto::app::services::assets::AssetService;
    use tinto::app::services::fonts::FontService;
    use tinto::app::services::platform::PlatformInfoService;
    use tinto::app::services::suspension::SuspensionService;

    // Their builder extensions are in the prelude.
    let builder = TintoAppBuilder::new()
        .add_platform()
        .add_suspension()
        .add_assets(|_| {})
        .add_fonts(|_| {});
    let services = builder.build().unwrap();
    assert!(services.service::<dyn PlatformInfoService>().is_some());
    assert!(services.service::<dyn SuspensionService>().is_some());
    assert!(services.service::<dyn AssetService>().is_some());
    assert!(services.service::<dyn FontService>().is_some());
    // Their crates are `tinto::services::<name>`, their TS classes there.
    let _: [fn(&mut Registry); 4] = [
        tinto::services::platform::register,
        tinto::services::suspension::register,
        tinto::services::assets::register,
        tinto::services::fonts::register,
    ];
    let _: Option<&tinto::services::platform::PlatformInfoService> = None;
    let _: Option<&tinto::services::suspension::SuspensionService> = None;
    let _: Option<&tinto::services::assets::AssetService> = None;
    let _: Option<&tinto::services::fonts::FontService> = None;
}

#[cfg(all(feature = "operations", feature = "history", feature = "i18n"))]
#[test]
fn the_prelude_builds_an_app_with_the_services() {
    use futures::executor::block_on;

    let builder = TintoAppBuilder::new()
        .add_operations()
        .add_history()
        .add_i18n(|options| {
            options
                .auto_load_assets(false)
                .follow_platform(false)
                .default_language("hr");
        });
    // The platform and asset services `add_i18n` requires.
    let services = tinto::app::testing::add_host_fakes(builder)
        .build()
        .unwrap();
    let i18n = services.required_service::<dyn I18nService>().unwrap();
    block_on(i18n.add_resource("hr".into(), None, r#"{ "hi": "Bok, {$name}!" }"#.into())).unwrap();
    let formatter = services.required_service::<dyn MessageFormatter>().unwrap();
    assert_eq!(
        formatter.format("hi", &Args::new().with("name", "Ana")),
        "Bok, Ana!"
    );
    // `tr!` is the id outside an engine.
    assert_eq!(tr!("hi", name = "Ana"), "hi");
    assert!(
        services
            .service::<dyn tinto::app::services::history::HistoryService>()
            .is_some()
    );
    assert!(
        services
            .service::<dyn tinto::app::services::operations::OperationService>()
            .is_some()
    );
}

#[test]
fn the_crates_are_reachable_by_name() {
    let _: fn() -> tinto::app::TintoAppBuilder = tinto::app::TintoAppBuilder::new;
    let locale = tinto::intl::parse_locale("de-AT").unwrap();
    assert_eq!(locale.to_string(), "de-AT");
    let message = tinto::i18n::Message::parse("Hello").unwrap();
    assert_eq!(message.format(&locale, &tinto::i18n::Args::new()), "Hello");
    // The TSX classes, and a Rust root's start.
    let _: Option<&tinto::app_nsh::ts::ServiceProvider> = None;
    let _: fn(TintoAppBuilder) = StartAppBuilderExt::start;
    // The screen's (or the surface root's) provider, for Rust components.
    let _: fn() -> Result<ServiceProvider, AppError> = services;
    // The component library and its look providers/schemas: no hardcoded roles or embedded theme.
    let schemas = tinto::components::theme::look_schemas();
    assert!(
        schemas
            .iter()
            .any(|s| s.library == "tinto/components" && s.component == "Button")
    );
    let _provider: std::sync::Arc<dyn tinto::components::theme::TintoLookProvider> =
        tinto::components::theme::use_tinto_look();
    let _set: fn() -> nsh_core::element::Registry = tinto::components::set;
    assert_eq!(tinto::components::SPECIFIER, "tinto/components");
}

#[cfg(all(
    feature = "application_configuration",
    feature = "history",
    feature = "i18n",
    feature = "input_map",
    feature = "logging",
    feature = "navigation",
    feature = "operations",
    feature = "selection",
    feature = "storage",
    feature = "theme"
))]
#[test]
fn every_other_service_crate_is_reachable_under_its_feature() {
    let _: [fn(&mut Registry); 10] = [
        tinto::services::application_configuration::register,
        tinto::services::history::register,
        tinto::services::i18n::register,
        tinto::services::input_map::register,
        tinto::services::logging::register,
        tinto::services::navigation::register,
        tinto::services::operations::register,
        tinto::services::selection::register,
        tinto::services::storage::register,
        tinto::services::theme::register,
    ];
    // Their builder extensions are in the prelude.
    let _ = TintoAppBuilder::new()
        .add_application_configuration(|_| {})
        .add_input_map(|_| {})
        .add_in_memory_logging(|_| {})
        .add_navigation(|_| {})
        .add_selection()
        .add_default_key_value_store()
        .add_operations()
        .add_history()
        .add_theme(|_| {});
    #[allow(unused_imports)]
    use tinto::prelude::{navigation_region, navigation_view};
    // `tr!` comes with `i18n`, and its checked form (which reads an app's messages when it
    // builds, so it is only named here).
    assert_eq!(tr!("hi"), "hi");
    #[allow(unused_imports)]
    use tinto::checked::tr as checked_tr;
}
