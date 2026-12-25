-- RXTerm learning / command-log schema (v1).
-- Decisions: §10.7, §10c.23–28, §10d.35–40.
-- Omits redaction_state / redaction_index (rx-redact registers via migration hook).

CREATE TABLE sessions (
  id TEXT PRIMARY KEY,
  started_at INTEGER NOT NULL, -- epoch ms wall clock (PTY reader arrival stamp)
  ended_at INTEGER,            -- epoch ms wall clock (PTY reader arrival stamp)
  shell TEXT,
  shell_version TEXT,
  host_kind TEXT,
  profile TEXT
);

CREATE TABLE commands (
  id INTEGER PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES sessions(id),
  tab_id TEXT,
  seq INTEGER NOT NULL,
  command TEXT NOT NULL,
  normalized TEXT NOT NULL,
  argv0 TEXT,
  cwd TEXT,
  project_root TEXT,
  git_branch TEXT,
  shell TEXT,
  shell_version TEXT,          -- §10d: nullable shell version at command time
  host_kind TEXT,
  remote_host TEXT,
  started_at INTEGER NOT NULL, -- epoch ms wall clock (PTY reader arrival stamp)
  ended_at INTEGER,            -- epoch ms wall clock (PTY reader arrival stamp)
  duration_ms INTEGER,
  exit_code INTEGER,
  prev_command_id INTEGER REFERENCES commands(id),
  source TEXT CHECK (
    source IS NULL OR source IN (
      'typed', 'paste', 'suggestion', 'snippet', 'nl', 'rerun', 'unknown'
    )
  ),
  confidence TEXT NOT NULL DEFAULT 'high',
  contains_secret INTEGER NOT NULL DEFAULT 0,
  -- excluded=1: user marked "don't learn" after the fact. Row stays for history
  -- and bug capture but is left out of ranking. Default 0 (§10d).
  excluded INTEGER NOT NULL DEFAULT 0,
  git_commit TEXT,
  git_dirty INTEGER,
  prompt_line INTEGER,
  output_start_line INTEGER,
  output_end_line INTEGER,
  -- VT generation number when the line anchors were taken (§10d).
  line_generation INTEGER
);

CREATE INDEX idx_commands_norm ON commands(normalized);
CREATE INDEX idx_commands_time ON commands(started_at);
CREATE INDEX idx_commands_project ON commands(project_root, started_at);

CREATE VIRTUAL TABLE commands_fts USING fts5(
  normalized,
  content='commands',
  content_rowid='id',
  tokenize='unicode61'
);

CREATE TABLE command_stats (
  normalized TEXT NOT NULL,
  scope_kind TEXT NOT NULL,
  scope_value TEXT NOT NULL DEFAULT '',
  count INTEGER NOT NULL,
  success_count INTEGER NOT NULL,
  fail_count INTEGER NOT NULL,
  last_used INTEGER NOT NULL,
  frecency REAL NOT NULL,
  PRIMARY KEY (normalized, scope_kind, scope_value)
);

CREATE TABLE transitions (
  prev_normalized TEXT NOT NULL,
  next_normalized TEXT NOT NULL,
  scope_kind TEXT NOT NULL DEFAULT 'global',
  scope_value TEXT NOT NULL DEFAULT '',
  count INTEGER NOT NULL,
  last_seen INTEGER NOT NULL,
  PRIMARY KEY (prev_normalized, next_normalized, scope_kind, scope_value)
);

CREATE TABLE suggestion_feedback (
  id INTEGER PRIMARY KEY,
  shown_at INTEGER NOT NULL, -- epoch ms wall clock
  prefix TEXT,
  suggestion TEXT NOT NULL,
  source TEXT,
  outcome TEXT NOT NULL,
  project_root TEXT
);

CREATE TABLE snippets (
  id INTEGER PRIMARY KEY,
  title TEXT NOT NULL,
  command TEXT NOT NULL,
  description TEXT,
  tags TEXT,
  created_at INTEGER NOT NULL -- epoch ms wall clock
);

CREATE TABLE learning_exclusions (
  kind TEXT NOT NULL,
  value TEXT NOT NULL,
  PRIMARY KEY (kind, value)
);

CREATE TABLE redaction_audit (
  export_id TEXT PRIMARY KEY,
  created_at INTEGER NOT NULL, -- epoch ms wall clock
  policy TEXT,
  counts_json TEXT,
  reviewed INTEGER
);

CREATE TABLE schema_version (
  version INTEGER PRIMARY KEY,
  applied_at INTEGER NOT NULL -- epoch ms wall clock
);

CREATE TABLE learning_settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE command_outputs (
  command_id INTEGER PRIMARY KEY REFERENCES commands(id) ON DELETE CASCADE,
  text TEXT,
  output_kind TEXT NOT NULL DEFAULT 'text',
  stored_bytes INTEGER NOT NULL DEFAULT 0,
  total_bytes INTEGER NOT NULL DEFAULT 0,
  total_lines INTEGER NOT NULL DEFAULT 0,
  head_lines INTEGER NOT NULL DEFAULT 0,
  tail_lines INTEGER NOT NULL DEFAULT 0,
  omitted_lines INTEGER NOT NULL DEFAULT 0,
  omitted_bytes INTEGER NOT NULL DEFAULT 0,
  truncated INTEGER NOT NULL DEFAULT 0,
  dropped_reason TEXT
);
