//! Web (`cfg(target_arch = "wasm32")`) IndexedDB-backed [`KeyValueStore`].
//!
//! Uses an IndexedDB object store `kv_entries` keyed by composite key `[bucket, key]` with
//! `Uint8Array` values, and scans `IDBKeyRange::bound([bucket, ""], [bucket, []], false, true)`
//! so `keys(bucket)` returns lexicographically sorted keys identical to native SQLite.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use futures::FutureExt as _;
use futures::channel::oneshot;
use futures::future::{BoxFuture, LocalBoxFuture};
use js_sys::{Array, Uint8Array};
use tinto_app::di::{
    AsyncInitializable, StartupInitializable, StartupInitializationContext,
    StartupInitializationResult, StartupInitializationState, StartupServiceType,
};
use tinto_app::services::storage::{
    KeyValueStore, Result, StorageCapabilities, StorageError, StorageSecurityLevel,
};
use tinto_app_nsh::EngineRunner;
use tinto_sqlite_engine::validate_database_name;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;
use web_sys::{
    Event, IdbCursorWithValue, IdbDatabase, IdbFactory, IdbKeyRange, IdbObjectStore,
    IdbOpenDbRequest, IdbRequest, IdbTransactionMode, IdbVersionChangeEvent,
};

use crate::options::SQLiteKeyValueOptions;

const KV_STORE_NAME: &str = "kv_entries";
const KV_DB_VERSION: u32 = 1;

type MemoryBuckets = HashMap<String, BTreeMap<String, Vec<u8>>>;

thread_local! {
    static OPEN_KV_DBS: RefCell<HashMap<String, IdbDatabase>> = RefCell::new(HashMap::new());
}

/// IndexedDB-backed [`KeyValueStore`] on Web (`wasm32`) targets.
pub struct SQLiteKeyValueStore {
    options: SQLiteKeyValueOptions,
    memory: Option<Arc<Mutex<MemoryBuckets>>>,
}

impl SQLiteKeyValueStore {
    pub(crate) fn new(options: SQLiteKeyValueOptions, _runner: Option<EngineRunner>) -> Self {
        let memory = options
            .in_memory
            .then(|| Arc::new(Mutex::new(HashMap::new())));
        Self { options, memory }
    }

    /// Opens a standalone Web [`SQLiteKeyValueStore`] immediately with `options`.
    pub async fn open(options: SQLiteKeyValueOptions) -> Result<Self> {
        let store = Self::new(options, None);
        store.ensure_open().await?;
        Ok(store)
    }

    pub(crate) async fn ensure_open(&self) -> Result<()> {
        if self.memory.is_some() {
            return Ok(());
        }
        let db_name = validate_database_name(self.options.resolved_db_name())
            .map_err(|error| StorageError::Backend(format!("invalid IndexedDB name: {error}")))?;
        spawn_web(async move {
            let _ = open_idb(&db_name, KV_DB_VERSION, &[KV_STORE_NAME]).await?;
            Ok(())
        })
        .await
    }

    fn validated_db_name(&self) -> Result<String> {
        validate_database_name(self.options.resolved_db_name())
            .map_err(|error| StorageError::Backend(format!("invalid IndexedDB name: {error}")))
    }
}

impl KeyValueStore for SQLiteKeyValueStore {
    fn capabilities(&self) -> StorageCapabilities {
        StorageCapabilities {
            persistent: !self.options.in_memory,
            secure: false,
            security_level: StorageSecurityLevel::None,
            hardware_backed: false,
        }
    }

    fn get(&self, bucket: String, key: String) -> BoxFuture<'_, Result<Option<Vec<u8>>>> {
        if let Some(memory) = &self.memory {
            let memory = Arc::clone(memory);
            return async move {
                let guard = memory.lock().map_err(|_| StorageError::Poisoned)?;
                Ok(guard
                    .get(&bucket)
                    .and_then(|entries| entries.get(&key))
                    .cloned())
            }
            .boxed();
        }

        let db_name = match self.validated_db_name() {
            Ok(name) => name,
            Err(error) => return futures::future::ready(Err(error)).boxed(),
        };

        spawn_web(async move {
            let db = open_idb(&db_name, KV_DB_VERSION, &[KV_STORE_NAME]).await?;
            let tx = db
                .transaction_with_str_and_mode(KV_STORE_NAME, IdbTransactionMode::Readonly)
                .map_err(js_err)?;
            let store = tx.object_store(KV_STORE_NAME).map_err(js_err)?;
            let composite = composite_key(&bucket, &key);
            let req = store.get(&composite).map_err(js_err)?;
            let value = await_idb_request(&req).await?;
            if value.is_undefined() || value.is_null() {
                return Ok(None);
            }
            let array = value
                .dyn_into::<Uint8Array>()
                .map_err(|_| StorageError::Backend("IndexedDB value is not a Uint8Array".into()))?;
            Ok(Some(array.to_vec()))
        })
    }

    fn set(&self, bucket: String, key: String, value: Vec<u8>) -> BoxFuture<'_, Result<()>> {
        if let Some(memory) = &self.memory {
            let memory = Arc::clone(memory);
            return async move {
                let mut guard = memory.lock().map_err(|_| StorageError::Poisoned)?;
                guard.entry(bucket).or_default().insert(key, value);
                Ok(())
            }
            .boxed();
        }

        let db_name = match self.validated_db_name() {
            Ok(name) => name,
            Err(error) => return futures::future::ready(Err(error)).boxed(),
        };

        spawn_web(async move {
            let db = open_idb(&db_name, KV_DB_VERSION, &[KV_STORE_NAME]).await?;
            let tx = db
                .transaction_with_str_and_mode(KV_STORE_NAME, IdbTransactionMode::Readwrite)
                .map_err(js_err)?;
            let store = tx.object_store(KV_STORE_NAME).map_err(js_err)?;
            let composite = composite_key(&bucket, &key);
            let bytes = Uint8Array::from(value.as_slice());
            let req = store
                .put_with_key(bytes.as_ref(), &composite)
                .map_err(js_err)?;
            let _ = await_idb_request(&req).await?;
            Ok(())
        })
    }

    fn remove(&self, bucket: String, key: String) -> BoxFuture<'_, Result<bool>> {
        if let Some(memory) = &self.memory {
            let memory = Arc::clone(memory);
            return async move {
                let mut guard = memory.lock().map_err(|_| StorageError::Poisoned)?;
                Ok(guard
                    .get_mut(&bucket)
                    .is_some_and(|entries| entries.remove(&key).is_some()))
            }
            .boxed();
        }

        let db_name = match self.validated_db_name() {
            Ok(name) => name,
            Err(error) => return futures::future::ready(Err(error)).boxed(),
        };

        spawn_web(async move {
            let db = open_idb(&db_name, KV_DB_VERSION, &[KV_STORE_NAME]).await?;
            let tx = db
                .transaction_with_str_and_mode(KV_STORE_NAME, IdbTransactionMode::Readwrite)
                .map_err(js_err)?;
            let store = tx.object_store(KV_STORE_NAME).map_err(js_err)?;
            let composite = composite_key(&bucket, &key);
            let existing = await_idb_request(&store.get(&composite).map_err(js_err)?).await?;
            let existed = !existing.is_undefined() && !existing.is_null();
            if existed {
                let del_req = store.delete(&composite).map_err(js_err)?;
                let _ = await_idb_request(&del_req).await?;
            }
            Ok(existed)
        })
    }

    fn keys(&self, bucket: String) -> BoxFuture<'_, Result<Vec<String>>> {
        if let Some(memory) = &self.memory {
            let memory = Arc::clone(memory);
            return async move {
                let guard = memory.lock().map_err(|_| StorageError::Poisoned)?;
                Ok(guard
                    .get(&bucket)
                    .map(|entries| entries.keys().cloned().collect())
                    .unwrap_or_default())
            }
            .boxed();
        }

        let db_name = match self.validated_db_name() {
            Ok(name) => name,
            Err(error) => return futures::future::ready(Err(error)).boxed(),
        };

        spawn_web(async move {
            let db = open_idb(&db_name, KV_DB_VERSION, &[KV_STORE_NAME]).await?;
            let tx = db
                .transaction_with_str_and_mode(KV_STORE_NAME, IdbTransactionMode::Readonly)
                .map_err(js_err)?;
            let store = tx.object_store(KV_STORE_NAME).map_err(js_err)?;
            let range = bucket_key_range(&bucket)?;
            let mut keys = collect_keys_in_range(&store, &range).await?;
            keys.sort();
            Ok(keys)
        })
    }

    fn clear(&self, bucket: String) -> BoxFuture<'_, Result<()>> {
        if let Some(memory) = &self.memory {
            let memory = Arc::clone(memory);
            return async move {
                let mut guard = memory.lock().map_err(|_| StorageError::Poisoned)?;
                guard.remove(&bucket);
                Ok(())
            }
            .boxed();
        }

        let db_name = match self.validated_db_name() {
            Ok(name) => name,
            Err(error) => return futures::future::ready(Err(error)).boxed(),
        };

        spawn_web(async move {
            let db = open_idb(&db_name, KV_DB_VERSION, &[KV_STORE_NAME]).await?;
            let tx = db
                .transaction_with_str_and_mode(KV_STORE_NAME, IdbTransactionMode::Readwrite)
                .map_err(js_err)?;
            let store = tx.object_store(KV_STORE_NAME).map_err(js_err)?;
            let range = bucket_key_range(&bucket)?;
            let req = store.delete(range.as_ref()).map_err(js_err)?;
            let _ = await_idb_request(&req).await?;
            Ok(())
        })
    }
}

/// Startup initializer for Web [`SQLiteKeyValueStore`], keyed by `dyn KeyValueStore`.
pub(crate) struct SQLiteKeyValueStartup {
    store: Arc<SQLiteKeyValueStore>,
    initialization: StartupInitializationState,
}

impl SQLiteKeyValueStartup {
    pub(crate) fn new(store: Arc<SQLiteKeyValueStore>) -> Self {
        Self {
            store,
            initialization: StartupInitializationState::default(),
        }
    }
}

impl AsyncInitializable for SQLiteKeyValueStartup {
    fn is_initialized(&self) -> bool {
        self.initialization.is_initialized()
    }

    fn initialize(
        &self,
        _context: StartupInitializationContext,
    ) -> LocalBoxFuture<'static, StartupInitializationResult> {
        let store = Arc::clone(&self.store);
        let initialization = self.initialization.clone();
        async move {
            store
                .ensure_open()
                .await
                .map_err(|error| error.to_string())?;
            initialization.mark_initialized();
            Ok(())
        }
        .boxed_local()
    }
}

impl StartupInitializable for SQLiteKeyValueStartup {
    fn startup_service_type(&self) -> Option<StartupServiceType> {
        Some(StartupServiceType::of::<dyn KeyValueStore>())
    }
}

/// Runs a `!Send` browser future on the single-threaded wasm executor and bridges its `Send`
/// result back through a `Send` `BoxFuture` with zero `unsafe`.
pub(crate) fn spawn_web<T, F>(future: F) -> BoxFuture<'static, Result<T>>
where
    T: Send + 'static,
    F: std::future::Future<Output = Result<T>> + 'static,
{
    let (tx, rx) = oneshot::channel();
    wasm_bindgen_futures::spawn_local(async move {
        let _ = tx.send(future.await);
    });
    async move {
        rx.await.unwrap_or_else(|_| {
            Err(StorageError::Backend(
                "browser storage task cancelled before completion".into(),
            ))
        })
    }
    .boxed()
}

pub(crate) fn js_err(value: JsValue) -> StorageError {
    StorageError::Backend(format!("{value:?}"))
}

pub(crate) fn composite_key(bucket: &str, key: &str) -> JsValue {
    Array::of2(&JsValue::from_str(bucket), &JsValue::from_str(key)).into()
}

pub(crate) fn bucket_key_range(bucket: &str) -> Result<IdbKeyRange> {
    let lower: JsValue = Array::of2(&JsValue::from_str(bucket), &JsValue::from_str("")).into();
    // In W3C IndexedDB key ordering, Array > String for every possible string key.
    let upper: JsValue = Array::of2(&JsValue::from_str(bucket), &Array::new().into()).into();
    IdbKeyRange::bound_with_lower_open_and_upper_open(&lower, &upper, false, true).map_err(js_err)
}

pub(crate) fn indexed_db_factory() -> Result<IdbFactory> {
    let window = web_sys::window().ok_or_else(|| {
        StorageError::Backend("browser Window is unavailable for IndexedDB".into())
    })?;
    window
        .indexed_db()
        .map_err(js_err)?
        .ok_or_else(|| StorageError::Backend("browser IndexedDB is unavailable".into()))
}

pub(crate) async fn open_idb(db_name: &str, version: u32, stores: &[&str]) -> Result<IdbDatabase> {
    if let Some(existing) = OPEN_KV_DBS.with(|cache| cache.borrow().get(db_name).cloned()) {
        return Ok(existing);
    }

    let factory = indexed_db_factory()?;
    let request: IdbOpenDbRequest = factory.open_with_u32(db_name, version).map_err(js_err)?;

    let store_names: Vec<String> = stores.iter().map(|name| (*name).to_owned()).collect();
    let on_upgrade = Closure::once(move |event: IdbVersionChangeEvent| {
        if let Some(target) = event.target()
            && let Ok(req) = target.dyn_into::<IdbOpenDbRequest>()
            && let Ok(result) = req.result()
            && let Ok(db) = result.dyn_into::<IdbDatabase>()
        {
            let existing_names = db.object_store_names();
            for name in &store_names {
                if !existing_names.contains(name) {
                    let _ = db.create_object_store(name);
                }
            }
        }
    });
    request.set_onupgradeneeded(Some(on_upgrade.as_ref().unchecked_ref()));

    let result = await_idb_request(request.as_ref()).await;
    request.set_onupgradeneeded(None);
    drop(on_upgrade);

    let db = result?.dyn_into::<IdbDatabase>().map_err(|_| {
        StorageError::Backend("IndexedDB open did not return an IDBDatabase".into())
    })?;
    OPEN_KV_DBS.with(|cache| {
        cache.borrow_mut().insert(db_name.to_owned(), db.clone());
    });
    Ok(db)
}

pub(crate) async fn await_idb_request(request: &IdbRequest) -> Result<JsValue> {
    let (tx, rx) = oneshot::channel::<Result<JsValue>>();
    let tx = RcCell::new(tx);

    let tx_ok = tx.clone();
    let req_ok = request.clone();
    let on_success = Closure::once(move |_event: Event| {
        let outcome = req_ok.result().map_err(js_err);
        tx_ok.send(outcome);
    });

    let tx_err = tx.clone();
    let req_err = request.clone();
    let on_error = Closure::once(move |_event: Event| {
        let message = req_err
            .error()
            .ok()
            .flatten()
            .map(|dom| dom.message())
            .unwrap_or_else(|| "IndexedDB request failed".to_owned());
        tx_err.send(Err(StorageError::Backend(message)));
    });

    request.set_onsuccess(Some(on_success.as_ref().unchecked_ref()));
    request.set_onerror(Some(on_error.as_ref().unchecked_ref()));

    let outcome = rx.await.unwrap_or_else(|_| {
        Err(StorageError::Backend(
            "IndexedDB request channel closed unexpectedly".into(),
        ))
    });

    request.set_onsuccess(None);
    request.set_onerror(None);
    drop(on_success);
    drop(on_error);

    outcome
}

async fn collect_keys_in_range(store: &IdbObjectStore, range: &IdbKeyRange) -> Result<Vec<String>> {
    let request = store
        .open_cursor_with_range(range.as_ref())
        .map_err(js_err)?;
    let mut keys = Vec::new();
    loop {
        let cursor_val = await_idb_request(&request).await?;
        if cursor_val.is_null() || cursor_val.is_undefined() {
            break;
        }
        let cursor = cursor_val
            .dyn_into::<IdbCursorWithValue>()
            .map_err(|_| StorageError::Backend("IndexedDB cursor has unexpected type".into()))?;
        let key_val = cursor.key().map_err(js_err)?;
        let key_pair = Array::from(&key_val);
        if let Some(entry_key) = key_pair.get(1).as_string() {
            keys.push(entry_key);
        }
        cursor.continue_().map_err(js_err)?;
    }
    Ok(keys)
}

#[derive(Clone)]
struct RcCell<T>(std::rc::Rc<RefCell<Option<oneshot::Sender<T>>>>);

impl<T> RcCell<T> {
    fn new(sender: oneshot::Sender<T>) -> Self {
        Self(std::rc::Rc::new(RefCell::new(Some(sender))))
    }

    fn send(&self, value: T) {
        if let Some(sender) = self.0.borrow_mut().take() {
            let _ = sender.send(value);
        }
    }
}
