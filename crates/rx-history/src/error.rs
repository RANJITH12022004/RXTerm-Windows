//! Errors for opening and using the history database.

use std::fmt;
use std::path::PathBuf;

/// Errors from `rx-history` storage operations.
#[derive(Debug)]
pub enum Error {
    /// Underlying SQLite / rusqlite failure.
    Sqlite(rusqlite::Error),
    /// Filesystem I/O (create parent dirs, backup, permissions).
    Io(std::io::Error),
    /// Database schema is newer than this crate can write.
    NewerSchema {
        /// Highest version recorded in `schema_version`.
        db_version: i64,
        /// Highest version this process knows how to apply.
        app_version: i64,
    },
    /// Write attempted on a read-only (newer-schema) connection.
    ReadOnly,
    /// Unknown or invalid learning setting key / value.
    Settings(String),
    /// Migration set is inconsistent (duplicate or out-of-order versions).
    Migration(String),
    /// Path-related failure with context.
    Path {
        /// Path that failed.
        path: PathBuf,
        /// Human-readable reason.
        message: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sqlite(e) => write!(f, "sqlite error: {e}"),
            Self::Io(e) => write!(f, "i/o error: {e}"),
            Self::NewerSchema {
                db_version,
                app_version,
            } => write!(
                f,
                "database schema version {db_version} is newer than this app ({app_version}); opened read-only"
            ),
            Self::ReadOnly => write!(f, "database is open read-only (newer schema)"),
            Self::Settings(msg) => write!(f, "settings error: {msg}"),
            Self::Migration(msg) => write!(f, "migration error: {msg}"),
            Self::Path { path, message } => {
                write!(f, "{message}: {}", path.display())
            }
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Sqlite(e) => Some(e),
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<rusqlite::Error> for Error {
    fn from(value: rusqlite::Error) -> Self {
        Self::Sqlite(value)
    }
}

impl From<std::io::Error> for Error {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

/// Convenient result alias for this crate.
pub type Result<T> = std::result::Result<T, Error>;
