use super::{Storage, MIGRATIONS};
use crate::error::CommandError;
use rusqlite::{backup::Backup, Connection, OpenFlags};
use std::path::Path;

const APPLICATION_ID: i64 = 1_145_854_513;

impl Storage {
    pub fn backup_to(&self, path: &str) -> Result<String, CommandError> {
        let path = validate_backup_path(path, false)?;
        if path.exists() {
            return Err(CommandError::invalid_input(
                "目标备份文件已存在，请选择新的文件名，避免覆盖。",
            ));
        }
        let connection = self.lock_connection()?;
        connection.execute("VACUUM INTO ?1", [path.to_string_lossy().to_string()])?;
        Ok(path.to_string_lossy().to_string())
    }

    pub fn restore_from(&self, path: &str) -> Result<(), CommandError> {
        let path = validate_backup_path(path, true)?;
        let source = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let application_id: i64 =
            source.query_row("PRAGMA application_id", [], |row| row.get(0))?;
        if application_id != APPLICATION_ID {
            return Err(CommandError::invalid_input(
                "所选文件不是有效的 DevBrief 备份。",
            ));
        }
        let version: i64 = source.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 1 || version as usize > MIGRATIONS.len() {
            return Err(CommandError::invalid_input(
                "备份来自不兼容的 DevBrief 版本，无法恢复。",
            ));
        }
        let integrity: String = source.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        if integrity != "ok" {
            return Err(CommandError::invalid_input(
                "备份完整性校验失败，未执行恢复。",
            ));
        }
        let has_migrations: bool = source.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'schema_migrations')",
            [],
            |row| row.get(0),
        )?;
        if !has_migrations {
            return Err(CommandError::invalid_input("备份缺少版本迁移信息。"));
        }

        let mut destination = self.lock_connection()?;
        let backup = Backup::new(&source, &mut destination)?;
        backup.run_to_completion(100, std::time::Duration::from_millis(5), None)?;
        drop(backup);
        Self::initialize(&mut destination)?;
        Ok(())
    }
}

fn validate_backup_path(path: &str, must_exist: bool) -> Result<&Path, CommandError> {
    let path = Path::new(path.trim());
    if !path.is_absolute()
        || path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| !extension.eq_ignore_ascii_case("db"))
            .unwrap_or(true)
    {
        return Err(CommandError::invalid_input(
            "请选择扩展名为 .db 的备份文件。",
        ));
    }
    if !path.parent().map(Path::is_dir).unwrap_or(false) {
        return Err(CommandError::invalid_input("备份目录不存在或不可访问。"));
    }
    if must_exist && !path.is_file() {
        return Err(CommandError::invalid_input("备份文件不存在。"));
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::SaveDailyReportInput;

    #[test]
    fn backup_and_restore_round_trip() {
        let directory = tempfile::tempdir().unwrap();
        let backup = directory.path().join("devbrief-test.db");
        let storage = Storage::from_connection(Connection::open_in_memory().unwrap()).unwrap();
        storage
            .save_daily_report(SaveDailyReportInput {
                report_date: "2026-11-21".to_owned(),
                manual_input: "备份事实".to_owned(),
                content: "备份前的日报".to_owned(),
                commit_ids: vec![],
                uncommitted: vec![],
                document_summary_ids: vec![],
            })
            .unwrap();
        storage.backup_to(backup.to_str().unwrap()).unwrap();
        storage
            .save_daily_report(SaveDailyReportInput {
                report_date: "2026-11-21".to_owned(),
                manual_input: String::new(),
                content: "恢复前的修改".to_owned(),
                commit_ids: vec![],
                uncommitted: vec![],
                document_summary_ids: vec![],
            })
            .unwrap();
        storage.restore_from(backup.to_str().unwrap()).unwrap();
        assert_eq!(
            storage
                .get_daily_report("2026-11-21")
                .unwrap()
                .unwrap()
                .content,
            "备份前的日报"
        );
    }

    #[test]
    fn backup_and_restore_preserves_document_sources() {
        let directory = tempfile::tempdir().unwrap();
        let document_path = directory.path().join("虚构文档.md");
        std::fs::write(&document_path, "虚构文档正文").unwrap();
        let storage = Storage::from_connection(Connection::open_in_memory().unwrap()).unwrap();
        let document = crate::document_service::import_documents(
            &storage,
            vec![document_path.to_string_lossy().to_string()],
            None,
        )
        .unwrap()
        .items
        .remove(0)
        .document
        .unwrap();
        let summarized = storage
            .create_document_summary(crate::storage::documents::NewDocumentSummary {
                document_id: document.id,
                snapshot_id: document.snapshot.as_ref().unwrap().id,
                summary_text: "虚构摘要".to_owned(),
                model_raw_output: "虚构摘要".to_owned(),
                model_name: "mock-model".to_owned(),
                prompt_snapshot: "synthetic prompt".to_owned(),
                input_materials: "{}".to_owned(),
            })
            .unwrap();
        let summary_id = summarized.summary.as_ref().unwrap().id;
        storage.confirm_document_summary(summary_id, true).unwrap();
        let report = storage
            .save_daily_report(SaveDailyReportInput {
                report_date: "2026-11-21".to_owned(),
                manual_input: String::new(),
                content: "使用文档摘要的日报".to_owned(),
                commit_ids: vec![],
                uncommitted: vec![],
                document_summary_ids: vec![summary_id],
            })
            .unwrap();
        let backup = directory.path().join("documents-backup.db");
        storage.backup_to(backup.to_str().unwrap()).unwrap();
        storage.remove_document(document.id).unwrap();
        storage.restore_from(backup.to_str().unwrap()).unwrap();
        assert!(!storage.list_documents().unwrap()[0].removed);
        let sources = storage.daily_documents(report.id).unwrap();
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].summary_text, "虚构摘要");
        assert_eq!(sources[0].summary_id, summary_id);
        assert!(storage.active_prompt("document_summary").is_ok());
    }
}
