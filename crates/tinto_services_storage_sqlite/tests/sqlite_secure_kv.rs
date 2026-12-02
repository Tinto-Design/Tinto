//! Native unit and integration tests for [`SQLiteSecureKeyValueStore`]:
//! - CRUD, buckets, sorted keys, persistence across reopen, concurrent access
//! - Raw `.sqlite` disk byte inspection proving zero plaintext key/value/bucket leakage
//! - Tamper detection (flipped ciphertext, swapped rows / AAD mismatch) -> `DecryptionFailed`
//! - Wrong key / wrong passphrase fails closed -> `DecryptionFailed`
//! - Unavailable keystore fails closed -> `KeystoreUnavailable`

#![cfg(not(target_arch = "wasm32"))]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use futures::executor::block_on;
use tinto_app::services::storage::{
    Result as StorageResult, SecureKeyValueStore, StorageCapabilities, StorageError,
    StorageSecurityLevel,
};
use tinto_services_storage_sqlite::{
    CheckpointMode, KeyProvider, SQLiteSecureKeyValueOptions, SQLiteSecureKeyValueStore,
    StaticKeyProvider,
};
use tinto_sqlite_engine::rusqlite::{Connection, params};

fn temp_db_path(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let seq = NEXT.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let pid = std::process::id();
    std::env::temp_dir()
        .join(format!(
            "tinto-sqlite-secure-kv-test-{label}-{pid}-{nanos}-{seq}"
        ))
        .join("secure-kv.sqlite")
}

fn cleanup_db(path: &Path) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::remove_dir_all(parent);
    }
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

fn read_all_db_files(db_path: &Path) -> Vec<u8> {
    let mut bytes = Vec::new();
    for suffix in ["", "-wal", "-shm"] {
        let mut p = db_path.as_os_str().to_os_string();
        p.push(suffix);
        if let Ok(content) = std::fs::read(PathBuf::from(p)) {
            bytes.extend_from_slice(&content);
        }
    }
    bytes
}

struct UnavailableKeystoreProvider;

impl KeyProvider for UnavailableKeystoreProvider {
    fn load_or_create_key(&self) -> StorageResult<[u8; 32]> {
        Err(StorageError::KeystoreUnavailable(
            "simulated headless environment without OS keystore daemon".into(),
        ))
    }

    fn security_level(&self) -> StorageSecurityLevel {
        StorageSecurityLevel::OsKeystore
    }
}

#[test]
fn passphrase_crud_buckets_sorted_keys_and_persistence() {
    let path = temp_db_path("passphrase-crud");

    {
        let mut options = SQLiteSecureKeyValueOptions::default();
        options
            .path(&path)
            .passphrase("correct-horse-battery-staple")
            .pbkdf2_iterations(1_000);
        let store = block_on(SQLiteSecureKeyValueStore::open(options)).unwrap();

        assert_eq!(
            store.capabilities(),
            StorageCapabilities {
                persistent: true,
                secure: true,
                security_level: StorageSecurityLevel::Passphrase,
                hardware_backed: false,
            }
        );

        block_on(store.set("auth".into(), "z_refresh".into(), b"refresh-tok".to_vec())).unwrap();
        block_on(store.set("auth".into(), "a_access".into(), b"access-tok".to_vec())).unwrap();
        block_on(store.set("other".into(), "a_access".into(), b"other-tok".to_vec())).unwrap();

        assert_eq!(
            block_on(store.keys("auth".into())).unwrap(),
            vec!["a_access", "z_refresh"]
        );
        assert_eq!(
            block_on(store.get("auth".into(), "a_access".into())).unwrap(),
            Some(b"access-tok".to_vec())
        );

        let dyn_store: &dyn SecureKeyValueStore = &store;
        block_on(dyn_store.bucket("auth").set_json("meta", &"v1")).unwrap();
        assert_eq!(
            block_on(dyn_store.bucket("auth").get_json::<String>("meta")).unwrap(),
            "v1"
        );

        assert!(block_on(store.remove("auth".into(), "z_refresh".into())).unwrap());
        assert!(!block_on(store.remove("auth".into(), "z_refresh".into())).unwrap());
        block_on(store.shutdown()).unwrap();
    }

    // Reopen with the same passphrase and verify persisted values decrypt properly.
    {
        let mut options = SQLiteSecureKeyValueOptions::default();
        options
            .path(&path)
            .passphrase("correct-horse-battery-staple");
        let reopened = block_on(SQLiteSecureKeyValueStore::open(options)).unwrap();
        assert_eq!(
            block_on(reopened.keys("auth".into())).unwrap(),
            vec!["a_access", "meta"]
        );
        assert_eq!(
            block_on(reopened.get("auth".into(), "a_access".into())).unwrap(),
            Some(b"access-tok".to_vec())
        );
        block_on(reopened.clear("auth".into())).unwrap();
        assert!(block_on(reopened.keys("auth".into())).unwrap().is_empty());
        assert_eq!(
            block_on(reopened.get("other".into(), "a_access".into())).unwrap(),
            Some(b"other-tok".to_vec())
        );
        block_on(reopened.shutdown()).unwrap();
    }

    cleanup_db(&path);
}

#[test]
fn zero_plaintext_leakage_in_raw_sqlite_bytes() {
    let path = temp_db_path("no-plaintext");
    let bucket_secret = "BUCKET_MARKER_9911_SENSITIVE";
    let key_secret = "KEY_MARKER_7733_API_CREDENTIAL";
    let value_secret = "VALUE_MARKER_5599_TOP_SECRET_BEARER_TOKEN";

    let mut options = SQLiteSecureKeyValueOptions::default();
    options
        .path(&path)
        .key_provider(Arc::new(StaticKeyProvider::new([0x5Au8; 32])));
    let store = block_on(SQLiteSecureKeyValueStore::open(options)).unwrap();

    block_on(store.set(
        bucket_secret.into(),
        key_secret.into(),
        value_secret.as_bytes().to_vec(),
    ))
    .unwrap();
    block_on(store.checkpoint(CheckpointMode::Truncate)).unwrap();
    block_on(store.shutdown()).unwrap();

    let raw_bytes = read_all_db_files(&path);
    assert!(
        !raw_bytes.is_empty(),
        "expected non-empty sqlite file on disk"
    );
    assert!(
        !contains_subslice(&raw_bytes, bucket_secret.as_bytes()),
        "bucket name leaked in plaintext inside raw sqlite bytes!"
    );
    assert!(
        !contains_subslice(&raw_bytes, key_secret.as_bytes()),
        "key name leaked in plaintext inside raw sqlite bytes!"
    );
    assert!(
        !contains_subslice(&raw_bytes, value_secret.as_bytes()),
        "secret value leaked in plaintext inside raw sqlite bytes!"
    );

    cleanup_db(&path);
}

#[test]
fn tamper_and_aad_row_swap_fail_with_decryption_failed() {
    let path = temp_db_path("tamper");
    let key = [0x33u8; 32];

    {
        let mut options = SQLiteSecureKeyValueOptions::default();
        options
            .path(&path)
            .key_provider(Arc::new(StaticKeyProvider::new(key)));
        let store = block_on(SQLiteSecureKeyValueStore::open(options)).unwrap();
        block_on(store.set("b1".into(), "k1".into(), b"secret-one".to_vec())).unwrap();
        block_on(store.set("b1".into(), "k2".into(), b"secret-two".to_vec())).unwrap();
        block_on(store.set("b2".into(), "k1".into(), b"secret-three".to_vec())).unwrap();
        block_on(store.checkpoint(CheckpointMode::Truncate)).unwrap();
        block_on(store.shutdown()).unwrap();
    }

    // 1. Swap `value_ct` between two rows in the same bucket (valid ciphertext, wrong AAD!).
    {
        let conn = Connection::open(&path).unwrap();
        let rows: Vec<(Vec<u8>, Vec<u8>, Vec<u8>)> = {
            let mut stmt = conn
                .prepare("SELECT bucket_hash, key_hash, value_ct FROM secure_kv_entries")
                .unwrap();
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .unwrap()
                .map(|r| r.unwrap())
                .collect()
        };
        assert_eq!(rows.len(), 3);
        // Put row 1's `value_ct` into row 0 and vice versa.
        conn.execute(
            "UPDATE secure_kv_entries SET value_ct = ?1 WHERE bucket_hash = ?2 AND key_hash = ?3",
            params![&rows[1].2, &rows[0].0, &rows[0].1],
        )
        .unwrap();
        conn.execute(
            "UPDATE secure_kv_entries SET value_ct = ?1 WHERE bucket_hash = ?2 AND key_hash = ?3",
            params![&rows[0].2, &rows[1].0, &rows[1].1],
        )
        .unwrap();
    }

    {
        let mut options = SQLiteSecureKeyValueOptions::default();
        options
            .path(&path)
            .key_provider(Arc::new(StaticKeyProvider::new(key)));
        let store = block_on(SQLiteSecureKeyValueStore::open(options)).unwrap();

        let results = [
            block_on(store.get("b1".into(), "k1".into())),
            block_on(store.get("b1".into(), "k2".into())),
            block_on(store.get("b2".into(), "k1".into())),
        ];
        let failed = results
            .iter()
            .filter(|r| matches!(r, Err(StorageError::DecryptionFailed(_))))
            .count();
        assert_eq!(
            failed, 2,
            "swapped rows must fail AAD authentication with DecryptionFailed: {results:?}"
        );
        block_on(store.shutdown()).unwrap();
    }

    // 2. Flip a bit in `key_ct` for every row and verify `keys()` fails with `DecryptionFailed`.
    {
        let conn = Connection::open(&path).unwrap();
        let rows: Vec<(Vec<u8>, Vec<u8>, Vec<u8>)> = {
            let mut stmt = conn
                .prepare("SELECT bucket_hash, key_hash, key_ct FROM secure_kv_entries")
                .unwrap();
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .unwrap()
                .map(|r| r.unwrap())
                .collect()
        };
        for (bh, kh, mut key_ct) in rows {
            let last = key_ct.len() - 1;
            key_ct[last] ^= 0x80;
            conn.execute(
                "UPDATE secure_kv_entries SET key_ct = ?1 WHERE bucket_hash = ?2 AND key_hash = ?3",
                params![&key_ct, &bh, &kh],
            )
            .unwrap();
        }
    }

    {
        let mut options = SQLiteSecureKeyValueOptions::default();
        options
            .path(&path)
            .key_provider(Arc::new(StaticKeyProvider::new(key)));
        let store = block_on(SQLiteSecureKeyValueStore::open(options)).unwrap();
        assert!(matches!(
            block_on(store.keys("b1".into())),
            Err(StorageError::DecryptionFailed(_))
        ));
        block_on(store.shutdown()).unwrap();
    }

    cleanup_db(&path);
}

#[test]
fn wrong_passphrase_and_wrong_key_fail_closed() {
    let path_pw = temp_db_path("wrong-passphrase");
    {
        let mut options = SQLiteSecureKeyValueOptions::default();
        options
            .path(&path_pw)
            .passphrase("right-secret")
            .pbkdf2_iterations(1_000);
        let store = block_on(SQLiteSecureKeyValueStore::open(options)).unwrap();
        block_on(store.set("b".into(), "k".into(), b"v".to_vec())).unwrap();
        block_on(store.shutdown()).unwrap();
    }
    {
        let mut options = SQLiteSecureKeyValueOptions::default();
        options.path(&path_pw).passphrase("wrong-secret");
        let err = block_on(SQLiteSecureKeyValueStore::open(options));
        assert!(
            matches!(err, Err(StorageError::DecryptionFailed(_))),
            "reopening with wrong passphrase must fail closed with DecryptionFailed"
        );
    }
    cleanup_db(&path_pw);

    let path_key = temp_db_path("wrong-key");
    {
        let mut options = SQLiteSecureKeyValueOptions::default();
        options
            .path(&path_key)
            .key_provider(Arc::new(StaticKeyProvider::new([0xAA; 32])));
        let store = block_on(SQLiteSecureKeyValueStore::open(options)).unwrap();
        block_on(store.set("b".into(), "k".into(), b"v".to_vec())).unwrap();
        block_on(store.shutdown()).unwrap();
    }
    {
        let mut options = SQLiteSecureKeyValueOptions::default();
        options
            .path(&path_key)
            .key_provider(Arc::new(StaticKeyProvider::new([0xBB; 32])));
        let err = block_on(SQLiteSecureKeyValueStore::open(options));
        assert!(
            matches!(err, Err(StorageError::DecryptionFailed(_))),
            "reopening with wrong key must fail closed with DecryptionFailed"
        );
    }
    cleanup_db(&path_key);
}

#[test]
fn unavailable_keystore_fails_closed() {
    let path = temp_db_path("unavailable-keystore");
    let mut options = SQLiteSecureKeyValueOptions::default();
    options
        .path(&path)
        .key_provider(Arc::new(UnavailableKeystoreProvider));

    let err = block_on(SQLiteSecureKeyValueStore::open(options));
    assert!(
        matches!(err, Err(StorageError::KeystoreUnavailable(_))),
        "missing keystore must fail closed with KeystoreUnavailable"
    );
    cleanup_db(&path);
}

#[test]
fn concurrent_encrypted_reads_and_writes() {
    let path = temp_db_path("concurrent-secure");
    let mut options = SQLiteSecureKeyValueOptions::default();
    options
        .path(&path)
        .key_provider(Arc::new(StaticKeyProvider::new([0x77; 32])));
    let store = Arc::new(block_on(SQLiteSecureKeyValueStore::open(options)).unwrap());

    let mut handles = Vec::new();
    for t in 0..6usize {
        let store = Arc::clone(&store);
        handles.push(thread::spawn(move || {
            for i in 0..25usize {
                let key = format!("sec-{t}-{i:02}");
                let val = format!("payload-{t}-{i}").into_bytes();
                block_on(store.set("vault".into(), key.clone(), val.clone())).unwrap();
                let got = block_on(store.get("vault".into(), key)).unwrap();
                assert_eq!(got, Some(val));
            }
        }));
    }

    for handle in handles {
        handle.join().unwrap();
    }

    let keys = block_on(store.keys("vault".into())).unwrap();
    assert_eq!(keys.len(), 6 * 25);
    block_on(store.shutdown()).unwrap();
    cleanup_db(&path);
}
