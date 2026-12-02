//! Shared TypeScript contract classes and aliases for [`tinto_app::services::storage`].
//!
//! Both `tinto_services_storage` (default NSH + in-memory stores) and
//! `tinto_services_storage_sqlite` (SQLite / IndexedDB stores) implement the same `KeyValueStore`
//! and `SecureKeyValueStore` contracts without depending on each other. Defining the TS contract
//! classes once here lets both crates call [`register_storage_contracts`] idempotently even when
//! both features are enabled in the same app.

use std::sync::Arc;

use nsh_core::JsonValue;
use nsh_core::element::{Registry, TsAlias};
use nsh_core::prelude::*;
use tinto_app::services::storage::{
    KeyValueStore as Store, SecureKeyValueStore as SecureStore, StorageCapabilities, StorageError,
};

use crate::ts::{ContractRegistryExt as _, ServiceClass};

crate::contract_nsh!(tinto_app::services::storage::KeyValueStore as KeyValueStoreContract);
crate::contract_nsh!(
    tinto_app::services::storage::SecureKeyValueStore as SecureKeyValueStoreContract
);

/// The cryptographic protection tier used for values stored at rest, in TS.
pub const STORAGE_SECURITY_LEVEL: TsAlias = TsAlias {
    name: "StorageSecurityLevel",
    ts: "\"none\" | \"webBestEffort\" | \"passphrase\" | \"osKeystore\"",
    doc: "Cryptographic protection tier used by a key-value store: the JSON of Rust's `StorageSecurityLevel`.",
};

/// What a store keeps its values in, in TS.
pub const STORAGE_CAPABILITIES: TsAlias = TsAlias {
    name: "StorageCapabilities",
    ts: "{ persistent: boolean; secure: boolean; securityLevel: StorageSecurityLevel; hardwareBacked: boolean }",
    doc: "What a key-value store keeps its values in: the JSON of Rust's `StorageCapabilities`.",
};

/// The app's key-value store, for TSX: `services.getRequiredService(KeyValueStore)`, values by
/// bucket and key, as text (`await store.get(..)`, `await store.set(..)`) or JSON (`getJson`,
/// `setJson`), over whichever `dyn KeyValueStore` is registered.
#[class]
pub struct KeyValueStore {
    store: Arc<dyn Store>,
}

impl ServiceClass for KeyValueStore {
    type Service = dyn Store;

    fn wrap(store: Arc<dyn Store>) -> Self {
        Self { store }
    }
}

fn store(this: &Instance<KeyValueStore>) -> Arc<dyn Store> {
    this.with(|this| Arc::clone(&this.store))
}

#[class]
impl KeyValueStore {
    /// The contract this class is the token of (TS types only: `null` at run time).
    #[getter]
    #[ts("(): KeyValueStoreContract | null")]
    pub fn contract(&self) -> Option<bool> {
        None
    }

    /// What the store keeps its values in: `{ persistent, secure, securityLevel, hardwareBacked }`.
    #[getter]
    #[ts("(): StorageCapabilities")]
    pub fn capabilities(&self) -> JsonValue {
        crate::ts::json(&self.store.capabilities())
    }

    /// The text at `key` in `bucket`, `null` when there is none.
    pub async fn get(
        this: Instance<Self>,
        bucket: String,
        key: String,
    ) -> Result<Option<String>, String> {
        store(&this)
            .get(bucket.clone(), key.clone())
            .await
            .map_err(|error| error.to_string())?
            .map(|bytes| {
                String::from_utf8(bytes).map_err(|_| format!("{bucket}/{key} holds no text"))
            })
            .transpose()
    }

    /// Sets the text at `key` in `bucket`.
    pub async fn set(
        this: Instance<Self>,
        bucket: String,
        key: String,
        value: String,
    ) -> Result<(), String> {
        store(&this)
            .set(bucket, key, value.into_bytes())
            .await
            .map_err(|error| error.to_string())
    }

    /// The JSON value at `key` in `bucket`, `null` when there is none.
    pub async fn get_json(
        this: Instance<Self>,
        bucket: String,
        key: String,
    ) -> Result<JsonValue, String> {
        store(&this)
            .bucket(bucket)
            .try_get_json::<JsonValue>(&key)
            .await
            .map(|value| value.unwrap_or(JsonValue::Null))
            .map_err(|error| error.to_string())
    }

    /// Sets `key` in `bucket` to `value` as JSON.
    pub async fn set_json(
        this: Instance<Self>,
        bucket: String,
        key: String,
        value: JsonValue,
    ) -> Result<(), String> {
        store(&this)
            .bucket(bucket)
            .set_json(&key, &value)
            .await
            .map_err(|error| error.to_string())
    }

    /// Removes `key` from `bucket`; whether it was there.
    pub async fn remove(this: Instance<Self>, bucket: String, key: String) -> Result<bool, String> {
        store(&this)
            .remove(bucket, key)
            .await
            .map_err(|error| error.to_string())
    }

    /// The keys of `bucket`, sorted.
    pub async fn keys(this: Instance<Self>, bucket: String) -> Result<Vec<String>, String> {
        store(&this)
            .keys(bucket)
            .await
            .map_err(|error| error.to_string())
    }

    /// Removes every value of `bucket`.
    pub async fn clear(this: Instance<Self>, bucket: String) -> Result<(), String> {
        store(&this)
            .clear(bucket)
            .await
            .map_err(|error| error.to_string())
    }
}

/// The app's dedicated encrypted key-value store, for TSX:
/// `services.getRequiredService(SecureKeyValueStore)`, values by bucket and key, as text
/// (`await store.get(..)`, `await store.set(..)`) or JSON (`getJson`, `setJson`), over whichever
/// `dyn SecureKeyValueStore` is registered.
#[class]
pub struct SecureKeyValueStore {
    store: Arc<dyn SecureStore>,
}

impl ServiceClass for SecureKeyValueStore {
    type Service = dyn SecureStore;

    fn wrap(store: Arc<dyn SecureStore>) -> Self {
        Self { store }
    }
}

fn secure_store(this: &Instance<SecureKeyValueStore>) -> Arc<dyn SecureStore> {
    this.with(|this| Arc::clone(&this.store))
}

#[class]
impl SecureKeyValueStore {
    /// The contract this class is the token of (TS types only: `null` at run time).
    #[getter]
    #[ts("(): SecureKeyValueStoreContract | null")]
    pub fn contract(&self) -> Option<bool> {
        None
    }

    /// What the secure store keeps its values in: `{ persistent, secure, securityLevel, hardwareBacked }`.
    #[getter]
    #[ts("(): StorageCapabilities")]
    pub fn capabilities(&self) -> JsonValue {
        crate::ts::json(&self.store.capabilities())
    }

    /// The text at `key` in `bucket`, `null` when there is none.
    pub async fn get(
        this: Instance<Self>,
        bucket: String,
        key: String,
    ) -> Result<Option<String>, String> {
        secure_store(&this)
            .get(bucket.clone(), key.clone())
            .await
            .map_err(|error| error.to_string())?
            .map(|bytes| {
                String::from_utf8(bytes).map_err(|_| format!("{bucket}/{key} holds no text"))
            })
            .transpose()
    }

    /// Sets the text at `key` in `bucket`.
    pub async fn set(
        this: Instance<Self>,
        bucket: String,
        key: String,
        value: String,
    ) -> Result<(), String> {
        secure_store(&this)
            .set(bucket, key, value.into_bytes())
            .await
            .map_err(|error| error.to_string())
    }

    /// The JSON value at `key` in `bucket`, `null` when there is none.
    pub async fn get_json(
        this: Instance<Self>,
        bucket: String,
        key: String,
    ) -> Result<JsonValue, String> {
        secure_store(&this)
            .bucket(bucket)
            .try_get_json::<JsonValue>(&key)
            .await
            .map(|value| value.unwrap_or(JsonValue::Null))
            .map_err(|error| error.to_string())
    }

    /// Sets `key` in `bucket` to `value` as JSON.
    pub async fn set_json(
        this: Instance<Self>,
        bucket: String,
        key: String,
        value: JsonValue,
    ) -> Result<(), String> {
        secure_store(&this)
            .bucket(bucket)
            .set_json(&key, &value)
            .await
            .map_err(|error| error.to_string())
    }

    /// Removes `key` from `bucket`; whether it was there.
    pub async fn remove(this: Instance<Self>, bucket: String, key: String) -> Result<bool, String> {
        secure_store(&this)
            .remove(bucket, key)
            .await
            .map_err(|error| error.to_string())
    }

    /// The keys of `bucket`, sorted.
    pub async fn keys(this: Instance<Self>, bucket: String) -> Result<Vec<String>, String> {
        secure_store(&this)
            .keys(bucket)
            .await
            .map_err(|error| error.to_string())
    }

    /// Removes every value of `bucket`.
    pub async fn clear(this: Instance<Self>, bucket: String) -> Result<(), String> {
        secure_store(&this)
            .clear(bucket)
            .await
            .map_err(|error| error.to_string())
    }
}

/// Registers the shared `KeyValueStore` and `SecureKeyValueStore` TS classes, contracts, and
/// capability aliases idempotently. Safe to call from multiple storage service crates.
pub fn register_storage_contracts(registry: &mut Registry) {
    registry
        .ts_alias(STORAGE_SECURITY_LEVEL)
        .ts_alias(STORAGE_CAPABILITIES)
        .contract_class::<KeyValueStoreContract, KeyValueStore>()
        .contract_class::<SecureKeyValueStoreContract, SecureKeyValueStore>();
}
