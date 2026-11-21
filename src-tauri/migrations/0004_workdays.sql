CREATE TABLE workday_overrides (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    date TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('holiday', 'overtime')),
    reason TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(date, kind)
);

CREATE INDEX idx_workday_overrides_date ON workday_overrides(date);

INSERT OR IGNORE INTO settings (key, value, updated_at)
SELECT 'workday_weekdays', weekdays, updated_at FROM reminder_rules WHERE kind = 'daily';
