//! `add_operations`: in Rust ([`OperationsAppBuilderExt`]) and in TS ([`OperationsBuilder`], a
//! class extension of the host's `TintoAppBuilder`).

use std::sync::Arc;

use nsh_core::prelude::*;
use tinto_app::AppBuilder;
use tinto_app::services::operations::OperationService;
use tinto_app_nsh::ts::TintoAppBuilder;

use crate::service::TintoOperations;

/// Registers Tinto's operation service on an app builder.
pub trait OperationsAppBuilderExt: AppBuilder {
    /// Registers Tinto's operation service as the app's `dyn OperationService`, replacing any
    /// other: it applies operations through their targets' handlers, in transactions, and
    /// publishes them for the app's history and peers. Nothing to initialize: it is ready once
    /// made.
    fn add_operations(mut self) -> Self {
        self.services_mut()
            .replace_service_factory_as::<dyn OperationService>(|_| {
                Arc::new(TintoOperations::new())
            });
        self
    }
}

impl<T> OperationsAppBuilderExt for T where T: AppBuilder {}

/// The methods `tinto_services_operations` adds to TS's `TintoAppBuilder`.
pub struct OperationsBuilder;

#[class_extension(TintoAppBuilder)]
impl OperationsBuilder {
    /// Registers the app's operation service (the commands its history undoes and redoes).
    pub fn add_operations(
        this: Instance<TintoAppBuilder>,
    ) -> Result<Instance<TintoAppBuilder>, String> {
        TintoAppBuilder::extend_with(this, OperationsAppBuilderExt::add_operations)
    }
}
