use crate::error::CommandError;
use crate::models::ReportVersion;
use chrono::{NaiveDate, SecondsFormat, Utc};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::sync::Mutex;

pub(crate) mod backup;
pub(crate) mod commits;
pub(crate) mod documents;
pub(crate) mod reminders;
pub(crate) mod settings;
pub(crate) mod uncommitted;
pub(crate) mod weekly;
pub(crate) mod workdays;

const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../migrations/0001_init.sql")),
    (2, include_str!("../migrations/0002_mvp.sql")),
    (3, include_str!("../migrations/0003_weekly_selection.sql")),
    (4, include_str!("../migrations/0004_workdays.sql")),
    (
        5,
        include_str!("../migrations/0005_uncommitted_changes.sql"),
    ),
    (6, include_str!("../migrations/0006_documents.sql")),
];
const MAX_MANUAL_INPUT_CHARS: usize = 20_000;
const MAX_CONTENT_CHARS: usize = 100_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyReport {
    pub id: i64,
    pub report_date: String,
    pub manual_input: String,
    pub content: String,
    pub model_raw_output: Option<String>,
    pub model_name: Option<String>,
    pub prompt_snapshot: Option<String>,
    pub input_materials: String,
    pub model_generated_at: Option<String>,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDailyReportInput {
    pub report_date: String,
    pub manual_input: String,
    pub content: String,
    #[serde(default)]
    pub commit_ids: Vec<i64>,
    #[serde(default)]
    pub uncommitted: Vec<crate::models::UncommittedSelectionInput>,
    #[serde(default)]
    pub document_summary_ids: Vec<i64>,
}

#[derive(Debug)]
pub struct DailyGenerationRecord {
    pub report_date: String,
    pub manual_input: String,
    pub content: String,
    pub model_raw_output: String,
    pub model_name: String,
    pub prompt_snapshot: String,
    pub input_materials: String,
    pub commit_ids: Vec<i64>,
    pub uncommitted: Vec<crate::models::UncommittedSelectionInput>,
    pub document_summary_ids: Vec<i64>,
}

pub struct Storage {
    connection: Mutex<Connection>,
    log_path: Option<std::path::PathBuf>,
}

impl Storage {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, CommandError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let connection = Connection::open(path)?;
        let mut storage = Self::from_connection(connection)?;
        storage.log_path = path
            .parent()
            .map(|parent| parent.join("logs").join("devbrief.jsonl"));
        Ok(storage)
    }

    pub(crate) fn from_connection(connection: Connection) -> Result<Self, CommandError> {
        let mut connection = connection;
        Self::initialize(&mut connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
            log_path: None,
        })
    }

    fn initialize(connection: &mut Connection) -> Result<(), CommandError> {
        connection.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;
             CREATE TABLE IF NOT EXISTS schema_migrations (
                 version INTEGER PRIMARY KEY,
                 applied_at TEXT NOT NULL
             );",
        )?;

        for (version, sql) in MIGRATIONS {
            let applied = connection
                .query_row(
                    "SELECT 1 FROM schema_migrations WHERE version = ?1",
                    params![version],
                    |_| Ok(()),
                )
                .optional()?
                .is_some();

            if !applied {
                let transaction = connection.transaction()?;
                transaction.execute_batch(sql)?;
                transaction.execute(
                    "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                    params![version, now()],
                )?;
                transaction.commit()?;
            }
        }

        connection.execute_batch(
            "PRAGMA application_id = 1145854513;
             PRAGMA user_version = 6;",
        )?;
        crate::defaults::seed_defaults(connection)?;
        Ok(())
    }

    pub fn get_or_create(&self, report_date: &str) -> Result<DailyReport, CommandError> {
        validate_report_date(report_date)?;
        let connection = self.lock_connection()?;
        let timestamp = now();
        connection.execute(
            "INSERT OR IGNORE INTO daily_reports (
                 report_date, manual_input, content, status, created_at, updated_at
             ) VALUES (?1, '', '', 'draft', ?2, ?3)",
            params![report_date, timestamp, timestamp],
        )?;
        find_by_date(&connection, report_date)?
            .ok_or_else(|| CommandError::not_found("无法创建或读取指定日期的日报。"))
    }

    pub fn get_daily_report(&self, report_date: &str) -> Result<Option<DailyReport>, CommandError> {
        validate_report_date(report_date)?;
        let connection = self.lock_connection()?;
        find_by_date(&connection, report_date).map_err(CommandError::from)
    }

    pub fn list_daily_reports(&self, limit: u32) -> Result<Vec<DailyReport>, CommandError> {
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(
            "SELECT id, report_date, manual_input, content, model_raw_output,
                    model_name, prompt_snapshot, input_materials, model_generated_at,
                    status, created_at, updated_at, archived_at
             FROM daily_reports ORDER BY report_date DESC LIMIT ?1",
        )?;
        let rows = statement.query_map(params![limit.clamp(1, 366)], map_daily_report)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn save_daily_report(
        &self,
        input: SaveDailyReportInput,
    ) -> Result<DailyReport, CommandError> {
        validate_report_date(&input.report_date)?;
        validate_lengths(&input.manual_input, &input.content)?;
        let commits = self.commits_by_ids(&input.report_date, &input.commit_ids)?;
        let uncommitted = self.selected_uncommitted(&input.report_date, &input.uncommitted)?;
        let documents = self.selected_document_summaries(&input.document_summary_ids)?;
        let mut connection = self.lock_connection()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO daily_reports (
                 report_date, manual_input, content, status, created_at, updated_at
             ) VALUES (?1, ?2, ?3, 'draft', ?4, ?4)
             ON CONFLICT(report_date) DO UPDATE SET
                 manual_input = excluded.manual_input,
                 content = excluded.content,
                 updated_at = excluded.updated_at",
            params![input.report_date, input.manual_input, input.content, now()],
        )?;
        let report = find_by_date(&transaction, &input.report_date)?
            .ok_or_else(|| CommandError::not_found("保存后未能读取日报，请重试。"))?;
        replace_daily_commit_links(&transaction, report.id, &commits)?;
        uncommitted::replace_daily_uncommitted_links(&transaction, report.id, &uncommitted)?;
        documents::replace_daily_document_links(&transaction, report.id, &documents)?;
        mark_weekly_stale(&transaction, report.id)?;
        transaction.commit()?;
        drop(connection);
        let report = self
            .get_daily_report(&input.report_date)?
            .ok_or_else(|| CommandError::not_found("保存后未能读取日报，请重试。"))?;
        self.log(
            "info",
            "daily_report.saved",
            "日报编辑内容已保存",
            serde_json::json!({"reportId": report.id, "reportDate": report.report_date}),
        );
        Ok(report)
    }

    pub fn archive_daily_report(&self, report_date: &str) -> Result<DailyReport, CommandError> {
        validate_report_date(report_date)?;
        let mut connection = self.lock_connection()?;
        let transaction = connection.transaction()?;
        let report = find_by_date(&transaction, report_date)?
            .ok_or_else(|| CommandError::not_found("未找到要归档的日报，请先保存草稿。"))?;
        if report.content.trim().is_empty() {
            return Err(CommandError::invalid_input(
                "日报内容不能为空，请先填写并保存草稿。",
            ));
        }
        transaction.execute(
            "UPDATE daily_reports
             SET status = 'archived', archived_at = COALESCE(archived_at, ?2), updated_at = ?2
             WHERE report_date = ?1",
            params![report_date, now()],
        )?;
        mark_weekly_stale(&transaction, report.id)?;
        transaction.commit()?;
        drop(connection);
        let report = self
            .get_daily_report(report_date)?
            .ok_or_else(|| CommandError::not_found("归档后未能读取日报，请重试。"))?;
        self.log(
            "info",
            "daily_report.archived",
            "日报已由用户审核归档",
            serde_json::json!({"reportId": report.id, "reportDate": report.report_date}),
        );
        Ok(report)
    }

    pub fn save_daily_generation(
        &self,
        input: DailyGenerationRecord,
    ) -> Result<DailyReport, CommandError> {
        validate_report_date(&input.report_date)?;
        validate_lengths(&input.manual_input, &input.content)?;
        let commits = self.commits_by_ids(&input.report_date, &input.commit_ids)?;
        let uncommitted = self.selected_uncommitted(&input.report_date, &input.uncommitted)?;
        let documents = self.selected_document_summaries(&input.document_summary_ids)?;
        let mut connection = self.lock_connection()?;
        let timestamp = now();
        let transaction = connection.transaction()?;
        let previous = find_by_date(&transaction, &input.report_date)?;
        if let Some(previous) = &previous {
            if !previous.content.trim().is_empty() {
                transaction.execute(
                    "INSERT INTO report_versions (
                        report_type, report_id, content, model_raw_output, created_at
                     ) VALUES ('daily', ?1, ?2, ?3, ?4)",
                    params![
                        previous.id,
                        previous.content,
                        previous.model_raw_output,
                        timestamp
                    ],
                )?;
            }
        }
        transaction.execute(
            "INSERT INTO daily_reports (
                report_date, manual_input, content, model_raw_output, model_name,
                prompt_snapshot, input_materials, model_generated_at, status,
                created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'draft', ?9, ?9)
             ON CONFLICT(report_date) DO UPDATE SET
                manual_input = excluded.manual_input,
                content = excluded.content,
                model_raw_output = excluded.model_raw_output,
                model_name = excluded.model_name,
                prompt_snapshot = excluded.prompt_snapshot,
                input_materials = excluded.input_materials,
                model_generated_at = excluded.model_generated_at,
                status = 'draft', archived_at = NULL, updated_at = excluded.updated_at",
            params![
                input.report_date,
                input.manual_input,
                input.content,
                input.model_raw_output,
                input.model_name,
                input.prompt_snapshot,
                input.input_materials,
                timestamp,
                timestamp
            ],
        )?;
        let report = find_by_date(&transaction, &input.report_date)?
            .ok_or_else(|| CommandError::not_found("生成后未能保存日报。"))?;
        replace_daily_commit_links(&transaction, report.id, &commits)?;
        uncommitted::replace_daily_uncommitted_links(&transaction, report.id, &uncommitted)?;
        documents::replace_daily_document_links(&transaction, report.id, &documents)?;
        mark_weekly_stale(&transaction, report.id)?;
        transaction.commit()?;
        drop(connection);
        self.get_daily_report(&input.report_date)?
            .ok_or_else(|| CommandError::not_found("生成后未能读取日报。"))
    }

    pub fn list_report_versions(
        &self,
        report_type: &str,
        report_id: i64,
    ) -> Result<Vec<ReportVersion>, CommandError> {
        settings::validate_report_kind(report_type)?;
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(
            "SELECT id, report_type, report_id, content, model_raw_output, created_at
             FROM report_versions WHERE report_type = ?1 AND report_id = ?2 ORDER BY id DESC LIMIT 50",
        )?;
        let rows = statement.query_map(params![report_type, report_id], |row| {
            Ok(ReportVersion {
                id: row.get(0)?,
                report_type: row.get(1)?,
                report_id: row.get(2)?,
                content: row.get(3)?,
                model_raw_output: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn log(
        &self,
        level: &str,
        event: &str,
        message: impl Into<String>,
        details: serde_json::Value,
    ) {
        if let Some(path) = &self.log_path {
            if let Err(error) =
                crate::logging_service::append(path, level, event, &message.into(), details)
            {
                eprintln!("Unable to append local diagnostic log: {error}");
            }
        }
    }

    pub fn recent_logs(
        &self,
        limit: u32,
    ) -> Result<crate::logging_service::LogOverview, CommandError> {
        let path = self.log_path.as_ref().ok_or_else(|| {
            CommandError::service("log_unavailable", "当前存储没有可用的诊断日志文件。")
        })?;
        crate::logging_service::recent(path, limit)
    }

    pub fn clear_logs(&self) -> Result<crate::models::OperationResult, CommandError> {
        let path = self.log_path.as_ref().ok_or_else(|| {
            CommandError::service("log_unavailable", "当前存储没有可用的诊断日志文件。")
        })?;
        crate::logging_service::clear(path)?;
        self.log(
            "info",
            "logs.cleared",
            "诊断日志已清空",
            serde_json::Value::Null,
        );
        Ok(crate::models::OperationResult {
            success: true,
            message: "诊断日志已清空。".to_owned(),
            path: Some(path.to_string_lossy().to_string()),
        })
    }

    pub fn export_logs(
        &self,
        destination: &str,
    ) -> Result<crate::models::OperationResult, CommandError> {
        let path = self.log_path.as_ref().ok_or_else(|| {
            CommandError::service("log_unavailable", "当前存储没有可用的诊断日志文件。")
        })?;
        crate::logging_service::export_recent(path, Path::new(destination), 200)
    }

    fn lock_connection(&self) -> Result<std::sync::MutexGuard<'_, Connection>, CommandError> {
        self.connection
            .lock()
            .map_err(|_| CommandError::storage_unavailable())
    }
}

fn replace_daily_commit_links(
    transaction: &Transaction<'_>,
    daily_report_id: i64,
    commits: &[crate::models::CommitSnapshot],
) -> Result<(), CommandError> {
    transaction.execute(
        "DELETE FROM daily_report_commits WHERE daily_report_id = ?1",
        params![daily_report_id],
    )?;
    for commit in commits {
        transaction.execute(
            "INSERT INTO daily_report_commits (daily_report_id, commit_id) VALUES (?1, ?2)",
            params![daily_report_id, commit.id],
        )?;
    }
    Ok(())
}

fn mark_weekly_stale(
    transaction: &Transaction<'_>,
    daily_report_id: i64,
) -> Result<(), CommandError> {
    transaction.execute(
        "UPDATE weekly_reports SET stale = 1
         WHERE id IN (SELECT weekly_report_id FROM weekly_report_days WHERE daily_report_id = ?1)",
        params![daily_report_id],
    )?;
    Ok(())
}

fn find_by_date(
    connection: &Connection,
    report_date: &str,
) -> Result<Option<DailyReport>, rusqlite::Error> {
    connection
        .query_row(
            "SELECT id, report_date, manual_input, content, model_raw_output,
                    model_name, prompt_snapshot, input_materials, model_generated_at,
                    status, created_at, updated_at, archived_at
             FROM daily_reports
             WHERE report_date = ?1",
            params![report_date],
            map_daily_report,
        )
        .optional()
}

fn map_daily_report(row: &Row<'_>) -> rusqlite::Result<DailyReport> {
    Ok(DailyReport {
        id: row.get(0)?,
        report_date: row.get(1)?,
        manual_input: row.get(2)?,
        content: row.get(3)?,
        model_raw_output: row.get(4)?,
        model_name: row.get(5)?,
        prompt_snapshot: row.get(6)?,
        input_materials: row.get(7)?,
        model_generated_at: row.get(8)?,
        status: row.get(9)?,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
        archived_at: row.get(12)?,
    })
}

pub(crate) fn validate_report_date(value: &str) -> Result<(), CommandError> {
    let date = NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|_| CommandError::invalid_input("日报日期格式应为 YYYY-MM-DD。"))?;
    if date.format("%Y-%m-%d").to_string() != value {
        return Err(CommandError::invalid_input("日报日期格式应为 YYYY-MM-DD。"));
    }
    Ok(())
}

pub(crate) fn validate_lengths(manual_input: &str, content: &str) -> Result<(), CommandError> {
    if manual_input.chars().count() > MAX_MANUAL_INPUT_CHARS {
        return Err(CommandError::invalid_input(
            "手工工作内容不能超过 20000 个字符。",
        ));
    }
    if content.chars().count() > MAX_CONTENT_CHARS {
        return Err(CommandError::invalid_input(
            "报告草稿不能超过 100000 个字符。",
        ));
    }
    Ok(())
}

pub(crate) fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_storage() -> Storage {
        Storage::from_connection(Connection::open_in_memory().unwrap()).unwrap()
    }

    #[test]
    fn creates_saves_and_archives_a_daily_report() {
        let storage = test_storage();
        let created = storage.get_or_create("2026-11-21").unwrap();
        assert_eq!(created.status, "draft");
        assert!(created.content.is_empty());

        let saved = storage
            .save_daily_report(SaveDailyReportInput {
                report_date: "2026-11-21".to_owned(),
                manual_input: "联调本地保存接口".to_owned(),
                content: "完成日报草稿持久化与归档。".to_owned(),
                commit_ids: vec![],
                uncommitted: vec![],
                document_summary_ids: vec![],
            })
            .unwrap();
        assert_eq!(saved.manual_input, "联调本地保存接口");
        assert_eq!(saved.content, "完成日报草稿持久化与归档。");
        assert_eq!(saved.status, "draft");

        let archived = storage.archive_daily_report("2026-11-21").unwrap();
        assert_eq!(archived.status, "archived");
        assert!(archived.archived_at.is_some());
        assert_eq!(archived.content, saved.content);
    }

    #[test]
    fn rejects_archiving_blank_content() {
        let storage = test_storage();
        storage.get_or_create("2026-11-21").unwrap();
        let error = storage.archive_daily_report("2026-11-21").unwrap_err();
        assert_eq!(error.code, "invalid_input");
        assert_eq!(storage.get_or_create("2026-11-21").unwrap().status, "draft");
    }

    #[test]
    fn rejects_invalid_report_dates() {
        let storage = test_storage();
        for date in ["2026-11-2", "2026-02-30", "not-a-date"] {
            let error = storage.get_or_create(date).unwrap_err();
            assert_eq!(error.code, "invalid_input");
        }
    }

    #[test]
    fn applies_each_migration_only_once() {
        let mut connection = Connection::open_in_memory().unwrap();
        Storage::initialize(&mut connection).unwrap();
        Storage::initialize(&mut connection).unwrap();
        let count: i64 = connection
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, MIGRATIONS.len() as i64);
    }

    #[test]
    fn upgrades_version_five_without_losing_prompt_templates() {
        let mut connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "PRAGMA foreign_keys = ON;
                 CREATE TABLE schema_migrations (
                     version INTEGER PRIMARY KEY,
                     applied_at TEXT NOT NULL
                 );",
            )
            .unwrap();
        for (version, sql) in MIGRATIONS.iter().filter(|(version, _)| *version <= 5) {
            connection.execute_batch(sql).unwrap();
            connection
                .execute(
                    "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                    params![version, now()],
                )
                .unwrap();
        }
        connection
            .execute_batch("PRAGMA application_id = 1145854513; PRAGMA user_version = 5;")
            .unwrap();
        crate::defaults::seed_defaults(&connection).unwrap();
        connection
            .execute(
                "UPDATE prompt_templates SET content = '用户自定义日报模板' WHERE kind = 'daily'",
                [],
            )
            .unwrap();
        Storage::initialize(&mut connection).unwrap();
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 6);
        let daily: String = connection
            .query_row(
                "SELECT content FROM prompt_templates WHERE kind = 'daily' AND active = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(daily, "用户自定义日报模板");
        let document_prompts: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM prompt_templates WHERE kind = 'document_summary' AND active = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(document_prompts, 1);
        let documents_table: i64 = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'documents')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(documents_table, 1);
    }

    #[test]
    fn generation_preserves_the_previous_version() {
        let storage = test_storage();
        storage
            .save_daily_generation(DailyGenerationRecord {
                report_date: "2026-11-21".to_owned(),
                manual_input: "手工事实".to_owned(),
                content: "第一版草稿".to_owned(),
                model_raw_output: "第一版草稿".to_owned(),
                model_name: "test-model".to_owned(),
                prompt_snapshot: "prompt-v1".to_owned(),
                input_materials: "{}".to_owned(),
                commit_ids: vec![],
                uncommitted: vec![],
                document_summary_ids: vec![],
            })
            .unwrap();
        let report = storage
            .save_daily_generation(DailyGenerationRecord {
                report_date: "2026-11-21".to_owned(),
                manual_input: "手工事实".to_owned(),
                content: "第二版草稿".to_owned(),
                model_raw_output: "第二版草稿".to_owned(),
                model_name: "test-model".to_owned(),
                prompt_snapshot: "prompt-v2".to_owned(),
                input_materials: "{}".to_owned(),
                commit_ids: vec![],
                uncommitted: vec![],
                document_summary_ids: vec![],
            })
            .unwrap();
        let versions = storage.list_report_versions("daily", report.id).unwrap();
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].content, "第一版草稿");
        assert_eq!(report.status, "draft");
    }
}
