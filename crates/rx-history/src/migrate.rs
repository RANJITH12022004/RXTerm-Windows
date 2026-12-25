//! Forward-only SQL migrations keyed on `schema_version`.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;

use crate::error::{Error, Result};

/// One numbered, forward-only migration.
#[derive(Clone, Debug)]
pub struct Migration {
    /// Monotonic version number (1, 2, …). Must be unique across built-ins and hooks.
    pub version: i64,
    /// Short name for diagnostics (e.g. `"init"`, `"redaction_index"`).
    pub name: &'static str,
    /// Full SQL script applied inside one transaction.
    pub sql: &'static str,
}

/// Hook for other crates (e.g. `rx-redact`) to contribute migrations in the
/// same `schema_version` sequence.
pub trait MigrationHook: Send + Sync {
    /// Extra migrations to merge with the built-in set.
    fn migrations(&self) -> Vec<Migration>;
}

/// Built-in migrations shipped with `rx-history`.
pub fn builtin_migrations() -> Vec<Migration> {
    vec![Migration {
        version: 1,
        name: "init",
        sql: include_str!("../migrations/0001_init.sql"),
    }]
}

/// Highest built-in schema version (ignores hooks).
pub fn schema_version() -> i64 {
    builtin_migrations()
        .into_iter()
        .map(|m| m.version)
        .max()
        .unwrap_or(0)
}

/// Merge built-in and hooked migrations, sorted by version.
///
/// Fails on duplicate version numbers.
pub fn collect_migrations(hooks: &[Box<dyn MigrationHook>]) -> Result<Vec<Migration>> {
    let mut all = builtin_migrations();
    for hook in hooks {
        all.extend(hook.migrations());
    }
    all.sort_by_key(|m| m.version);

    let mut seen = std::collections::HashSet::new();
    for m in &all {
        if m.version < 1 {
            return Err(Error::Migration(format!(
                "migration version must be >= 1, got {} ({})",
                m.version, m.name
            )));
        }
        if !seen.insert(m.version) {
            return Err(Error::Migration(format!(
                "duplicate migration version {} ({})",
                m.version, m.name
            )));
        }
    }
    Ok(all)
}

/// Highest version among the given migrations.
pub fn max_version(migrations: &[Migration]) -> i64 {
    migrations.iter().map(|m| m.version).max().unwrap_or(0)
}

/// Current DB schema version, or 0 if `schema_version` is missing/empty.
pub fn current_version(conn: &Connection) -> Result<i64> {
    let exists: bool = conn.query_row(
        "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = 'schema_version'",
        [],
        |row| row.get(0),
    )?;
    if !exists {
        return Ok(0);
    }
    let version: Option<i64> =
        conn.query_row("SELECT MAX(version) FROM schema_version", [], |row| {
            row.get(0)
        })?;
    Ok(version.unwrap_or(0))
}

fn now_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Backup path: `<db_path>.bak-<from_version>`.
pub fn backup_path(db_path: &Path, from_version: i64) -> PathBuf {
    let mut os = db_path.as_os_str().to_owned();
    os.push(format!(".bak-{from_version}"));
    PathBuf::from(os)
}

/// Copy the live DB (and WAL/SHM sidecars if present) before migrating.
pub fn backup_before_migrate(db_path: &Path, from_version: i64) -> Result<PathBuf> {
    let dest = backup_path(db_path, from_version);
    if db_path.exists() {
        std::fs::copy(db_path, &dest).map_err(|e| Error::Path {
            path: dest.clone(),
            message: format!("failed to back up database before migration: {e}"),
        })?;
    }
    // Best-effort sidecar copies; absence is fine for a fresh or checkpointed DB.
    for suffix in ["-wal", "-shm"] {
        let mut src = db_path.as_os_str().to_owned();
        src.push(suffix);
        let src = PathBuf::from(src);
        if src.exists() {
            let mut side = dest.as_os_str().to_owned();
            side.push(suffix);
            let _ = std::fs::copy(&src, PathBuf::from(side));
        }
    }
    Ok(dest)
}

/// Apply every migration with `version > current`, each in its own transaction.
///
/// Caller must back up first when `current > 0` or the file already exists with data.
pub fn apply_pending(conn: &mut Connection, migrations: &[Migration]) -> Result<i64> {
    let mut current = current_version(conn)?;
    let applied_at = now_epoch_ms();

    for m in migrations {
        if m.version <= current {
            continue;
        }
        if m.version != current + 1 {
            return Err(Error::Migration(format!(
                "gap in migration sequence: have {current}, next is {} ({})",
                m.version, m.name
            )));
        }

        let tx = conn.transaction()?;
        tx.execute_batch(m.sql)?;
        tx.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![m.version, applied_at],
        )?;
        tx.commit()?;
        current = m.version;
    }

    Ok(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ExtraHook;

    impl MigrationHook for ExtraHook {
        fn migrations(&self) -> Vec<Migration> {
            vec![Migration {
                version: 2,
                name: "test_extra",
                sql: "CREATE TABLE hook_probe (id INTEGER PRIMARY KEY);",
            }]
        }
    }

    #[test]
    fn collect_merges_hook_migrations() {
        let hooks: Vec<Box<dyn MigrationHook>> = vec![Box::new(ExtraHook)];
        let all = collect_migrations(&hooks).unwrap();
        assert_eq!(
            all.iter().map(|m| m.version).collect::<Vec<_>>(),
            vec![1, 2]
        );
    }

    #[test]
    fn duplicate_versions_rejected() {
        struct Dup;
        impl MigrationHook for Dup {
            fn migrations(&self) -> Vec<Migration> {
                vec![Migration {
                    version: 1,
                    name: "dup",
                    sql: "SELECT 1;",
                }]
            }
        }
        let hooks: Vec<Box<dyn MigrationHook>> = vec![Box::new(Dup)];
        let err = collect_migrations(&hooks).unwrap_err();
        assert!(matches!(err, Error::Migration(_)));
    }
}
