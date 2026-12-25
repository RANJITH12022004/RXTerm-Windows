//! Typed accessors for the `learning_settings` table.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Known setting keys stored in `learning_settings`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingKey {
    /// `command_log.enabled` — default on (`"1"`).
    CommandLogEnabled,
    /// `learning.paused` — default off (`"0"`).
    LearningPaused,
    /// `retention.days` — default `"365"`.
    RetentionDays,
    /// `retention.commands` — default `"100000"`.
    RetentionCommands,
    /// `output.budget_mib` — default `"256"`.
    OutputBudgetMib,
}

impl SettingKey {
    /// Wire key string stored in SQLite.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CommandLogEnabled => "command_log.enabled",
            Self::LearningPaused => "learning.paused",
            Self::RetentionDays => "retention.days",
            Self::RetentionCommands => "retention.commands",
            Self::OutputBudgetMib => "output.budget_mib",
        }
    }

    /// Parse a wire key, rejecting unknowns.
    pub fn parse(key: &str) -> Result<Self> {
        match key {
            "command_log.enabled" => Ok(Self::CommandLogEnabled),
            "learning.paused" => Ok(Self::LearningPaused),
            "retention.days" => Ok(Self::RetentionDays),
            "retention.commands" => Ok(Self::RetentionCommands),
            "output.budget_mib" => Ok(Self::OutputBudgetMib),
            other => Err(Error::Settings(format!("unknown setting key: {other}"))),
        }
    }

    fn default_value(self) -> &'static str {
        match self {
            Self::CommandLogEnabled => "1",
            Self::LearningPaused => "0",
            Self::RetentionDays => "365",
            Self::RetentionCommands => "100000",
            Self::OutputBudgetMib => "256",
        }
    }

    fn all() -> [Self; 5] {
        [
            Self::CommandLogEnabled,
            Self::LearningPaused,
            Self::RetentionDays,
            Self::RetentionCommands,
            Self::OutputBudgetMib,
        ]
    }
}

/// Snapshot of all typed learning settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearningSettings {
    /// When false, no command rows or outputs are written.
    pub command_log_enabled: bool,
    /// When true, the log still records but ranking ignores new data.
    pub learning_paused: bool,
    /// Retain commands for this many days (or until the count cap).
    pub retention_days: u32,
    /// Retain at most this many command rows.
    pub retention_commands: u32,
    /// Total stored-output budget in MiB.
    pub output_budget_mib: u32,
}

impl Default for LearningSettings {
    fn default() -> Self {
        Self {
            command_log_enabled: true,
            learning_paused: false,
            retention_days: 365,
            retention_commands: 100_000,
            output_budget_mib: 256,
        }
    }
}

/// Insert default rows for any missing known keys.
pub fn ensure_defaults(conn: &Connection) -> Result<()> {
    for key in SettingKey::all() {
        conn.execute(
            "INSERT OR IGNORE INTO learning_settings (key, value) VALUES (?1, ?2)",
            rusqlite::params![key.as_str(), key.default_value()],
        )?;
    }
    Ok(())
}

/// Load all typed settings (unknown DB keys are ignored).
pub fn load(conn: &Connection) -> Result<LearningSettings> {
    let mut out = LearningSettings::default();
    let mut stmt = conn.prepare("SELECT key, value FROM learning_settings")?;
    let rows = stmt.query_map([], |row| {
        let key: String = row.get(0)?;
        let value: String = row.get(1)?;
        Ok((key, value))
    })?;

    for row in rows {
        let (key, value) = row?;
        let Ok(parsed) = SettingKey::parse(&key) else {
            continue;
        };
        apply_value(&mut out, parsed, &value)?;
    }
    Ok(out)
}

fn apply_value(out: &mut LearningSettings, key: SettingKey, value: &str) -> Result<()> {
    match key {
        SettingKey::CommandLogEnabled => {
            out.command_log_enabled = parse_bool(value, key)?;
        }
        SettingKey::LearningPaused => {
            out.learning_paused = parse_bool(value, key)?;
        }
        SettingKey::RetentionDays => {
            out.retention_days = parse_u32(value, key)?;
        }
        SettingKey::RetentionCommands => {
            out.retention_commands = parse_u32(value, key)?;
        }
        SettingKey::OutputBudgetMib => {
            out.output_budget_mib = parse_u32(value, key)?;
        }
    }
    Ok(())
}

fn parse_bool(value: &str, key: SettingKey) -> Result<bool> {
    match value {
        "1" | "true" | "TRUE" => Ok(true),
        "0" | "false" | "FALSE" => Ok(false),
        other => Err(Error::Settings(format!(
            "invalid bool for {}: {other}",
            key.as_str()
        ))),
    }
}

fn parse_u32(value: &str, key: SettingKey) -> Result<u32> {
    value
        .parse::<u32>()
        .map_err(|_| Error::Settings(format!("invalid integer for {}: {value}", key.as_str())))
}

/// Set one known key. Rejects unknown keys.
pub fn set(conn: &Connection, key: SettingKey, value: &str) -> Result<()> {
    validate_value(key, value)?;
    conn.execute(
        "INSERT INTO learning_settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        rusqlite::params![key.as_str(), value],
    )?;
    Ok(())
}

/// Set a key by wire string (rejects unknowns).
pub fn set_str(conn: &Connection, key: &str, value: &str) -> Result<()> {
    let key = SettingKey::parse(key)?;
    set(conn, key, value)
}

/// Get one known key as a raw string.
pub fn get(conn: &Connection, key: SettingKey) -> Result<String> {
    let value: Option<String> = conn
        .query_row(
            "SELECT value FROM learning_settings WHERE key = ?1",
            [key.as_str()],
            |row| row.get(0),
        )
        .optional()?;
    Ok(value.unwrap_or_else(|| key.default_value().to_string()))
}

fn validate_value(key: SettingKey, value: &str) -> Result<()> {
    match key {
        SettingKey::CommandLogEnabled | SettingKey::LearningPaused => {
            parse_bool(value, key).map(|_| ())
        }
        SettingKey::RetentionDays | SettingKey::RetentionCommands | SettingKey::OutputBudgetMib => {
            parse_u32(value, key).map(|_| ())
        }
    }
}
