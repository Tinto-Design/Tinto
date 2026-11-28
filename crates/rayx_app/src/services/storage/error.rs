use crate::services::ContractFailure;

/// Why a storage call failed.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum StorageError {
    /// The store's state is poisoned (a thread panicked while it held it).
    #[error("the storage is poisoned")]
    Poisoned,
    /// [`StorageBucket::get_json`](super::StorageBucket::get_json) found no value.
    #[error("no value at {bucket}/{key}")]
    MissingKey { bucket: String, key: String },
    /// A value did not serialize or deserialize.
    #[error("the value at {bucket}/{key} did not (de)serialize: {message}")]
    Serialization {
        bucket: String,
        key: String,
        message: String,
    },
    /// The store's backend failed.
    #[error("the storage backend failed: {0}")]
    Backend(String),
    /// No OS keystore / keychain is available to unlock or persist the master key.
    #[error("the OS keystore is unavailable: {0}")]
    KeystoreUnavailable(String),
    /// Stored ciphertext failed authentication or could not be decrypted.
    #[error("failed to decrypt stored value: {0}")]
    DecryptionFailed(String),
    /// Secure storage on web requires a key provider / passphrase or explicit best-effort opt-in.
    #[error("web secure storage requires an explicit opt-in or key provider: {0}")]
    WebOptInRequired(String),
    /// The call failed (a TS implementation threw, the engine is gone).
    #[error("{0}")]
    Failed(ContractFailure),
}

impl From<ContractFailure> for StorageError {
    fn from(failure: ContractFailure) -> Self {
        Self::Failed(failure)
    }
}

/// The result of a storage call.
pub type Result<T, E = StorageError> = std::result::Result<T, E>;
