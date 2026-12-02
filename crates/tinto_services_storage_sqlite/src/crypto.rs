//! Pure-Rust zero-`unsafe` AEAD envelope and deterministic HMAC indexing for
//! [`crate::SQLiteSecureKeyValueStore`].
//!
//! Layout of each encrypted blob (`key_ct` and `value_ct`):
//! `version (1 byte, 0x01) || nonce (12 bytes) || aes_256_gcm_ciphertext_and_tag`
//!
//! Key derivation from the 256-bit master key uses HKDF-SHA256 with domain separation into two
//! independent 256-bit subkeys:
//! - `enc_key`: AES-256-GCM encryption/decryption of keys, values, and metadata sentinel.
//! - `idx_key`: deterministic HMAC-SHA256 lookup indices (`bucket_hash` and `key_hash`).

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use hkdf::Hkdf;
use hmac::{Hmac, Mac as _};
use pbkdf2::pbkdf2_hmac;
use sha2::Sha256;

use tinto_app::services::storage::{Result, StorageError};

type HmacSha256 = Hmac<Sha256>;

/// Envelope format version 1: `0x01 || 12-byte AES-256-GCM nonce || ciphertext || 16-byte tag`.
pub const ENVELOPE_VERSION_V1: u8 = 0x01;

/// AES-256-GCM nonce length in bytes.
pub const NONCE_LEN: usize = 12;

/// Minimum valid envelope size: 1-byte version + 12-byte nonce + 16-byte GCM tag.
pub const MIN_ENVELOPE_LEN: usize = 1 + NONCE_LEN + 16;

/// Random salt length in bytes for PBKDF2-HMAC-SHA256.
pub const SALT_LEN: usize = 32;

/// Master key length in bytes (256 bits).
pub const MASTER_KEY_LEN: usize = 32;

/// Plaintext sentinel encrypted under `KEY_CHECK_AAD` in `secure_kv_meta` so opening an existing
/// database with the wrong key or passphrase fails closed immediately.
pub const KEY_CHECK_PLAINTEXT: &[u8] = b"tinto-secure-kv-v1-check";

/// AAD bound to the `key_check` verification sentinel.
pub const KEY_CHECK_AAD: &[u8] = b"meta\x00key_check";

const HKDF_SALT: &[u8] = b"tinto-storage-sqlite-v1";
const HKDF_INFO_ENC: &[u8] = b"enc-key";
const HKDF_INFO_IDX: &[u8] = b"idx-key";

/// Derived 256-bit encryption and index subkeys held by an open secure store.
pub(crate) struct KeyMaterial {
    enc_key: [u8; MASTER_KEY_LEN],
    idx_key: [u8; MASTER_KEY_LEN],
}

impl Drop for KeyMaterial {
    fn drop(&mut self) {
        zeroize_bytes(&mut self.enc_key);
        zeroize_bytes(&mut self.idx_key);
    }
}

impl KeyMaterial {
    /// Derives `enc_key` and `idx_key` from a 256-bit `master_key` via HKDF-SHA256.
    pub(crate) fn from_master_key(master_key: &[u8; MASTER_KEY_LEN]) -> Result<Self> {
        let hkdf = Hkdf::<Sha256>::new(Some(HKDF_SALT), master_key);
        let mut enc_key = [0u8; MASTER_KEY_LEN];
        let mut idx_key = [0u8; MASTER_KEY_LEN];
        hkdf.expand(HKDF_INFO_ENC, &mut enc_key)
            .map_err(|_| StorageError::Backend("HKDF expand failed for enc_key".into()))?;
        hkdf.expand(HKDF_INFO_IDX, &mut idx_key)
            .map_err(|_| StorageError::Backend("HKDF expand failed for idx_key".into()))?;
        Ok(Self { enc_key, idx_key })
    }

    /// Computes `HMAC-SHA256(idx_key, bucket)` for deterministic bucket lookup.
    pub(crate) fn bucket_hash(&self, bucket: &str) -> Result<[u8; 32]> {
        hmac_sha256(&self.idx_key, &[bucket.as_bytes()])
    }

    /// Computes `HMAC-SHA256(idx_key, bucket || 0x00 || key)` for deterministic entry lookup.
    pub(crate) fn key_hash(&self, bucket: &str, key: &str) -> Result<[u8; 32]> {
        hmac_sha256(&self.idx_key, &[bucket.as_bytes(), &[0x00], key.as_bytes()])
    }

    /// Encrypts `plaintext` bound to `aad` using AES-256-GCM with a fresh random 96-bit nonce.
    pub(crate) fn encrypt(&self, plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
        let mut nonce_bytes = [0u8; NONCE_LEN];
        fill_random(&mut nonce_bytes)?;
        self.encrypt_with_nonce(plaintext, aad, nonce_bytes)
    }

    /// Encrypts `plaintext` bound to `aad` with an explicit 96-bit nonce.
    pub(crate) fn encrypt_with_nonce(
        &self,
        plaintext: &[u8],
        aad: &[u8],
        nonce_bytes: [u8; NONCE_LEN],
    ) -> Result<Vec<u8>> {
        let cipher = Aes256Gcm::new_from_slice(&self.enc_key)
            .map_err(|_| StorageError::Backend("failed to initialize AES-256-GCM cipher".into()))?;
        let nonce = Nonce::from(nonce_bytes);
        let ciphertext = cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|_| StorageError::Backend("AES-256-GCM encryption failed".into()))?;
        let mut envelope = Vec::with_capacity(1 + NONCE_LEN + ciphertext.len());
        envelope.push(ENVELOPE_VERSION_V1);
        envelope.extend_from_slice(&nonce_bytes);
        envelope.extend_from_slice(&ciphertext);
        Ok(envelope)
    }

    /// Decrypts a versioned AES-256-GCM envelope bound to `aad`, failing with
    /// [`StorageError::DecryptionFailed`] on any version mismatch, truncation, or authentication
    /// tag error.
    pub(crate) fn decrypt(&self, envelope: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
        if envelope.len() < MIN_ENVELOPE_LEN {
            return Err(StorageError::DecryptionFailed(
                "stored ciphertext is truncated".into(),
            ));
        }
        let version = envelope[0];
        if version != ENVELOPE_VERSION_V1 {
            return Err(StorageError::DecryptionFailed(format!(
                "unsupported envelope version 0x{version:02x}"
            )));
        }
        let mut nonce_bytes = [0u8; NONCE_LEN];
        nonce_bytes.copy_from_slice(&envelope[1..1 + NONCE_LEN]);
        let ciphertext = &envelope[1 + NONCE_LEN..];

        let cipher = Aes256Gcm::new_from_slice(&self.enc_key)
            .map_err(|_| StorageError::Backend("failed to initialize AES-256-GCM cipher".into()))?;
        let nonce = Nonce::from(nonce_bytes);
        cipher
            .decrypt(
                &nonce,
                Payload {
                    msg: ciphertext,
                    aad,
                },
            )
            .map_err(|_| {
                StorageError::DecryptionFailed(
                    "authentication tag verification failed (tampered data, AAD mismatch, or wrong key)"
                        .into(),
                )
            })
    }

    /// Encrypts the entry key bound to `bucket` (`"key\0" || bucket`).
    pub(crate) fn encrypt_key(&self, bucket: &str, key: &str) -> Result<Vec<u8>> {
        let aad = key_aad(bucket);
        self.encrypt(key.as_bytes(), &aad)
    }

    /// Decrypts the entry key bound to `bucket` and verifies its UTF-8 encoding and `key_hash`.
    pub(crate) fn decrypt_key(
        &self,
        bucket: &str,
        expected_key_hash: &[u8],
        key_ct: &[u8],
    ) -> Result<String> {
        let aad = key_aad(bucket);
        let bytes = self.decrypt(key_ct, &aad)?;
        let key = String::from_utf8(bytes).map_err(|_| {
            StorageError::DecryptionFailed("decrypted key is not valid UTF-8".into())
        })?;
        let computed = self.key_hash(bucket, &key)?;
        if !constant_time_eq(&computed, expected_key_hash) {
            return Err(StorageError::DecryptionFailed(
                "decrypted key does not match stored key_hash".into(),
            ));
        }
        Ok(key)
    }

    /// Encrypts an entry value bound to `bucket || 0x00 || key`.
    pub(crate) fn encrypt_value(&self, bucket: &str, key: &str, value: &[u8]) -> Result<Vec<u8>> {
        let aad = value_aad(bucket, key);
        self.encrypt(value, &aad)
    }

    /// Decrypts an entry value bound to `bucket || 0x00 || key`.
    pub(crate) fn decrypt_value(
        &self,
        bucket: &str,
        key: &str,
        value_ct: &[u8],
    ) -> Result<Vec<u8>> {
        let aad = value_aad(bucket, key);
        self.decrypt(value_ct, &aad)
    }

    /// Produces a fresh encrypted `key_check` sentinel for `secure_kv_meta`.
    pub(crate) fn create_key_check(&self) -> Result<Vec<u8>> {
        self.encrypt(KEY_CHECK_PLAINTEXT, KEY_CHECK_AAD)
    }

    /// Verifies an existing encrypted `key_check` sentinel from `secure_kv_meta`.
    pub(crate) fn verify_key_check(&self, sentinel_ct: &[u8]) -> Result<()> {
        let plaintext = self.decrypt(sentinel_ct, KEY_CHECK_AAD)?;
        if !constant_time_eq(&plaintext, KEY_CHECK_PLAINTEXT) {
            return Err(StorageError::DecryptionFailed(
                "master key does not match existing secure database".into(),
            ));
        }
        Ok(())
    }
}

/// Builds the AAD for `key_ct`: `"key\0" || bucket`.
pub(crate) fn key_aad(bucket: &str) -> Vec<u8> {
    let mut aad = Vec::with_capacity(4 + bucket.len());
    aad.extend_from_slice(b"key\x00");
    aad.extend_from_slice(bucket.as_bytes());
    aad
}

/// Builds the AAD for `value_ct`: `bucket || 0x00 || key`.
pub(crate) fn value_aad(bucket: &str, key: &str) -> Vec<u8> {
    let mut aad = Vec::with_capacity(bucket.len() + 1 + key.len());
    aad.extend_from_slice(bucket.as_bytes());
    aad.push(0x00);
    aad.extend_from_slice(key.as_bytes());
    aad
}

/// Derives a 256-bit master key from `passphrase` and `salt` via PBKDF2-HMAC-SHA256.
pub(crate) fn derive_master_key_from_passphrase(
    passphrase: &str,
    salt: &[u8],
    iterations: u32,
) -> [u8; MASTER_KEY_LEN] {
    let mut master_key = [0u8; MASTER_KEY_LEN];
    pbkdf2_hmac::<Sha256>(
        passphrase.as_bytes(),
        salt,
        iterations.max(1),
        &mut master_key,
    );
    master_key
}

/// Fills `dest` with cryptographically secure random bytes.
pub(crate) fn fill_random(dest: &mut [u8]) -> Result<()> {
    getrandom::fill(dest)
        .map_err(|error| StorageError::Backend(format!("OS/Web CSPRNG failed: {error}")))
}

/// Zeroizes `bytes` without using `unsafe`.
pub(crate) fn zeroize_bytes(bytes: &mut [u8]) {
    bytes.fill(0);
    std::hint::black_box(bytes);
}

/// Constant-time byte-slice equality comparison.
pub(crate) fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn hmac_sha256(key: &[u8], chunks: &[&[u8]]) -> Result<[u8; 32]> {
    let mut mac = <HmacSha256 as hmac::KeyInit>::new_from_slice(key)
        .map_err(|_| StorageError::Backend("failed to initialize HMAC-SHA256".into()))?;
    for chunk in chunks {
        mac.update(chunk);
    }
    let output = mac.finalize().into_bytes();
    let mut result = [0u8; 32];
    result.copy_from_slice(&output);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_keys_values_and_sentinel() {
        let master = [0x42u8; MASTER_KEY_LEN];
        let keys = KeyMaterial::from_master_key(&master).unwrap();

        let kh = keys.key_hash("auth", "access_token").unwrap();
        let key_ct = keys.encrypt_key("auth", "access_token").unwrap();
        let val_ct = keys
            .encrypt_value("auth", "access_token", b"super-secret-jwt")
            .unwrap();

        assert_eq!(key_ct[0], ENVELOPE_VERSION_V1);
        assert_eq!(val_ct[0], ENVELOPE_VERSION_V1);

        let dec_key = keys.decrypt_key("auth", &kh, &key_ct).unwrap();
        assert_eq!(dec_key, "access_token");

        let dec_val = keys.decrypt_value("auth", "access_token", &val_ct).unwrap();
        assert_eq!(dec_val, b"super-secret-jwt");

        let sentinel = keys.create_key_check().unwrap();
        keys.verify_key_check(&sentinel).unwrap();
    }

    #[test]
    fn detects_tampering_aad_mismatch_and_wrong_key() {
        let keys_a = KeyMaterial::from_master_key(&[0x11u8; MASTER_KEY_LEN]).unwrap();
        let keys_b = KeyMaterial::from_master_key(&[0x22u8; MASTER_KEY_LEN]).unwrap();

        let val_ct = keys_a.encrypt_value("b1", "k1", b"secret").unwrap();

        // Wrong bucket or key (AAD mismatch).
        assert!(matches!(
            keys_a.decrypt_value("b2", "k1", &val_ct),
            Err(StorageError::DecryptionFailed(_))
        ));
        assert!(matches!(
            keys_a.decrypt_value("b1", "k2", &val_ct),
            Err(StorageError::DecryptionFailed(_))
        ));

        // Wrong master key.
        assert!(matches!(
            keys_b.decrypt_value("b1", "k1", &val_ct),
            Err(StorageError::DecryptionFailed(_))
        ));

        // Flipped bit in ciphertext.
        let mut flipped = val_ct.clone();
        let last = flipped.len() - 1;
        flipped[last] ^= 0x01;
        assert!(matches!(
            keys_a.decrypt_value("b1", "k1", &flipped),
            Err(StorageError::DecryptionFailed(_))
        ));

        // Unsupported version byte.
        let mut bad_ver = val_ct;
        bad_ver[0] = 0x02;
        assert!(matches!(
            keys_a.decrypt_value("b1", "k1", &bad_ver),
            Err(StorageError::DecryptionFailed(_))
        ));
    }

    #[test]
    fn pbkdf2_derives_deterministic_key_per_salt() {
        let salt_a = [0xAAu8; SALT_LEN];
        let salt_b = [0xBBu8; SALT_LEN];
        let k1 = derive_master_key_from_passphrase("hunter2", &salt_a, 1_000);
        let k2 = derive_master_key_from_passphrase("hunter2", &salt_a, 1_000);
        let k3 = derive_master_key_from_passphrase("hunter2", &salt_b, 1_000);
        let k4 = derive_master_key_from_passphrase("other", &salt_a, 1_000);
        assert_eq!(k1, k2);
        assert_ne!(k1, k3);
        assert_ne!(k1, k4);
    }
}
