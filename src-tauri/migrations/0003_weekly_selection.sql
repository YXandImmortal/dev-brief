ALTER TABLE weekly_reports
ADD COLUMN selection_configured INTEGER NOT NULL DEFAULT 0
CHECK (selection_configured IN (0, 1));
