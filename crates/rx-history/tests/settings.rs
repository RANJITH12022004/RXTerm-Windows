//! Typed learning_settings get/set and unknown-key rejection.

use rx_history::{open, Error, LearningSettings, SettingKey};
use tempfile::TempDir;

fn temp_db() -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().expect("tempdir");
    let path = dir.path().join("rxterm.db");
    (dir, path)
}

#[test]
fn defaults_present_on_first_open() {
    let (_dir, path) = temp_db();
    let db = open(&path).unwrap();
    assert_eq!(db.settings().unwrap(), LearningSettings::default());
    assert_eq!(db.get_setting(SettingKey::CommandLogEnabled).unwrap(), "1");
    assert_eq!(db.get_setting(SettingKey::LearningPaused).unwrap(), "0");
    assert_eq!(db.get_setting(SettingKey::RetentionDays).unwrap(), "365");
    assert_eq!(
        db.get_setting(SettingKey::RetentionCommands).unwrap(),
        "100000"
    );
    assert_eq!(db.get_setting(SettingKey::OutputBudgetMib).unwrap(), "256");
}

#[test]
fn set_get_round_trip() {
    let (_dir, path) = temp_db();
    let db = open(&path).unwrap();

    db.set_setting(SettingKey::CommandLogEnabled, "0").unwrap();
    db.set_setting(SettingKey::LearningPaused, "1").unwrap();
    db.set_setting(SettingKey::RetentionDays, "30").unwrap();
    db.set_setting(SettingKey::RetentionCommands, "5000")
        .unwrap();
    db.set_setting(SettingKey::OutputBudgetMib, "64").unwrap();

    let s = db.settings().unwrap();
    assert!(!s.command_log_enabled);
    assert!(s.learning_paused);
    assert_eq!(s.retention_days, 30);
    assert_eq!(s.retention_commands, 5000);
    assert_eq!(s.output_budget_mib, 64);

    // Persist across reopen.
    drop(db);
    let db = open(&path).unwrap();
    let s = db.settings().unwrap();
    assert!(!s.command_log_enabled);
    assert!(s.learning_paused);
    assert_eq!(s.retention_days, 30);
}

#[test]
fn unknown_keys_rejected() {
    let (_dir, path) = temp_db();
    let db = open(&path).unwrap();
    let err = db.set_setting_str("not.a.real.key", "1").unwrap_err();
    assert!(matches!(err, Error::Settings(_)));
    assert!(SettingKey::parse("telemetry.enabled").is_err());
}
