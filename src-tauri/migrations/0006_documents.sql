CREATE TABLE prompt_templates_with_documents (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL CHECK (kind IN ('daily', 'company', 'school', 'document_summary')),
    name TEXT NOT NULL,
    content TEXT NOT NULL,
    version INTEGER NOT NULL,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(kind, version)
);

INSERT INTO prompt_templates_with_documents (
    id, kind, name, content, version, active, created_at, updated_at
)
SELECT id, kind, name, content, version, active, created_at, updated_at
FROM prompt_templates;

DROP TABLE prompt_templates;
ALTER TABLE prompt_templates_with_documents RENAME TO prompt_templates;

CREATE TABLE documents (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    path TEXT NOT NULL UNIQUE COLLATE NOCASE,
    file_name TEXT NOT NULL,
    extension TEXT NOT NULL CHECK (extension IN ('docx', 'md', 'txt')),
    work_status TEXT NOT NULL DEFAULT 'editing'
        CHECK (work_status IN ('editing', 'review', 'completed')),
    note TEXT NOT NULL DEFAULT '',
    removed INTEGER NOT NULL DEFAULT 0 CHECK (removed IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE document_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    document_id INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    content_hash TEXT NOT NULL,
    extracted_text TEXT,
    char_count INTEGER NOT NULL DEFAULT 0,
    size_bytes INTEGER NOT NULL,
    parser_name TEXT NOT NULL,
    parser_version TEXT NOT NULL,
    parse_status TEXT NOT NULL CHECK (parse_status IN ('parsed', 'failed')),
    parse_error TEXT,
    scanned_at TEXT NOT NULL,
    is_current INTEGER NOT NULL DEFAULT 0 CHECK (is_current IN (0, 1)),
    CHECK (
        (parse_status = 'parsed' AND extracted_text IS NOT NULL AND parse_error IS NULL)
        OR (parse_status = 'failed' AND parse_error IS NOT NULL)
    )
);

CREATE UNIQUE INDEX idx_document_snapshots_success_hash
    ON document_snapshots(document_id, content_hash) WHERE parse_status = 'parsed';
CREATE UNIQUE INDEX idx_document_snapshots_current
    ON document_snapshots(document_id) WHERE is_current = 1;
CREATE INDEX idx_document_snapshots_document
    ON document_snapshots(document_id, id DESC);

CREATE TABLE document_summaries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    snapshot_id INTEGER NOT NULL REFERENCES document_snapshots(id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    summary_text TEXT NOT NULL,
    model_raw_output TEXT,
    model_name TEXT,
    prompt_snapshot TEXT,
    input_materials TEXT NOT NULL DEFAULT '{}',
    model_generated_at TEXT,
    work_status TEXT NOT NULL
        CHECK (work_status IN ('editing', 'review', 'completed')),
    note TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'confirmed')),
    is_current INTEGER NOT NULL DEFAULT 1 CHECK (is_current IN (0, 1)),
    is_selected INTEGER NOT NULL DEFAULT 0 CHECK (is_selected IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(snapshot_id, version)
);

CREATE UNIQUE INDEX idx_document_summaries_current
    ON document_summaries(snapshot_id) WHERE is_current = 1;
CREATE INDEX idx_document_summaries_snapshot
    ON document_summaries(snapshot_id, version DESC);

CREATE TABLE daily_report_documents (
    daily_report_id INTEGER NOT NULL REFERENCES daily_reports(id) ON DELETE CASCADE,
    document_summary_id INTEGER NOT NULL REFERENCES document_summaries(id) ON DELETE RESTRICT,
    PRIMARY KEY (daily_report_id, document_summary_id)
);

CREATE INDEX idx_daily_report_documents_summary
    ON daily_report_documents(document_summary_id);
