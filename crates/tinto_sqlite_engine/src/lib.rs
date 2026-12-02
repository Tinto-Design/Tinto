//! Internal single-writer SQLite runtime shared by Tinto's SQLite-backed service crates.
//!
//! - [`security`]: path and database-name sanitization preventing path traversal and Windows
//!   reserved device names (available on every target, including `wasm32`).
//! - [`SqliteEngine`] (native targets): owns a dedicated background worker thread per opened
//!   database, keeping the native `rusqlite::Connection` single-threaded, coalescing adjacent
//!   write operations into `BEGIN IMMEDIATE … COMMIT` transactions with rollback + individual
//!   replay fallback, configuring WAL/PRAGMAs, and draining pending work before shutdown.

#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

#[cfg(not(target_arch = "wasm32"))]
mod engine;
mod error;
pub mod security;

#[cfg(not(target_arch = "wasm32"))]
pub use engine::{
    CheckpointMode, CheckpointResult, SqliteEngine, SqliteEngineConfig, SqliteTarget,
};
pub use error::{EngineError, Result};
pub use security::{
    SecurityError, is_reserved_system_name, safe_path_combine, validate_database_name,
    validate_name,
};

#[cfg(not(target_arch = "wasm32"))]
pub use rusqlite;
