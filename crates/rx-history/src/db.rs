//! Open / create the shared history SQLite database.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use crate::error::{Error, Result};
use crate::migrate::{
    self, apply_pending, backup_before_migrate, collect_migrations, current_version, max_version,
    Migration, MigrationHook,
};
use crate::settings::{self, LearningSettings, SettingKey};

/// Canonical command `source` values (§10c.27).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandSource {
    /// Typed at the prompt.
    Typed,
    /// Pasted into the prompt.
    Paste,
    /// Accepted from a suggestion.
    Suggestion,
    /// Inserted from a snippet.
    Snippet,
    /// Produced by natural-language → command.
    Nl,
    /// Re-run from history.
    Rerun,
    /// Source unknown (includes legacy `injected`).
    Unknown,
}

impl CommandSource {
    /// Wire string stored in SQLite / RXS.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Typed => "typed",
            Self::Paste => "paste",
            Self::Suggestion => "suggestion",
            Self::Snippet => "snippet",
            Self::Nl => "nl",
            Self::Rerun => "rerun",
            Self::Unknown => "unknown",
        }
    }

    /// Parse a wire value.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "typed" => Some(Self::Typed),
            "paste" => Some(Self::Paste),
            "suggestion" => Some(Self::Suggestion),
            "snippet" => Some(Self::Snippet),
            "nl" => Some(Self::Nl),
            "rerun" => Some(Self::Rerun),
            "unknown" => Some(Self::Unknown),
            _ => None,
        }
    }
}

/// Options for [`open_with`].
#[derive(Default)]
pub struct OpenOptions {
    hooks: Vec<Box<dyn MigrationHook>>,
}

impl OpenOptions {
    /// Empty options (built-in migrations only).
    pub fn new() -> Self {
        Self::default()
    }

    /// Register an extra migration provider (e.g. from `rx-redact`).
    pub fn with_hook(mut self, hook: impl MigrationHook + 'static) -> Self {
        self.hooks.push(Box::new(hook));
        self
    }

    /// Register a one-off list of migrations (tests / callers without a hook type).
    pub fn with_migrations(mut self, migrations: Vec<Migration>) -> Self {
        struct List(Vec<Migration>);
        impl MigrationHook for List {
            fn migrations(&self) -> Vec<Migration> {
                self.0.clone()
            }
        }
        self.hooks.push(Box::new(List(migrations)));
        self
    }
}

/// Open connection to `<data>/rxterm.db` (or any path), with pragmas and migrations.
pub struct HistoryDb {
    conn: Connection,
    path: PathBuf,
    /// False when the on-disk schema is newer than this process.
    writable: bool,
    /// Effective schema version after open (DB version when read-only/newer).
    version: i64,
}

impl HistoryDb {
    /// Path of the open database file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether writes are allowed.
    pub fn is_writable(&self) -> bool {
        self.writable
    }

    /// Schema version of this connection.
    pub fn version(&self) -> i64 {
        self.version
    }

    /// Borrow the underlying connection (read or write depending on [`Self::is_writable`]).
    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    /// Mutable borrow for write transactions. Errors if read-only.
    pub fn conn_mut(&mut self) -> Result<&mut Connection> {
        if !self.writable {
            return Err(Error::ReadOnly);
        }
        Ok(&mut self.conn)
    }

    /// Load typed learning settings.
    pub fn settings(&self) -> Result<LearningSettings> {
        settings::load(&self.conn)
    }

    /// Set one learning setting by typed key.
    pub fn set_setting(&self, key: SettingKey, value: &str) -> Result<()> {
        if !self.writable {
            return Err(Error::ReadOnly);
        }
        settings::set(&self.conn, key, value)
    }

    /// Set one learning setting by wire key string (rejects unknowns).
    pub fn set_setting_str(&self, key: &str, value: &str) -> Result<()> {
        if !self.writable {
            return Err(Error::ReadOnly);
        }
        settings::set_str(&self.conn, key, value)
    }

    /// Read one setting as a raw string.
    pub fn get_setting(&self, key: SettingKey) -> Result<String> {
        settings::get(&self.conn, key)
    }

    /// Read pragma values used by tests and diagnostics.
    pub fn pragmas(&self) -> Result<PragmaState> {
        Ok(PragmaState {
            journal_mode: self
                .conn
                .query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))?
                .to_lowercase(),
            busy_timeout: self
                .conn
                .query_row("PRAGMA busy_timeout", [], |r| r.get(0))?,
            synchronous: self
                .conn
                .query_row("PRAGMA synchronous", [], |r| r.get(0))?,
            foreign_keys: self
                .conn
                .query_row("PRAGMA foreign_keys", [], |r| r.get(0))?,
            auto_vacuum: self
                .conn
                .query_row("PRAGMA auto_vacuum", [], |r| r.get(0))?,
        })
    }
}

/// Snapshot of required pragmas after open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PragmaState {
    /// Expected `"wal"`.
    pub journal_mode: String,
    /// Expected `5000`.
    pub busy_timeout: i64,
    /// Expected `1` (`NORMAL`).
    pub synchronous: i64,
    /// Expected `1` (ON).
    pub foreign_keys: i64,
    /// Expected `2` (`INCREMENTAL`).
    pub auto_vacuum: i64,
}

/// Open or create the history DB at `path` with built-in migrations only.
pub fn open(path: impl AsRef<Path>) -> Result<HistoryDb> {
    open_with(path, OpenOptions::new())
}

/// Open or create the history DB with optional migration hooks.
pub fn open_with(path: impl AsRef<Path>, options: OpenOptions) -> Result<HistoryDb> {
    let path = path.as_ref().to_path_buf();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let migrations = collect_migrations(&options.hooks)?;
    let app_version = max_version(&migrations);

    let is_new = !path.exists();
    let mut conn = Connection::open(&path)?;
    apply_file_permissions(&path)?;

    // auto_vacuum must be set before any tables exist.
    if is_new || migrate::current_version(&conn)? == 0 {
        // Only safe when the DB has no user tables yet.
        let table_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type IN ('table','view') \
             AND name NOT LIKE 'sqlite_%'",
            [],
            |r| r.get(0),
        )?;
        if table_count == 0 {
            conn.pragma_update(None, "auto_vacuum", "INCREMENTAL")?;
        }
    }

    apply_runtime_pragmas(&conn)?;

    let db_version = current_version(&conn)?;

    if db_version > app_version {
        // Refuse writes: reopen read-only semantics via query_only.
        conn.pragma_update(None, "query_only", true)?;
        return Ok(HistoryDb {
            conn,
            path,
            writable: false,
            version: db_version,
        });
    }

    if db_version < app_version {
        // Backup existing file before applying migrations (skip pure empty create).
        if !is_new && path.exists() {
            // Checkpoint so the main file is consistent enough to copy.
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
            backup_before_migrate(&path, db_version)?;
        }
        apply_pending(&mut conn, &migrations)?;
        // Re-assert pragmas after migration (journal_mode especially).
        apply_runtime_pragmas(&conn)?;
    }

    settings::ensure_defaults(&conn)?;

    let version = current_version(&conn)?;
    Ok(HistoryDb {
        conn,
        path,
        writable: true,
        version,
    })
}

fn apply_runtime_pragmas(conn: &Connection) -> Result<()> {
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "busy_timeout", 5000i64)?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "foreign_keys", true)?;
    Ok(())
}

fn apply_file_permissions(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o600);
        std::fs::set_permissions(path, perms)?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        // Windows: rely on the per-user %LOCALAPPDATA% ACL.
    }
    Ok(())
}

/// Open a second read-only connection to an existing DB path (WAL readers).
pub fn open_readonly(path: impl AsRef<Path>) -> Result<Connection> {
    let conn = Connection::open_with_flags(path.as_ref(), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    conn.pragma_update(None, "busy_timeout", 5000i64)?;
    conn.pragma_update(None, "foreign_keys", true)?;
    Ok(conn)
}
