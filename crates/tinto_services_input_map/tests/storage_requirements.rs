//! Tinto's input map keeps the user's document in the app's key-value store, which it requires
//! and never registers: it fails the build without a `dyn KeyValueStore`, naming how to add one,
//! and starts over the app's own store (no startup service), after it.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::Arc;

use futures::executor::block_on;
use tinto_app::di::StartupInitializationContext;
use tinto_app::services::input_map::{InputMapDocument, InputMapService, InputMapSource};
use tinto_app::services::storage::KeyValueStore;
use tinto_app::testing::FakeKeyValueStore;
use tinto_app::{AppBuilder as _, TintoAppBuilder};
use tinto_services_input_map::{
    INPUT_MAP_STORAGE_BUCKET, INPUT_MAP_USER_DOCUMENT_KEY, InputMapAppBuilderExt as _,
};

#[test]
fn without_a_store_the_build_names_what_to_add() {
    let Err(error) = TintoAppBuilder::new().add_input_map(|_| {}).build() else {
        panic!("the build fails");
    };
    let error = error.to_string();
    assert!(error.contains("InputMapService"), "{error}");
    assert!(error.contains("KeyValueStore"), "{error}");
    assert!(error.contains("add_default_key_value_store()"), "{error}");
    assert!(error.contains("tinto_services_storage"), "{error}");
}

#[test]
fn it_registers_no_store() {
    let mut builder = TintoAppBuilder::new().add_input_map(|_| {});
    assert!(
        !builder
            .services_mut()
            .contains_service::<dyn KeyValueStore>()
    );
}

#[test]
fn over_the_app_s_own_store_it_starts() {
    let store = FakeKeyValueStore::new();
    block_on(store.set(
        INPUT_MAP_STORAGE_BUCKET.into(),
        INPUT_MAP_USER_DOCUMENT_KEY.into(),
        serde_json::to_vec(&InputMapDocument::new(InputMapSource::User, 3, Vec::new())).unwrap(),
    ))
    .unwrap();
    let mut builder = TintoAppBuilder::new();
    builder
        .services_mut()
        .add_singleton_as::<dyn KeyValueStore>(Arc::clone(&store) as Arc<dyn KeyValueStore>);
    let services = builder.add_input_map(|_| {}).build().unwrap();
    block_on(
        services
            .startup_registry()
            .initialize(StartupInitializationContext::new(services.clone())),
    )
    .unwrap();
    let input_map = services.required_service::<dyn InputMapService>().unwrap();
    assert_eq!(input_map.revision(), 3, "read from the app's store");
}
