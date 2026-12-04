//! Native unit and integration tests for [`SQLiteKeyValueStore`].

#![cfg(not(target_arch = "wasm32"))]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use futures::executor::block_on;
use serde::{Deserialize, Serialize};
use tinto_app::services::storage::{
    KeyValueStore, StorageCapabilities, StorageError, StorageSecurityLevel,
};
use tinto_services_storage_sqlite::{CheckpointMode, SQLiteKeyValueOptions, SQLiteKeyValueStore};

fn temp_db_path(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let seq = NEXT.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let pid = std::process::id();
    std::env::temp_dir()
        .join(format!("tinto-sqlite-kv-test-{label}-{pid}-{nanos}-{seq}"))
        .join("kv.sqlite")
}

fn cleanup_db(path: &Path) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::remove_dir_all(parent);
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct UserPrefs {
    theme: String,
    zoom: u32,
}

#[test]
fn crud_buckets_sorted_keys_and_json_helpers() {
    let path = temp_db_path("crud");
    let mut options = SQLiteKeyValueOptions::default();
    options.path(&path);
    let store = block_on(SQLiteKeyValueStore::open(options)).unwrap();

    assert_eq!(
        store.capabilities(),
        StorageCapabilities {
            persistent: true,
            secure: false,
            security_level: StorageSecurityLevel::None,
            hardware_backed: false,
        }
    );

    // Empty reads & removals.
    assert_eq!(
        block_on(store.get("prefs".into(), "missing".into())).unwrap(),
        None
    );
    assert!(!block_on(store.remove("prefs".into(), "missing".into())).unwrap());
    assert!(block_on(store.keys("prefs".into())).unwrap().is_empty());

    // Insert out of sorted order and across buckets.
    block_on(store.set("prefs".into(), "zebra".into(), b"z".to_vec())).unwrap();
    block_on(store.set("prefs".into(), "alpha".into(), b"a".to_vec())).unwrap();
    block_on(store.set("prefs".into(), "middle".into(), vec![0, 1, 2, 255])).unwrap();
    block_on(store.set("other".into(), "alpha".into(), b"other-a".to_vec())).unwrap();

    assert_eq!(
        block_on(store.keys("prefs".into())).unwrap(),
        vec!["alpha", "middle", "zebra"]
    );
    assert_eq!(
        block_on(store.get("prefs".into(), "middle".into())).unwrap(),
        Some(vec![0, 1, 2, 255])
    );

    // Overwrite existing key.
    block_on(store.set("prefs".into(), "alpha".into(), b"a2".to_vec())).unwrap();
    assert_eq!(
        block_on(store.get("prefs".into(), "alpha".into())).unwrap(),
        Some(b"a2".to_vec())
    );

    // Bucket JSON helpers through `dyn KeyValueStore`.
    let dyn_store: &dyn KeyValueStore = &store;
    let bucket = dyn_store.bucket("json");
    let prefs = UserPrefs {
        theme: "dark".into(),
        zoom: 125,
    };
    block_on(bucket.set_json("user", &prefs)).unwrap();
    assert_eq!(
        block_on(bucket.get_json::<UserPrefs>("user")).unwrap(),
        prefs
    );
    assert_eq!(
        block_on(bucket.try_get_json::<UserPrefs>("missing")).unwrap(),
        None
    );

    // Remove & clear isolate buckets.
    assert!(block_on(store.remove("prefs".into(), "middle".into())).unwrap());
    assert!(!block_on(store.remove("prefs".into(), "middle".into())).unwrap());
    assert_eq!(
        block_on(store.keys("prefs".into())).unwrap(),
        vec!["alpha", "zebra"]
    );

    block_on(store.clear("prefs".into())).unwrap();
    assert!(block_on(store.keys("prefs".into())).unwrap().is_empty());
    assert_eq!(
        block_on(store.get("other".into(), "alpha".into())).unwrap(),
        Some(b"other-a".to_vec())
    );

    block_on(store.shutdown()).unwrap();
    cleanup_db(&path);
}

#[test]
fn persists_across_shutdown_and_reopen_with_checkpoint_and_vacuum() {
    let path = temp_db_path("persist");
    {
        let mut options = SQLiteKeyValueOptions::default();
        options.path(&path);
        let store = block_on(SQLiteKeyValueStore::open(options)).unwrap();
        block_on(store.set("settings".into(), "lang".into(), b"en-US".to_vec())).unwrap();
        block_on(store.set("settings".into(), "font".into(), b"Inter".to_vec())).unwrap();
        let cp = block_on(store.checkpoint(CheckpointMode::Truncate)).unwrap();
        assert_eq!(cp.busy, 0);
        block_on(store.vacuum()).unwrap();
        block_on(store.shutdown()).unwrap();
    }

    let mut options = SQLiteKeyValueOptions::default();
    options.path(&path);
    let reopened = block_on(SQLiteKeyValueStore::open(options)).unwrap();
    assert_eq!(
        block_on(reopened.keys("settings".into())).unwrap(),
        vec!["font", "lang"]
    );
    assert_eq!(
        block_on(reopened.get("settings".into(), "lang".into())).unwrap(),
        Some(b"en-US".to_vec())
    );
    block_on(reopened.shutdown()).unwrap();
    cleanup_db(&path);
}

#[test]
fn handles_concurrent_multithreaded_reads_and_writes() {
    let path = temp_db_path("concurrent");
    let mut options = SQLiteKeyValueOptions::default();
    options.path(&path);
    let store = Arc::new(block_on(SQLiteKeyValueStore::open(options)).unwrap());

    let threads = 8usize;
    let per_thread = 40usize;
    let mut handles = Vec::with_capacity(threads);
    for t in 0..threads {
        let store = Arc::clone(&store);
        handles.push(thread::spawn(move || {
            for i in 0..per_thread {
                let key = format!("t{t:02}-k{i:03}");
                let val = format!("v{t}-{i}").into_bytes();
                block_on(store.set("bench".into(), key.clone(), val.clone())).unwrap();
                let got = block_on(store.get("bench".into(), key)).unwrap();
                assert_eq!(got, Some(val));
            }
        }));
    }

    for handle in handles {
        handle.join().unwrap();
    }

    let keys = block_on(store.keys("bench".into())).unwrap();
    assert_eq!(keys.len(), threads * per_thread);
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);

    block_on(store.shutdown()).unwrap();
    cleanup_db(&path);
}

#[test]
fn in_memory_mode_reports_non_persistent_capabilities() {
    let mut options = SQLiteKeyValueOptions::default();
    options.in_memory(true);
    let store = block_on(SQLiteKeyValueStore::open(options)).unwrap();

    assert_eq!(
        store.capabilities(),
        StorageCapabilities {
            persistent: false,
            secure: false,
            security_level: StorageSecurityLevel::None,
            hardware_backed: false,
        }
    );
    block_on(store.set("b".into(), "k".into(), b"v".to_vec())).unwrap();
    assert_eq!(
        block_on(store.get("b".into(), "k".into())).unwrap(),
        Some(b"v".to_vec())
    );
    block_on(store.shutdown()).unwrap();
}

#[test]
fn rejects_invalid_or_reserved_file_names() {
    for bad_name in ["../escape.sqlite", "CON.sqlite", "sub/file.sqlite", ""] {
        let mut options = SQLiteKeyValueOptions::default();
        options.file_name(bad_name);
        let result = block_on(SQLiteKeyValueStore::open(options));
        assert!(
            matches!(result, Err(StorageError::Backend(_))),
            "expected backend validation error for {bad_name:?}"
        );
    }
}
