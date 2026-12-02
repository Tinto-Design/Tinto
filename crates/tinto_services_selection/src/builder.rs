//! `add_selection`: in Rust ([`SelectionAppBuilderExt`]) and in TS ([`SelectionBuilder`], a
//! class extension of the host's `TintoAppBuilder`).

use std::sync::Arc;

use nsh_core::prelude::*;
use tinto_app::AppBuilder;
use tinto_app::services::navigation::NavigationService;
use tinto_app::services::selection::SelectionService;
use tinto_app_nsh::ts::TintoAppBuilder;

use crate::service::TintoSelection;

/// What an app registering Tinto's selection service without a navigation service is told.
const NAVIGATION_HINT: &str = "add_navigation(..) (addNavigation in TS) from \
                               tinto_services_navigation, or register your own dyn \
                               NavigationService";

/// Registers Tinto's selection service on an app builder.
pub trait SelectionAppBuilderExt: AppBuilder {
    /// Registers Tinto's selection service as the app's `dyn SelectionService`, replacing any
    /// other. It clears on every route change of the app's `dyn NavigationService`, which it
    /// requires (registered before or after it): without one, the app does not build.
    fn add_selection(mut self) -> Self {
        let services = self.services_mut();
        services.require_for::<dyn SelectionService, dyn NavigationService>(NAVIGATION_HINT);
        services.replace_service_factory_as::<dyn SelectionService>(|services| {
            let navigation = services
                .required_service::<dyn NavigationService>()
                .unwrap_or_else(|error| {
                    panic!("the selection service needs {NAVIGATION_HINT}: {error}")
                });
            Arc::new(TintoSelection::new(navigation.as_ref())) as Arc<dyn SelectionService>
        });
        self
    }
}

impl<T> SelectionAppBuilderExt for T where T: AppBuilder {}

/// The methods `tinto_services_selection` adds to TS's `TintoAppBuilder`.
pub struct SelectionBuilder;

#[class_extension(TintoAppBuilder)]
impl SelectionBuilder {
    /// Registers the app's selection service.
    pub fn add_selection(
        this: Instance<TintoAppBuilder>,
    ) -> Result<Instance<TintoAppBuilder>, String> {
        TintoAppBuilder::extend_with(this, SelectionAppBuilderExt::add_selection)
    }
}
