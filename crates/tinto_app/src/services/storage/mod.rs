//! Key-value storage: values as bytes under a key in a named bucket, kept by a
//! [`KeyValueStore`] or encrypted [`SecureKeyValueStore`] implementation, with JSON helpers
//! ([`StorageBucket`], from `store.bucket(name)` on `dyn KeyValueStore` or
//! `dyn SecureKeyValueStore`).
//!
//! Tinto's implementations include `tinto_services_storage`'s `add_default_key_value_store()`
//! (NSH's device storage, persistent), `add_in_memory_key_value_store()` and
//! `add_in_memory_secure_key_value_store()` (for the app's life), and
//! `tinto_services_storage_sqlite`'s SQLite-backed standard and encrypted stores. An app may
//! register its own `dyn KeyValueStore` or `dyn SecureKeyValueStore`, in Rust or in TS.

mod bucket;
mod error;

use serde::{Deserialize, Serialize};

pub use bucket::StorageBucket;
pub use error::{Result, StorageError};

/// The cryptographic protection tier used for values stored at rest.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StorageSecurityLevel {
    /// Plaintext storage (no cryptographic protection).
    #[default]
    None,
    /// Browser best-effort encryption (WebCrypto non-extractable AES-256-GCM key in IndexedDB).
    /// NOT XSS-proof and NOT protected against offline local disk inspection without OS FDE.
    WebBestEffort,
    /// Encrypted with a caller/user-supplied passphrase or external key provider (key never
    /// stored locally).
    Passphrase,
    /// Encrypted with a random key managed by the native OS keychain / keystore / DPAPI.
    OsKeystore,
}

/// What a store keeps its values in.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageCapabilities {
    /// Values outlive the process.
    pub persistent: bool,
    /// Values are encrypted at rest (a keychain, a keystore, or AEAD-encrypted store).
    pub secure: bool,
    /// The cryptographic protection tier used for values at rest.
    #[serde(default)]
    pub security_level: StorageSecurityLevel,
    /// Whether key management or encryption is backed by platform security hardware.
    #[serde(default)]
    pub hardware_backed: bool,
}

/// A key-value store: values are bytes, under a key in a named bucket, read and written from any
/// thread.
#[tinto_app_macros::contract(ts = "KeyValueStoreContract")]
pub trait KeyValueStore {
    /// What the store keeps its values in.
    #[constant(ts = "StorageCapabilities")]
    fn capabilities(&self) -> StorageCapabilities;

    /// The value at `key` in `bucket`, if there is one.
    #[ts("(bucket: string, key: string): number[] | Uint8Array | null")]
    async fn get(&self, bucket: String, key: String) -> Result<Option<Vec<u8>>, StorageError>;

    /// Sets the value at `key` in `bucket`.
    #[ts("(bucket: string, key: string, value: number[])")]
    async fn set(&self, bucket: String, key: String, value: Vec<u8>) -> Result<(), StorageError>;

    /// Removes the value at `key` in `bucket`; whether there was one.
    async fn remove(&self, bucket: String, key: String) -> Result<bool, StorageError>;

    /// The keys in `bucket`, sorted.
    async fn keys(&self, bucket: String) -> Result<Vec<String>, StorageError>;

    /// Removes every value in `bucket`.
    async fn clear(&self, bucket: String) -> Result<(), StorageError>;
}

impl dyn KeyValueStore {
    /// The bucket `name`, for JSON values.
    pub fn bucket(&self, name: impl Into<String>) -> StorageBucket<'_> {
        StorageBucket::new(self, name.into())
    }
}

/// A dedicated encrypted key-value store for sensitive values (credentials, tokens, secrets),
/// registered independently of [`KeyValueStore`] so an app can use both side by side.
#[tinto_app_macros::contract(ts = "SecureKeyValueStoreContract")]
pub trait SecureKeyValueStore {
    /// What the store keeps its values in, including its [`StorageSecurityLevel`].
    #[constant(ts = "StorageCapabilities")]
    fn capabilities(&self) -> StorageCapabilities;

    /// The value at `key` in `bucket`, if there is one.
    #[ts("(bucket: string, key: string): number[] | Uint8Array | null")]
    async fn get(&self, bucket: String, key: String) -> Result<Option<Vec<u8>>, StorageError>;

    /// Sets the value at `key` in `bucket`.
    #[ts("(bucket: string, key: string, value: number[])")]
    async fn set(&self, bucket: String, key: String, value: Vec<u8>) -> Result<(), StorageError>;

    /// Removes the value at `key` in `bucket`; whether there was one.
    async fn remove(&self, bucket: String, key: String) -> Result<bool, StorageError>;

    /// The keys in `bucket`, sorted.
    async fn keys(&self, bucket: String) -> Result<Vec<String>, StorageError>;

    /// Removes every value in `bucket`.
    async fn clear(&self, bucket: String) -> Result<(), StorageError>;
}

impl dyn SecureKeyValueStore {
    /// The bucket `name`, for JSON values.
    pub fn bucket(&self, name: impl Into<String>) -> StorageBucket<'_> {
        StorageBucket::new_secure(self, name.into())
    }
}
