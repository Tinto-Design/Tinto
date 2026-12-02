//! `add_application_configuration`: in Rust ([`ApplicationConfigurationAppBuilderExt`]) and in
//! TS ([`ApplicationConfigurationBuilder`], a class extension of the host's `TintoAppBuilder`).

use std::sync::Arc;

use nsh_core::prelude::*;
use tinto_app::services::application_configuration::{
    ApplicationConfiguration, ApplicationConfigurationService,
};
use tinto_app::services::platform::PlatformInfoService;
use tinto_app::{AppBuilder, ServiceAppBuilderExt as _};
use tinto_app_nsh::ts::{TintoAppBuilder, record};

use crate::APPLICATION_CONFIGURATION_PATH;
use crate::options_ts::ApplicationConfigurationOptions;
use crate::service::TintoConfiguration;

/// What an app registering Tinto's application configuration without a platform service is told.
const PLATFORM_HINT: &str = "add_platform() (addPlatform in TS) from tinto_services_platform, or \
                             register your own dyn PlatformInfoService";

/// Registers Tinto's application configuration on an app builder.
pub trait ApplicationConfigurationAppBuilderExt: AppBuilder {
    /// Registers Tinto's application configuration as the app's
    /// `dyn ApplicationConfigurationService`, replacing any other; it follows the user's motion
    /// setting from the app's `dyn PlatformInfoService`, which it requires (`add_platform()`
    /// from `tinto_services_platform`, or the app's own). Its [`ApplicationConfiguration`] binds
    /// from [`APPLICATION_CONFIGURATION_PATH`], then `configure` changes it; invalid settings
    /// fail startup. When the configuration reloads, the service takes the new settings.
    fn add_application_configuration(
        self,
        configure: impl Fn(&mut ApplicationConfiguration) + Send + Sync + 'static,
    ) -> Self {
        let mut builder = self.add_options::<ApplicationConfiguration>(|options| {
            options
                .bind(APPLICATION_CONFIGURATION_PATH)
                .configure(configure)
                .validate(
                    |options| options.validate().is_ok(),
                    "the application configuration is invalid",
                )
                .validate_on_start();
        });
        let services = builder.services_mut();
        services.require_for::<dyn ApplicationConfigurationService, dyn PlatformInfoService>(
            PLATFORM_HINT,
        );
        services.replace_service_factory_as::<TintoConfiguration>(|services| {
            let platform = services
                .required_service::<dyn PlatformInfoService>()
                .unwrap_or_else(|error| {
                    panic!("the application configuration needs the platform: {error}")
                });
            let monitor = services.options_monitor::<ApplicationConfiguration>();
            let options = monitor.current_value().unwrap_or_else(|error| {
                panic!("the application configuration is invalid: {error}")
            });
            let service = TintoConfiguration::new(options.cloned(), &platform)
                .unwrap_or_else(|error| panic!("{error}"));
            let updated = Arc::downgrade(&service);
            // Lives as long as the monitor's options, the root's.
            monitor
                .on_change(move |options, _name| {
                    // Startup-only and invalid changes keep the settings as they are.
                    if let Some(service) = updated.upgrade() {
                        let _ = service.replace(options.value().clone());
                    }
                })
                .detach();
            service
        });
        services.replace_service_factory_as::<dyn ApplicationConfigurationService>(|services| {
            services
                .required_service::<TintoConfiguration>()
                .unwrap_or_else(|error| {
                    panic!("Tinto's application configuration is registered: {error}")
                })
        });
        builder
    }
}

impl<T> ApplicationConfigurationAppBuilderExt for T where T: AppBuilder {}

/// The methods `tinto_services_application_configuration` adds to TS's `TintoAppBuilder`.
pub struct ApplicationConfigurationBuilder;

#[class_extension(TintoAppBuilder)]
impl ApplicationConfigurationBuilder {
    /// Registers the app's configuration service (`Tinto:Application`: its layout direction,
    /// motion and other settings; it needs a platform service, `addPlatform`); `configure` sets
    /// its settings (`options.name("My App")`) after configuration's.
    pub fn add_application_configuration(
        this: Instance<TintoAppBuilder>,
        #[args(options)] configure: Option<Callback<Instance<ApplicationConfigurationOptions>>>,
    ) -> Result<Instance<TintoAppBuilder>, String> {
        let steps = record(
            ApplicationConfigurationOptions::new(),
            configure,
            ApplicationConfigurationOptions::take,
        )?;
        TintoAppBuilder::extend_with(this, move |builder| {
            builder.add_application_configuration(move |settings| {
                for step in &steps {
                    step.apply(settings);
                }
            })
        })
    }
}
