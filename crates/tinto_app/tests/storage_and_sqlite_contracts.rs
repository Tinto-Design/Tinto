//! Core storage and relational SQLite contracts and fakes in `tinto_app`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;

use futures::executor::block_on;
use tinto_app::services::sqlite::{
    SQLiteStorage, SqlError, SqlExecResult, SqlMigration, SqlStatement, SqlValue,
};
use tinto_app::services::storage::{
    KeyValueStore, SecureKeyValueStore, StorageCapabilities, StorageError, StorageSecurityLevel,
};
use tinto_app::testing::{FakeKeyValueStore, FakeSQLiteStorage, FakeSecureKeyValueStore};

#[test]
fn storage_capabilities_serde_camel_case_and_backwards_compatible() {
    let caps = StorageCapabilities {
        persistent: true,
        secure: true,
        security_level: StorageSecurityLevel::OsKeystore,
        hardware_backed: true,
    };
    let json = serde_json::to_value(caps).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "persistent": true,
            "secure": true,
            "securityLevel": "osKeystore",
            "hardwareBacked": true,
        })
    );
    let roundtrip: StorageCapabilities = serde_json::from_value(json).unwrap();
    assert_eq!(roundtrip, caps);

    // Older two-field JSON still deserializes cleanly with default security_level/hardware_backed.
    let legacy: StorageCapabilities =
        serde_json::from_value(serde_json::json!({ "persistent": true, "secure": false })).unwrap();
    assert_eq!(
        legacy,
        StorageCapabilities {
            persistent: true,
            secure: false,
            security_level: StorageSecurityLevel::None,
            hardware_backed: false,
        }
    );
}

#[test]
fn secure_key_value_store_and_bucket_work_independently_of_standard_store() {
    let std_store = FakeKeyValueStore::new();
    let sec_store = FakeSecureKeyValueStore::with_capabilities(StorageCapabilities {
        persistent: true,
        secure: true,
        security_level: StorageSecurityLevel::Passphrase,
        hardware_backed: false,
    });

    assert_eq!(
        sec_store.capabilities().security_level,
        StorageSecurityLevel::Passphrase
    );
    assert!(sec_store.capabilities().secure);
    assert!(!std_store.capabilities().secure);

    let std_dyn: &dyn KeyValueStore = std_store.as_ref();
    let sec_dyn: &dyn SecureKeyValueStore = sec_store.as_ref();

    block_on(async {
        std_dyn
            .bucket("auth")
            .set_json("user", &"alice")
            .await
            .unwrap();
        sec_dyn
            .bucket("auth")
            .set_json("token", &"secret-123")
            .await
            .unwrap();

        assert_eq!(
            std_dyn
                .bucket("auth")
                .get_json::<String>("user")
                .await
                .unwrap(),
            "alice"
        );
        assert_eq!(
            sec_dyn
                .bucket("auth")
                .get_json::<String>("token")
                .await
                .unwrap(),
            "secret-123"
        );
        assert!(matches!(
            sec_dyn.bucket("auth").get_json::<String>("missing").await,
            Err(StorageError::MissingKey { .. })
        ));
        assert_eq!(sec_dyn.bucket("auth").keys().await.unwrap(), ["token"]);
        assert!(sec_dyn.bucket("auth").remove("token").await.unwrap());
        assert_eq!(
            sec_dyn
                .bucket("auth")
                .try_get_json::<String>("token")
                .await
                .unwrap(),
            None
        );
    });
}

#[test]
fn fake_sqlite_storage_records_lifecycle_and_returns_seeded_results() {
    let sqlite = FakeSQLiteStorage::new();
    block_on(async {
        assert!(matches!(
            sqlite
                .execute("default".into(), "SELECT 1".into(), vec![])
                .await,
            Err(SqlError::NotOpen(_))
        ));

        sqlite
            .open(
                "default".into(),
                vec![SqlMigration {
                    version: 1,
                    name: "init".into(),
                    sql: "CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT)".into(),
                }],
            )
            .await
            .unwrap();
        assert_eq!(sqlite.open_databases(), ["default"]);

        sqlite.push_exec_result(Ok(SqlExecResult {
            rows_affected: 1,
            last_insert_row_id: 42,
        }));
        let exec = sqlite
            .execute(
                "default".into(),
                "INSERT INTO items (name) VALUES (?1)".into(),
                vec![SqlValue::Text("widget".into())],
            )
            .await
            .unwrap();
        assert_eq!(exec.last_insert_row_id, 42);

        let mut row = BTreeMap::new();
        row.insert("id".into(), SqlValue::Integer(42));
        row.insert("name".into(), SqlValue::Text("widget".into()));
        sqlite.push_query_result(Ok(vec![row.clone()]));
        let one = sqlite
            .query_one(
                "default".into(),
                "SELECT id, name FROM items WHERE id = ?1".into(),
                vec![SqlValue::Integer(42)],
            )
            .await
            .unwrap();
        assert_eq!(one, Some(row));

        let batch = sqlite
            .execute_batch(
                "default".into(),
                vec![
                    SqlStatement {
                        sql: "DELETE FROM items".into(),
                        params: vec![],
                    },
                    SqlStatement {
                        sql: "VACUUM".into(),
                        params: vec![],
                    },
                ],
            )
            .await
            .unwrap();
        assert_eq!(batch.len(), 2);

        sqlite.checkpoint("default".into()).await.unwrap();
        sqlite.vacuum("default".into()).await.unwrap();

        let state = sqlite.database("default").unwrap();
        assert_eq!(state.migrations.len(), 1);
        assert_eq!(state.executed.len(), 4);
        assert_eq!(state.checkpoints, 1);
        assert_eq!(state.vacuums, 1);

        sqlite.close("default".into()).await.unwrap();
        assert!(sqlite.open_databases().is_empty());
    });
}
