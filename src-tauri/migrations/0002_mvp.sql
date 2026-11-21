ALTER TABLE daily_reports ADD COLUMN input_materials TEXT NOT NULL DEFAULT '{}';
ALTER TABLE daily_reports ADD COLUMN model_generated_at TEXT;

CREATE TABLE repositories (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    path TEXT NOT NULL UNIQUE,
    alias TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE author_identities (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    email TEXT NOT NULL,
    username TEXT NOT NULL DEFAULT '',
    aliases TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(email, username)
);

CREATE TABLE commits (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    commit_hash TEXT NOT NULL,
    author_name TEXT NOT NULL,
    author_email TEXT NOT NULL,
    committer_name TEXT NOT NULL,
    committer_email TEXT NOT NULL,
    committed_at TEXT NOT NULL,
    report_date TEXT NOT NULL,
    subject TEXT NOT NULL,
    body TEXT NOT NULL,
    is_merge INTEGER NOT NULL DEFAULT 0 CHECK (is_merge IN (0, 1)),
    branches TEXT NOT NULL DEFAULT '[]',
    scanned_at TEXT NOT NULL,
    UNIQUE(repository_id, commit_hash)
);

CREATE INDEX idx_commits_report_date ON commits(report_date);
CREATE INDEX idx_commits_hash ON commits(commit_hash);

CREATE TABLE daily_report_commits (
    daily_report_id INTEGER NOT NULL REFERENCES daily_reports(id) ON DELETE CASCADE,
    commit_id INTEGER NOT NULL REFERENCES commits(id) ON DELETE CASCADE,
    PRIMARY KEY (daily_report_id, commit_id)
);

CREATE TABLE weekly_reports (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL CHECK (kind IN ('company', 'school')),
    week_start TEXT NOT NULL,
    week_end TEXT NOT NULL,
    manual_input TEXT NOT NULL DEFAULT '',
    next_week_plan TEXT NOT NULL DEFAULT '',
    content TEXT NOT NULL DEFAULT '',
    model_raw_output TEXT,
    model_name TEXT,
    prompt_snapshot TEXT,
    input_materials TEXT NOT NULL DEFAULT '{}',
    model_generated_at TEXT,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'archived')),
    source_signature TEXT NOT NULL DEFAULT '',
    stale INTEGER NOT NULL DEFAULT 0 CHECK (stale IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    archived_at TEXT,
    UNIQUE(kind, week_start)
);

CREATE TABLE weekly_report_days (
    weekly_report_id INTEGER NOT NULL REFERENCES weekly_reports(id) ON DELETE CASCADE,
    daily_report_id INTEGER NOT NULL REFERENCES daily_reports(id) ON DELETE CASCADE,
    PRIMARY KEY (weekly_report_id, daily_report_id)
);

CREATE TABLE prompt_templates (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL CHECK (kind IN ('daily', 'company', 'school')),
    name TEXT NOT NULL,
    content TEXT NOT NULL,
    version INTEGER NOT NULL,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(kind, version)
);

CREATE TABLE report_versions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    report_type TEXT NOT NULL CHECK (report_type IN ('daily', 'company', 'school')),
    report_id INTEGER NOT NULL,
    content TEXT NOT NULL,
    model_raw_output TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX idx_report_versions_report ON report_versions(report_type, report_id, id);

CREATE TABLE reminder_rules (
    kind TEXT PRIMARY KEY CHECK (kind IN ('daily', 'company', 'school')),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    weekdays TEXT NOT NULL,
    time_of_day TEXT NOT NULL,
    advance_minutes INTEGER NOT NULL,
    catch_up INTEGER NOT NULL DEFAULT 1 CHECK (catch_up IN (0, 1)),
    updated_at TEXT NOT NULL
);

CREATE TABLE reminder_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    rule_kind TEXT NOT NULL,
    target_period TEXT NOT NULL,
    scheduled_at TEXT NOT NULL,
    actual_at TEXT,
    action TEXT NOT NULL CHECK (action IN ('sent', 'skipped', 'catch_up', 'failed')),
    detail TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    UNIQUE(rule_kind, target_period, scheduled_at)
);

CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
