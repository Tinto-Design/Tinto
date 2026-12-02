//! TypeScript option builders for `addSQLiteKeyValueStorage` and
//! `addSQLiteSecureKeyValueStorage`.

use nsh_core::prelude::*;
use tinto_app_nsh::ts::push;

use crate::options::{
    SQLiteKeyValueOptions as RustKeyValueOptions,
    SQLiteSecureKeyValueOptions as RustSecureKeyValueOptions,
};

/// Options for configuring `builder.addSQLiteKeyValueStorage(options => { ... })` in TSX: each
/// method sets one option and returns the object, so calls chain.
#[class]
pub struct SQLiteKeyValueOptions {
    steps: Vec<KeyValueOptionStep>,
}

#[derive(Clone, Debug)]
pub(crate) enum KeyValueOptionStep {
    Path(String),
    FileName(String),
    DbName(String),
    InMemory(bool),
}

impl KeyValueOptionStep {
    pub(crate) fn apply(&self, options: &mut RustKeyValueOptions) {
        match self {
            Self::Path(path) => {
                options.path(path);
            }
            Self::FileName(name) => {
                options.file_name(name);
            }
            Self::DbName(name) => {
                options.db_name(name);
            }
            Self::InMemory(enabled) => {
                options.in_memory(*enabled);
            }
        }
    }
}

impl SQLiteKeyValueOptions {
    pub(crate) fn new() -> Self {
        Self { steps: Vec::new() }
    }

    pub(crate) fn take(&mut self) -> Vec<KeyValueOptionStep> {
        std::mem::take(&mut self.steps)
    }
}

#[class]
impl SQLiteKeyValueOptions {
    /// Sets an explicit SQLite database file path on native targets (overrides `fileName`).
    pub fn path(this: Instance<Self>, path: String) -> Instance<Self> {
        push(this, |o| o.steps.push(KeyValueOptionStep::Path(path)))
    }

    /// Sets the SQLite database filename inside the app's data directory (defaults to
    /// `"kv.sqlite"`).
    pub fn file_name(this: Instance<Self>, name: String) -> Instance<Self> {
        push(this, |o| o.steps.push(KeyValueOptionStep::FileName(name)))
    }

    /// Sets the IndexedDB database name used on Web (`wasm32`) targets (defaults to `"tinto-kv"`).
    pub fn db_name(this: Instance<Self>, name: String) -> Instance<Self> {
        push(this, |o| o.steps.push(KeyValueOptionStep::DbName(name)))
    }

    /// Uses an ephemeral in-memory database instead of persisting to disk or IndexedDB.
    pub fn in_memory(this: Instance<Self>, enabled: bool) -> Instance<Self> {
        push(this, |o| {
            o.steps.push(KeyValueOptionStep::InMemory(enabled))
        })
    }
}

/// Options for configuring `builder.addSQLiteSecureKeyValueStorage(options => { ... })` in TSX:
/// each method sets one option and returns the object, so calls chain.
///
/// # Security Warning (Web)
///
/// On Web (`wasm32`), secure storage **fails closed by default** unless you configure either a
/// caller-supplied `passphrase(...)` or explicitly opt into `webBestEffort(true)`.
/// `webBestEffort(true)` encrypts IndexedDB entries with a non-extractable WebCrypto AES-256-GCM
/// `CryptoKey` stored in IndexedDB (`securityLevel: "webBestEffort"`, `hardwareBacked: false`).
/// It protects against casual storage inspection and raw key export only: it is **NOT XSS-proof**
/// and **NOT protected against local browser-profile disk access** without OS full-disk
/// encryption. Suitable for short-lived, revocable auth tokens — **NOT** for high-value permanent
/// secrets.
#[class]
pub struct SQLiteSecureKeyValueOptions {
    steps: Vec<SecureKeyValueOptionStep>,
}

#[derive(Clone, Debug)]
pub(crate) enum SecureKeyValueOptionStep {
    Path(String),
    FileName(String),
    DbName(String),
    ServiceName(String),
    AccountName(String),
    Passphrase(String),
    WebBestEffort(bool),
    Pbkdf2Iterations(u32),
    InMemory(bool),
}

impl SecureKeyValueOptionStep {
    pub(crate) fn apply(&self, options: &mut RustSecureKeyValueOptions) {
        match self {
            Self::Path(path) => {
                options.path(path);
            }
            Self::FileName(name) => {
                options.file_name(name);
            }
            Self::DbName(name) => {
                options.db_name(name);
            }
            Self::ServiceName(name) => {
                options.service_name(name);
            }
            Self::AccountName(name) => {
                options.account_name(name);
            }
            Self::Passphrase(passphrase) => {
                options.passphrase(passphrase);
            }
            Self::WebBestEffort(enabled) => {
                options.web_best_effort(*enabled);
            }
            Self::Pbkdf2Iterations(iterations) => {
                options.pbkdf2_iterations(*iterations);
            }
            Self::InMemory(enabled) => {
                options.in_memory(*enabled);
            }
        }
    }
}

impl SQLiteSecureKeyValueOptions {
    pub(crate) fn new() -> Self {
        Self { steps: Vec::new() }
    }

    pub(crate) fn take(&mut self) -> Vec<SecureKeyValueOptionStep> {
        std::mem::take(&mut self.steps)
    }
}

#[class]
impl SQLiteSecureKeyValueOptions {
    /// Sets an explicit SQLite database file path on native targets (overrides `fileName`).
    pub fn path(this: Instance<Self>, path: String) -> Instance<Self> {
        push(this, |o| o.steps.push(SecureKeyValueOptionStep::Path(path)))
    }

    /// Sets the SQLite database filename inside the app's data directory (defaults to
    /// `"secure-kv.sqlite"`).
    pub fn file_name(this: Instance<Self>, name: String) -> Instance<Self> {
        push(this, |o| {
            o.steps.push(SecureKeyValueOptionStep::FileName(name))
        })
    }

    /// Sets the IndexedDB database name used on Web (`wasm32`) targets (defaults to
    /// `"tinto-secure-kv"`).
    pub fn db_name(this: Instance<Self>, name: String) -> Instance<Self> {
        push(this, |o| {
            o.steps.push(SecureKeyValueOptionStep::DbName(name))
        })
    }

    /// Sets the native OS keystore service name (defaults to `<appId>.secure-storage` or
    /// `"tinto.secure-storage"`).
    pub fn service_name(this: Instance<Self>, name: String) -> Instance<Self> {
        push(this, |o| {
            o.steps.push(SecureKeyValueOptionStep::ServiceName(name))
        })
    }

    /// Sets the native OS keystore account/entry name (defaults to `"master-key"`).
    pub fn account_name(this: Instance<Self>, name: String) -> Instance<Self> {
        push(this, |o| {
            o.steps.push(SecureKeyValueOptionStep::AccountName(name))
        })
    }

    /// Derives the 256-bit master key from `passphrase` via PBKDF2-HMAC-SHA256 instead of using
    /// the OS keystore (works on native and Web).
    pub fn passphrase(this: Instance<Self>, passphrase: String) -> Instance<Self> {
        push(this, |o| {
            o.steps
                .push(SecureKeyValueOptionStep::Passphrase(passphrase))
        })
    }

    /// Opts into browser best-effort encryption on Web (`wasm32`) when no passphrase is
    /// configured.
    ///
    /// **Security Warning (Web):** `webBestEffort(true)` encrypts IndexedDB entries using a
    /// non-extractable WebCrypto AES-256-GCM `CryptoKey` stored in IndexedDB and reports
    /// `securityLevel: "webBestEffort"`. It protects against casual storage inspection and raw
    /// key export only: it is **NOT XSS-proof** and **NOT protected against local browser-profile
    /// disk access** without OS full-disk encryption. Suitable for short-lived, revocable auth
    /// tokens — **NOT** for high-value permanent secrets.
    pub fn web_best_effort(this: Instance<Self>, enabled: bool) -> Instance<Self> {
        push(this, |o| {
            o.steps
                .push(SecureKeyValueOptionStep::WebBestEffort(enabled))
        })
    }

    /// Sets the PBKDF2-HMAC-SHA256 iteration count used when creating a new passphrase-derived
    /// database.
    pub fn pbkdf2_iterations(this: Instance<Self>, iterations: u32) -> Instance<Self> {
        push(this, |o| {
            o.steps
                .push(SecureKeyValueOptionStep::Pbkdf2Iterations(iterations))
        })
    }

    /// Uses an ephemeral in-memory database instead of persisting to disk or IndexedDB.
    pub fn in_memory(this: Instance<Self>, enabled: bool) -> Instance<Self> {
        push(this, |o| {
            o.steps.push(SecureKeyValueOptionStep::InMemory(enabled))
        })
    }
}
