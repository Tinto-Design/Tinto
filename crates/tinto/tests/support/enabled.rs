//! The service crates the umbrella's features enable in the test's build, independently of the
//! umbrella's own registration: their sets and their TS builder methods.

#![allow(dead_code)]

use tinto::prelude::Registry;

/// Each service's feature, its builder method in TS and whether the test's build enables it.
pub const BUILDER_METHODS: [(&str, &str, bool); 18] = [
    (
        "application_configuration",
        "addApplicationConfiguration",
        cfg!(feature = "application_configuration"),
    ),
    ("assets", "addAssets", cfg!(feature = "assets")),
    ("commands", "addCommands", cfg!(feature = "commands")),
    ("fonts", "addFonts", cfg!(feature = "fonts")),
    ("history", "addHistory", cfg!(feature = "history")),
    ("i18n", "addI18n", cfg!(feature = "i18n")),
    ("input_map", "addInputMap", cfg!(feature = "input_map")),
    ("logging", "addFileLogging", cfg!(feature = "logging")),
    ("logging", "addInMemoryLogging", cfg!(feature = "logging")),
    ("navigation", "addNavigation", cfg!(feature = "navigation")),
    ("operations", "addOperations", cfg!(feature = "operations")),
    ("platform", "addPlatform", cfg!(feature = "platform")),
    ("selection", "addSelection", cfg!(feature = "selection")),
    ("sqlite", "addSQLiteStorage", cfg!(feature = "sqlite")),
    (
        "storage",
        "addDefaultKeyValueStore",
        cfg!(feature = "storage"),
    ),
    (
        "storage_sqlite",
        "addSQLiteKeyValueStorage",
        cfg!(feature = "storage_sqlite"),
    ),
    ("suspension", "addSuspension", cfg!(feature = "suspension")),
    ("theme", "addTheme", cfg!(feature = "theme")),
];

/// Adds the set of every service crate the test's build enables, through `tinto::services`.
#[allow(unused_variables)]
pub fn register_service_sets(registry: &mut Registry) {
    #[cfg(feature = "application_configuration")]
    tinto::services::application_configuration::register(registry);
    #[cfg(feature = "assets")]
    tinto::services::assets::register(registry);
    #[cfg(feature = "commands")]
    tinto::services::commands::register(registry);
    #[cfg(feature = "fonts")]
    tinto::services::fonts::register(registry);
    #[cfg(feature = "history")]
    tinto::services::history::register(registry);
    #[cfg(feature = "i18n")]
    tinto::services::i18n::register(registry);
    #[cfg(feature = "input_map")]
    tinto::services::input_map::register(registry);
    #[cfg(feature = "logging")]
    tinto::services::logging::register(registry);
    #[cfg(feature = "navigation")]
    tinto::services::navigation::register(registry);
    #[cfg(feature = "operations")]
    tinto::services::operations::register(registry);
    #[cfg(feature = "platform")]
    tinto::services::platform::register(registry);
    #[cfg(feature = "selection")]
    tinto::services::selection::register(registry);
    #[cfg(feature = "sqlite")]
    tinto::services::sqlite::register(registry);
    #[cfg(feature = "storage")]
    tinto::services::storage::register(registry);
    #[cfg(feature = "storage_sqlite")]
    tinto::services::storage_sqlite::register(registry);
    #[cfg(feature = "suspension")]
    tinto::services::suspension::register(registry);
    #[cfg(feature = "theme")]
    tinto::services::theme::register(registry);
}
