//! The stores in memory.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use futures::FutureExt as _;
use futures::future::BoxFuture;
use tinto_app::services::storage::{
    KeyValueStore, Result, SecureKeyValueStore, StorageCapabilities, StorageError,
    StorageSecurityLevel,
};

type Buckets = HashMap<String, BTreeMap<String, Vec<u8>>>;

/// A [`KeyValueStore`] in memory: values live as long as the store (clones share them), and
/// every call answers at once. `add_in_memory_key_value_store()` registers one.
#[derive(Clone, Debug, Default)]
pub struct InMemoryKeyValueStore {
    buckets: Arc<Mutex<Buckets>>,
}

impl InMemoryKeyValueStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn with<R: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Buckets) -> R,
    ) -> BoxFuture<'_, Result<R>> {
        let answer = self
            .buckets
            .lock()
            .map(|mut buckets| f(&mut buckets))
            .map_err(|_| StorageError::Poisoned);
        futures::future::ready(answer).boxed()
    }
}

impl KeyValueStore for InMemoryKeyValueStore {
    fn capabilities(&self) -> StorageCapabilities {
        StorageCapabilities::default()
    }

    fn get(&self, bucket: String, key: String) -> BoxFuture<'_, Result<Option<Vec<u8>>>> {
        self.with(move |buckets| {
            buckets
                .get(&bucket)
                .and_then(|values| values.get(&key))
                .cloned()
        })
    }

    fn set(&self, bucket: String, key: String, value: Vec<u8>) -> BoxFuture<'_, Result<()>> {
        self.with(move |buckets| {
            buckets.entry(bucket).or_default().insert(key, value);
        })
    }

    fn remove(&self, bucket: String, key: String) -> BoxFuture<'_, Result<bool>> {
        self.with(move |buckets| {
            buckets
                .get_mut(&bucket)
                .is_some_and(|values| values.remove(&key).is_some())
        })
    }

    fn keys(&self, bucket: String) -> BoxFuture<'_, Result<Vec<String>>> {
        self.with(move |buckets| {
            buckets
                .get(&bucket)
                .map(|values| values.keys().cloned().collect())
                .unwrap_or_default()
        })
    }

    fn clear(&self, bucket: String) -> BoxFuture<'_, Result<()>> {
        self.with(move |buckets| {
            buckets.remove(&bucket);
        })
    }
}

/// A [`SecureKeyValueStore`] in memory for tests and previews: values live as long as the store
/// (clones share them), nothing persists, and values are not encrypted at rest
/// (`security_level: StorageSecurityLevel::None`, `hardware_backed: false`).
/// `add_in_memory_secure_key_value_store()` registers one.
#[derive(Clone, Debug, Default)]
pub struct InMemorySecureKeyValueStore {
    buckets: Arc<Mutex<Buckets>>,
}

impl InMemorySecureKeyValueStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn with<R: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Buckets) -> R,
    ) -> BoxFuture<'_, Result<R>> {
        let answer = self
            .buckets
            .lock()
            .map(|mut buckets| f(&mut buckets))
            .map_err(|_| StorageError::Poisoned);
        futures::future::ready(answer).boxed()
    }
}

impl SecureKeyValueStore for InMemorySecureKeyValueStore {
    fn capabilities(&self) -> StorageCapabilities {
        StorageCapabilities {
            persistent: false,
            secure: true,
            security_level: StorageSecurityLevel::None,
            hardware_backed: false,
        }
    }

    fn get(&self, bucket: String, key: String) -> BoxFuture<'_, Result<Option<Vec<u8>>>> {
        self.with(move |buckets| {
            buckets
                .get(&bucket)
                .and_then(|values| values.get(&key))
                .cloned()
        })
    }

    fn set(&self, bucket: String, key: String, value: Vec<u8>) -> BoxFuture<'_, Result<()>> {
        self.with(move |buckets| {
            buckets.entry(bucket).or_default().insert(key, value);
        })
    }

    fn remove(&self, bucket: String, key: String) -> BoxFuture<'_, Result<bool>> {
        self.with(move |buckets| {
            buckets
                .get_mut(&bucket)
                .is_some_and(|values| values.remove(&key).is_some())
        })
    }

    fn keys(&self, bucket: String) -> BoxFuture<'_, Result<Vec<String>>> {
        self.with(move |buckets| {
            buckets
                .get(&bucket)
                .map(|values| values.keys().cloned().collect())
                .unwrap_or_default()
        })
    }

    fn clear(&self, bucket: String) -> BoxFuture<'_, Result<()>> {
        self.with(move |buckets| {
            buckets.remove(&bucket);
        })
    }
}
