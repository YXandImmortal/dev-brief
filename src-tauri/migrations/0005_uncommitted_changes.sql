CREATE TABLE uncommitted_change_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    report_date TEXT NOT NULL,
    scanned_at TEXT NOT NULL,
    test_status TEXT NOT NULL DEFAULT 'untested'
        CHECK (test_status IN ('untested', 'pending', 'passed')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(repository_id, report_date)
);

CREATE INDEX idx_uncommitted_snapshots_date ON uncommitted_change_snapshots(report_date);

CREATE TABLE uncommitted_change_files (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    snapshot_id INTEGER NOT NULL REFERENCES uncommitted_change_snapshots(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    change_kind TEXT NOT NULL CHECK (change_kind IN ('added', 'modified', 'deleted', 'renamed', 'untracked', 'conflicted')),
    staged_status TEXT NOT NULL CHECK (staged_status IN ('staged', 'unstaged', 'untracked', 'mixed', 'conflicted')),
    added_lines INTEGER NOT NULL DEFAULT 0,
    deleted_lines INTEGER NOT NULL DEFAULT 0,
    is_binary INTEGER NOT NULL DEFAULT 0 CHECK (is_binary IN (0, 1)),
    is_sensitive INTEGER NOT NULL DEFAULT 0 CHECK (is_sensitive IN (0, 1)),
    selected INTEGER NOT NULL DEFAULT 1 CHECK (selected IN (0, 1)),
    include_in_prompt INTEGER NOT NULL DEFAULT 0 CHECK (include_in_prompt IN (0, 1)),
    is_current INTEGER NOT NULL DEFAULT 1 CHECK (is_current IN (0, 1)),
    snippet TEXT,
    snippet_hash TEXT,
    content_hash TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(snapshot_id, path, change_kind)
);

CREATE INDEX idx_uncommitted_files_snapshot ON uncommitted_change_files(snapshot_id);

CREATE TABLE daily_report_uncommitted_files (
    daily_report_id INTEGER NOT NULL REFERENCES daily_reports(id) ON DELETE CASCADE,
    uncommitted_file_id INTEGER NOT NULL REFERENCES uncommitted_change_files(id) ON DELETE CASCADE,
    PRIMARY KEY (daily_report_id, uncommitted_file_id)
);
