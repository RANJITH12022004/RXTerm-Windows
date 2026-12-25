//! Schema, pragma, FTS5, cascade, and WAL smoke tests.

use std::collections::HashSet;

use rx_history::{open, open_readonly, CommandSource, LearningSettings};
use tempfile::TempDir;

fn temp_db() -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().expect("tempdir");
    let path = dir.path().join("rxterm.db");
    (dir, path)
}

#[test]
fn fresh_open_creates_tables_indexes_fts_and_version_1() {
    let (_dir, path) = temp_db();
    let db = open(&path).expect("open");
    assert!(db.is_writable());
    assert_eq!(db.version(), 1);
    assert_eq!(rx_history::schema_version(), 1);

    let mut stmt = db
        .conn()
        .prepare(
            "SELECT name, type FROM sqlite_master WHERE name NOT LIKE 'sqlite_%' ORDER BY name",
        )
        .unwrap();
    let objects: Vec<(String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();

    let tables: HashSet<_> = objects
        .iter()
        .filter(|(_, t)| t == "table")
        .map(|(n, _)| n.as_str())
        .collect();
    for expected in [
        "sessions",
        "commands",
        "command_stats",
        "transitions",
        "suggestion_feedback",
        "snippets",
        "learning_exclusions",
        "redaction_audit",
        "schema_version",
        "learning_settings",
        "command_outputs",
    ] {
        assert!(tables.contains(expected), "missing table {expected}");
    }
    assert!(
        !tables.contains("redaction_state"),
        "redaction_state must wait for rx-redact hook"
    );

    let indexes: HashSet<_> = objects
        .iter()
        .filter(|(_, t)| t == "index")
        .map(|(n, _)| n.as_str())
        .collect();
    for expected in [
        "idx_commands_norm",
        "idx_commands_time",
        "idx_commands_project",
    ] {
        assert!(indexes.contains(expected), "missing index {expected}");
    }

    let fts: i64 = db
        .conn()
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'commands_fts'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(fts, 1);

    // Decided columns present.
    let cols: HashSet<String> = db
        .conn()
        .prepare("PRAGMA table_info(commands)")
        .unwrap()
        .query_map([], |r| r.get::<_, String>(1))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    for col in [
        "git_commit",
        "git_dirty",
        "prompt_line",
        "output_start_line",
        "output_end_line",
        "shell_version",
        "line_generation",
        "excluded",
    ] {
        assert!(cols.contains(col), "missing column commands.{col}");
    }

    assert_eq!(db.settings().unwrap(), LearningSettings::default());
}

#[test]
fn pragmas_match_required_values() {
    let (_dir, path) = temp_db();
    let db = open(&path).unwrap();
    let p = db.pragmas().unwrap();
    assert_eq!(p.journal_mode, "wal");
    assert_eq!(p.busy_timeout, 5000);
    assert_eq!(p.synchronous, 1, "NORMAL");
    assert_eq!(p.foreign_keys, 1);
    assert_eq!(p.auto_vacuum, 2, "INCREMENTAL");
}

#[test]
fn fts5_external_content_match_works() {
    let (_dir, path) = temp_db();
    let db = open(&path).unwrap();
    let conn = db.conn();

    conn.execute(
        "INSERT INTO sessions (id, started_at, shell) VALUES ('s1', 1, 'pwsh')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO commands (session_id, seq, command, normalized, started_at, source)
         VALUES ('s1', 1, 'git push', 'git push', 1, 'typed')",
        [],
    )
    .unwrap();
    let id: i64 = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO commands_fts(rowid, normalized) VALUES (?1, 'git push')",
        [id],
    )
    .unwrap();

    let hit: String = conn
        .query_row(
            "SELECT c.normalized FROM commands_fts f
             JOIN commands c ON c.id = f.rowid
             WHERE commands_fts MATCH 'git'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(hit, "git push");
    assert_eq!(CommandSource::parse("typed"), Some(CommandSource::Typed));
}

#[test]
fn reopen_is_idempotent() {
    let (_dir, path) = temp_db();
    let v1 = open(&path).unwrap().version();
    let db2 = open(&path).unwrap();
    assert_eq!(db2.version(), v1);
    assert_eq!(db2.version(), 1);

    let count: i64 = db2
        .conn()
        .query_row("SELECT COUNT(*) FROM schema_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn deleting_command_cascades_to_outputs() {
    let (_dir, path) = temp_db();
    let db = open(&path).unwrap();
    let conn = db.conn();

    conn.execute("INSERT INTO sessions (id, started_at) VALUES ('s1', 1)", [])
        .unwrap();
    conn.execute(
        "INSERT INTO commands (session_id, seq, command, normalized, started_at)
         VALUES ('s1', 1, 'echo hi', 'echo hi', 1)",
        [],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO command_outputs (command_id, text, stored_bytes, total_bytes)
         VALUES (?1, 'hi', 2, 2)",
        [id],
    )
    .unwrap();

    conn.execute("DELETE FROM commands WHERE id = ?1", [id])
        .unwrap();
    let left: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM command_outputs WHERE command_id = ?1",
            [id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn wal_reader_sees_committed_rows_while_writer_holds_txn() {
    let (_dir, path) = temp_db();
    let mut writer = open(&path).unwrap();
    {
        let conn = writer.conn_mut().unwrap();
        conn.execute("INSERT INTO sessions (id, started_at) VALUES ('s1', 1)", [])
            .unwrap();
        conn.execute(
            "INSERT INTO commands (session_id, seq, command, normalized, started_at)
             VALUES ('s1', 1, 'ls', 'ls', 1)",
            [],
        )
        .unwrap();
    }

    // Open reader, then hold an uncommitted writer transaction.
    let reader = open_readonly(&path).unwrap();
    let tx = writer.conn_mut().unwrap().transaction().unwrap();
    tx.execute(
        "INSERT INTO commands (session_id, seq, command, normalized, started_at)
         VALUES ('s1', 2, 'pwd', 'pwd', 2)",
        [],
    )
    .unwrap();

    let committed: i64 = reader
        .query_row("SELECT COUNT(*) FROM commands", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        committed, 1,
        "reader should see only committed rows under WAL"
    );

    tx.commit().unwrap();

    let after: i64 = reader
        .query_row("SELECT COUNT(*) FROM commands", [], |r| r.get(0))
        .unwrap();
    assert_eq!(after, 2);
}

#[test]
fn source_check_rejects_invalid_values() {
    let (_dir, path) = temp_db();
    let db = open(&path).unwrap();
    db.conn()
        .execute("INSERT INTO sessions (id, started_at) VALUES ('s1', 1)", [])
        .unwrap();
    let err = db
        .conn()
        .execute(
            "INSERT INTO commands (session_id, seq, command, normalized, started_at, source)
             VALUES ('s1', 1, 'x', 'x', 1, 'injected')",
            [],
        )
        .unwrap_err();
    assert!(err.to_string().contains("CHECK") || err.to_string().contains("constraint"));
}
