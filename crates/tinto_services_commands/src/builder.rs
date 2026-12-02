//! `add_commands`: in Rust ([`CommandsAppBuilderExt`]) and in TS ([`CommandsBuilder`], a class
//! extension of the host's `TintoAppBuilder`).

use std::sync::Arc;

use nsh_core::prelude::*;
use tinto_app::AppBuilder;
use tinto_app::services::commands::{CommandService, ContextService};
use tinto_app::services::input_map::InputMapService;
use tinto_app_nsh::ts::TintoAppBuilder;

use crate::context::TintoContext;
use crate::service::TintoCommands;

/// Registers Tinto's context and command services on an app builder.
pub trait CommandsAppBuilderExt: AppBuilder {
    /// Registers Tinto's context service (`dyn ContextService`) and command service
    /// (`dyn CommandService`), replacing any earlier registrations of them.
    ///
    /// If the app also registers a `dyn InputMapService` (before or after `add_commands()`),
    /// the command service resolves shortcuts and active keybindings from it automatically; no
    /// `InputMapService` is required to use commands standalone.
    fn add_commands(mut self) -> Self {
        let services = self.services_mut();
        services
            .replace_service_factory_as::<TintoContext>(|_services| Arc::new(TintoContext::new()));
        services.replace_service_factory_as::<dyn ContextService>(|services| {
            services
                .required_service::<TintoContext>()
                .unwrap_or_else(|error| panic!("Tinto's context service is registered: {error}"))
                as Arc<dyn ContextService>
        });
        services.replace_service_factory_as::<TintoCommands>(|services| {
            let context = services
                .required_service::<dyn ContextService>()
                .unwrap_or_else(|error| panic!("Tinto's context service is registered: {error}"));
            let input_map = services.service::<dyn InputMapService>();
            Arc::new(TintoCommands::new(context, input_map))
        });
        services.replace_service_factory_as::<dyn CommandService>(|services| {
            services
                .required_service::<TintoCommands>()
                .unwrap_or_else(|error| panic!("Tinto's command service is registered: {error}"))
                as Arc<dyn CommandService>
        });
        self
    }
}

impl<T> CommandsAppBuilderExt for T where T: AppBuilder {}

/// The methods `tinto_services_commands` adds to TS's `TintoAppBuilder`.
pub struct CommandsBuilder;

#[class_extension(TintoAppBuilder)]
impl CommandsBuilder {
    /// Registers the app's context service (`ContextService`) and command service
    /// (`CommandService`), optionally observing `InputMapService` if registered.
    pub fn add_commands(
        this: Instance<TintoAppBuilder>,
    ) -> Result<Instance<TintoAppBuilder>, String> {
        TintoAppBuilder::extend_with(this, CommandsAppBuilderExt::add_commands)
    }
}
