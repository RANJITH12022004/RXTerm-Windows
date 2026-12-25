//! RXTerm command history and learning store.
//!
//! This crate owns the shared SQLite database (`rxterm.db`): schema, migrations,
//! and typed learning settings. The writer thread, redaction, and ranking land
//! in later PRs.

#![deny(missing_docs)]

mod db;
mod error;
mod migrate;
mod settings;

pub use db::{open, open_readonly, open_with, CommandSource, HistoryDb, OpenOptions, PragmaState};
pub use error::{Error, Result};
pub use migrate::{backup_path, builtin_migrations, schema_version, Migration, MigrationHook};
pub use settings::{LearningSettings, SettingKey};

/// Crate name used by the desktop workspace link smoke check.
pub fn crate_name() -> &'static str {
    "rx-history"
}
