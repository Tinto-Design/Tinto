//! Tinto's default key-value storage on NSH and in-memory key-value stores: implementations of
//! [`tinto_app::services::storage::KeyValueStore`] and
//! [`tinto_app::services::storage::SecureKeyValueStore`].
//!
//! - `add_default_key_value_store()` keeps the app's values in NSH's storage (the device's: a
//!   file in the app's data directory, or the browser's `localStorage`), persistent and reachable
//!   from any thread via [`DefaultKeyValueStore`], shared through NSH by surfaces over one NSH
//!   storage.
//! - `add_in_memory_key_value_store()` keeps values in memory for the app's life
//!   ([`InMemoryKeyValueStore`]).
//! - `add_in_memory_secure_key_value_store()` keeps sensitive values in memory for tests and
//!   previews ([`InMemorySecureKeyValueStore`]).
//!
//! - Rust: `TintoAppBuilder::new().add_default_key_value_store()` ([`StorageAppBuilderExt`]), then
//!   `services.required_service::<dyn KeyValueStore>()`.
//! - TS: `new TintoAppBuilder().addDefaultKeyValueStore()` (or `addInMemoryKeyValueStore()`,
//!   `addInMemorySecureKeyValueStore()`), with the classes [`KeyValueStore`] and
//!   [`SecureKeyValueStore`] over whichever `dyn KeyValueStore` / `dyn SecureKeyValueStore` is
//!   registered.
//! - The app's set: [`register`].

#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

mod builder;
mod memory;
mod nsh_store;

use nsh_core::element::Registry;

pub use builder::{StorageAppBuilderExt, StorageBuilder};
pub use memory::{InMemoryKeyValueStore, InMemorySecureKeyValueStore};
pub use nsh_store::{DefaultKeyValueStore, STORAGE_PREFIX};
pub use tinto_app_nsh::services::storage_ts::{
    KeyValueStore, KeyValueStoreContract, STORAGE_CAPABILITIES, STORAGE_SECURITY_LEVEL,
    SecureKeyValueStore, SecureKeyValueStoreContract,
};

/// Adds the storage's TS side to an app's set: the classes [`KeyValueStore`] and
/// [`SecureKeyValueStore`], their contracts (`KeyValueStoreContract`,
/// `SecureKeyValueStoreContract`), `builder.addDefaultKeyValueStore()`,
/// `builder.addInMemoryKeyValueStore()`, and `builder.addInMemorySecureKeyValueStore()`.
pub fn register(registry: &mut Registry) {
    tinto_app_nsh::services::storage_ts::register_storage_contracts(registry);
    registry.class_extension::<StorageBuilder>();
}
