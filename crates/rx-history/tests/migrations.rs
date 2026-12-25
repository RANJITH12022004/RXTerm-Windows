//! Migration runner behaviour: backup, newer-schema read-only, hooks.

use rx_history::{backup_path, open, open_with, Error, Migration, OpenOptions};
use tempfile::TempDir;

fn temp_db() -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().expect("tempdir");
    let path = dir.path().join("rxterm.db");
    (dir, path)
}

#[test]
fn backup_created_before_second_migration() {
    let (_dir, path) = temp_db();
    let _db = open(&path).unwrap();
    drop(_db);

    let bak = backup_path(&path, 1);
    assert!(!bak.exists(), "no backup until a migration runs");

    let opts = OpenOptions::new().with_migrations(vec![Migration {
        version: 2,
        name: "add_probe",
        sql: "CREATE TABLE migration_probe (id INTEGER PRIMARY KEY);",
    }]);
    let db = open_with(&path, opts).unwrap();
    assert_eq!(db.version(), 2);
    assert!(bak.exists(), "backup {} missing", bak.display());

    let probe: i64 = db
        .conn()
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name = 'migration_probe'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(probe, 1);

    // Reopen without the hook: app version is 1, DB is 2 → read-only.
    let ro = open(&path).unwrap();
    assert!(!ro.is_writable());
    assert_eq!(ro.version(), 2);
    assert!(matches!(
        ro.set_setting_str("learning.paused", "1"),
        Err(Error::ReadOnly)
    ));
}

#[test]
fn newer_schema_opens_read_only_and_refuses_writes() {
    let (_dir, path) = temp_db();
    {
        let db = open(&path).unwrap();
        db.conn()
            .execute(
                "INSERT INTO schema_version (version, applied_at) VALUES (99, 0)",
                [],
            )
            .unwrap();
    }

    let mut db = open(&path).unwrap();
    assert!(!db.is_writable());
    assert_eq!(db.version(), 99);
    assert!(matches!(db.conn_mut(), Err(Error::ReadOnly)));

    // query_only should reject DML
    let err = db
        .conn()
        .execute("INSERT INTO sessions (id, started_at) VALUES ('x', 1)", [])
        .unwrap_err();
    let msg = err.to_string().to_lowercase();
    assert!(
        msg.contains("readonly") || msg.contains("read-only") || msg.contains("query_only"),
        "unexpected error: {msg}"
    );
}
