//! The app builder ([`TintoAppBuilder`]) and the traits service crates extend it through
//! ([`AppBuilder`], with [`ServiceAppBuilderExt`], [`ConfigurationAppBuilderExt`] and
//! [`ReadyAppBuilderExt`]). Starting the app is the NSH host's (`tinto_app_nsh`).

mod builder;
mod configuration_ext;
mod ready;
mod service_ext;
mod tinto_app_builder;

pub use builder::AppBuilder;
pub use configuration_ext::ConfigurationAppBuilderExt;
pub use ready::{ReadyAppBuilderExt, ReadyContext, ReadyError, ReadyHooks, ReadyResult};
pub use service_ext::ServiceAppBuilderExt;
pub use tinto_app_builder::{AppBuildError, TintoAppBuilder};
