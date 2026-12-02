//! Native OS keystore integration for [`crate::SQLiteSecureKeyValueStore`].
//!
//! Uses `keyring` v4 (`v1` feature: Apple Keychain on macOS, Windows Credential Manager on
//! Windows, Secret Service over zbus on Linux/Unix) and fails closed with
//! [`StorageError::KeystoreUnavailable`] whenever no OS keystore backend is reachable.

use tinto_app::services::storage::{Result, StorageError};

use crate::crypto::{MASTER_KEY_LEN, fill_random, zeroize_bytes};

/// Retrieves the existing 256-bit master key from the OS keystore, or generates and persists a
/// new random 256-bit key if no entry exists yet.
///
/// Always fails closed with [`StorageError::KeystoreUnavailable`] when the OS keystore cannot be
/// reached or initialized.
pub(crate) fn load_or_create_os_master_key(
    service_name: &str,
    account_name: &str,
) -> Result<[u8; MASTER_KEY_LEN]> {
    if let Err(error) = keyring::Entry::store_status() {
        return Err(StorageError::KeystoreUnavailable(format!(
            "OS keystore backend could not be initialized: {error}"
        )));
    }

    let entry = keyring::Entry::new(service_name, account_name).map_err(|error| {
        StorageError::KeystoreUnavailable(format!(
            "failed to open OS keystore entry '{service_name}/{account_name}': {error}"
        ))
    })?;

    match entry.get_secret() {
        Ok(mut secret) => {
            if secret.len() != MASTER_KEY_LEN {
                zeroize_bytes(&mut secret);
                return Err(StorageError::KeystoreUnavailable(format!(
                    "OS keystore entry '{service_name}/{account_name}' has invalid master key length"
                )));
            }
            let mut key = [0u8; MASTER_KEY_LEN];
            key.copy_from_slice(&secret);
            zeroize_bytes(&mut secret);
            Ok(key)
        }
        Err(keyring::Error::NoEntry) => {
            let mut key = [0u8; MASTER_KEY_LEN];
            fill_random(&mut key)?;
            if let Err(error) = entry.set_secret(&key) {
                zeroize_bytes(&mut key);
                return Err(StorageError::KeystoreUnavailable(format!(
                    "failed to persist master key to OS keystore '{service_name}/{account_name}': {error}"
                )));
            }
            Ok(key)
        }
        Err(error) => Err(StorageError::KeystoreUnavailable(format!(
            "failed to read master key from OS keystore '{service_name}/{account_name}': {error}"
        ))),
    }
}
