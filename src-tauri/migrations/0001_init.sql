CREATE TABLE daily_reports (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    report_date TEXT NOT NULL UNIQUE,
    manual_input TEXT NOT NULL DEFAULT '',
    content TEXT NOT NULL DEFAULT '',
    model_raw_output TEXT,
    model_name TEXT,
    prompt_snapshot TEXT,
    status TEXT NOT NULL DEFAULT 'draft'
        CHECK (status IN ('draft', 'archived')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    archived_at TEXT,
    CHECK (length(report_date) = 10)
);

CREATE INDEX idx_daily_reports_status ON daily_reports(status);
