use super::{now, validate_report_date, Storage};
use crate::error::CommandError;
use crate::models::{
    UncommittedFile, UncommittedPolicy, UncommittedSelectionInput, UncommittedSnapshot,
};
use rusqlite::{params, Connection, OptionalExtension, Row};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct NewUncommittedFile {
    pub path: String,
    pub change_kind: String,
    pub staged_status: String,
    pub added_lines: i64,
    pub deleted_lines: i64,
    pub is_binary: bool,
    pub is_sensitive: bool,
    pub content_hash: Option<String>,
}

pub struct UncommittedFileContext {
    pub file: UncommittedFile,
    pub repository_id: i64,
    pub repository_path: String,
}

#[derive(Debug, Clone)]
pub struct SelectedUncommitted {
    pub repository_alias: String,
    pub test_status: String,
    pub files: Vec<UncommittedFile>,
}

impl Storage {
    pub fn upsert_uncommitted_snapshot(
        &self,
        repository_id: i64,
        report_date: &str,
        files: Vec<NewUncommittedFile>,
    ) -> Result<UncommittedSnapshot, CommandError> {
        validate_report_date(report_date)?;
        let mut connection = self.lock_connection()?;
        let timestamp = now();
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO uncommitted_change_snapshots (
                repository_id, report_date, scanned_at, test_status, created_at, updated_at
             ) VALUES (?1, ?2, ?3, 'untested', ?4, ?4)
             ON CONFLICT(repository_id, report_date) DO UPDATE SET scanned_at = excluded.scanned_at, updated_at = excluded.updated_at",
            params![repository_id, report_date, timestamp, timestamp],
        )?;
        let snapshot_id: i64 = transaction.query_row(
            "SELECT id FROM uncommitted_change_snapshots WHERE repository_id = ?1 AND report_date = ?2",
            params![repository_id, report_date],
            |row| row.get(0),
        )?;
        let existing_ids: HashSet<i64> = transaction
            .prepare("SELECT id FROM uncommitted_change_files WHERE snapshot_id = ?1")?
            .query_map(params![snapshot_id], |row| row.get(0))?
            .collect::<Result<HashSet<_>, _>>()?;
        let mut retained_ids = HashSet::new();
        for file in files {
            let existing: Option<(i64, bool, Option<String>)> = transaction
                .query_row(
                    "SELECT id, include_in_prompt, content_hash FROM uncommitted_change_files
                     WHERE snapshot_id = ?1 AND path = ?2 AND change_kind = ?3",
                    params![snapshot_id, file.path, file.change_kind],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .optional()?;
            if let Some((id, include_in_prompt, previous_content_hash)) = existing {
                retained_ids.insert(id);
                let keep_snippet = include_in_prompt
                    && file.content_hash == previous_content_hash
                    && !file.is_sensitive
                    && !file.is_binary;
                transaction.execute(
                    "UPDATE uncommitted_change_files SET
                        staged_status = ?1, added_lines = ?2, deleted_lines = ?3,
                        is_binary = ?4, is_sensitive = ?5, is_current = 1,
                        selected = CASE WHEN ?4 = 1 OR ?5 = 1 THEN 0 ELSE selected END,
                        include_in_prompt = ?6,
                        snippet = CASE WHEN ?6 = 1 THEN snippet ELSE NULL END,
                        snippet_hash = CASE WHEN ?6 = 1 THEN snippet_hash ELSE NULL END,
                        content_hash = ?7,
                        updated_at = ?8
                     WHERE id = ?9",
                    params![
                        file.staged_status,
                        file.added_lines,
                        file.deleted_lines,
                        file.is_binary,
                        file.is_sensitive,
                        keep_snippet,
                        file.content_hash,
                        timestamp,
                        id
                    ],
                )?;
            } else {
                transaction.execute(
                    "INSERT INTO uncommitted_change_files (
                        snapshot_id, path, change_kind, staged_status, added_lines, deleted_lines,
                        is_binary, is_sensitive, selected, include_in_prompt, snippet, snippet_hash,
                        content_hash, created_at, updated_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, NULL, NULL, ?10, ?11, ?11)",
                    params![
                        snapshot_id,
                        file.path,
                        file.change_kind,
                        file.staged_status,
                        file.added_lines,
                        file.deleted_lines,
                        file.is_binary,
                        file.is_sensitive,
                        !file.is_sensitive && !file.is_binary,
                        file.content_hash,
                        timestamp
                    ],
                )?;
            }
        }
        for id in existing_ids.difference(&retained_ids) {
            transaction.execute(
                "UPDATE uncommitted_change_files
                 SET is_current = 0, selected = 0, include_in_prompt = 0, updated_at = ?2
                 WHERE id = ?1 AND EXISTS (
                     SELECT 1 FROM daily_report_uncommitted_files WHERE uncommitted_file_id = ?1
                 )",
                params![id, timestamp],
            )?;
            transaction.execute(
                "DELETE FROM uncommitted_change_files
                 WHERE id = ?1 AND NOT EXISTS (
                     SELECT 1 FROM daily_report_uncommitted_files WHERE uncommitted_file_id = ?1
                 )",
                params![id],
            )?;
        }
        transaction.commit()?;
        drop(connection);
        self.get_uncommitted_snapshot(repository_id, report_date)?
            .ok_or_else(|| CommandError::not_found("保存后未能读取未提交修改快照。"))
    }

    pub fn get_uncommitted_snapshot(
        &self,
        repository_id: i64,
        report_date: &str,
    ) -> Result<Option<UncommittedSnapshot>, CommandError> {
        validate_report_date(report_date)?;
        let connection = self.lock_connection()?;
        find_snapshot(&connection, repository_id, report_date).map_err(CommandError::from)
    }

    pub fn save_uncommitted_selection(
        &self,
        input: UncommittedSelectionInput,
    ) -> Result<UncommittedSnapshot, CommandError> {
        validate_report_date(&input.report_date)?;
        if !matches!(
            input.test_status.as_str(),
            "untested" | "pending" | "passed"
        ) {
            return Err(CommandError::invalid_input("测试状态不正确。"));
        }
        let metadata_ids: HashSet<i64> = input.file_ids.iter().copied().collect();
        let snippet_ids: HashSet<i64> = input.snippet_file_ids.iter().copied().collect();
        let policy = self.uncommitted_policy()?;
        let mut connection = self.lock_connection()?;
        let transaction = connection.transaction()?;
        let snapshot_id: i64 = transaction.query_row(
            "SELECT id FROM uncommitted_change_snapshots WHERE repository_id = ?1 AND report_date = ?2",
            params![input.repository_id, input.report_date],
            |row| row.get(0),
        )?;
        let mut files = files_for_snapshot(&transaction, snapshot_id)?;
        for file in &mut files {
            file.selected = metadata_ids.contains(&file.id);
            file.include_in_prompt = file.selected && snippet_ids.contains(&file.id);
        }
        validate_selection(&files, &input, &policy)?;
        for file in files {
            let selected = metadata_ids.contains(&file.id);
            let include_in_prompt = file.include_in_prompt
                && !file.is_sensitive
                && !file.is_binary
                && file.snippet.is_some();
            transaction.execute(
                "UPDATE uncommitted_change_files SET selected = ?1, include_in_prompt = ?2, updated_at = ?3 WHERE id = ?4",
                params![selected, include_in_prompt, now(), file.id],
            )?;
        }
        transaction.execute(
            "UPDATE uncommitted_change_snapshots SET test_status = ?1, updated_at = ?2 WHERE id = ?3",
            params![input.test_status, now(), snapshot_id],
        )?;
        transaction.commit()?;
        drop(connection);
        self.get_uncommitted_snapshot(input.repository_id, &input.report_date)?
            .ok_or_else(|| CommandError::not_found("保存后未能读取未提交修改选择。"))
    }

    pub fn save_uncommitted_snippet(
        &self,
        file_id: i64,
        snippet: &str,
        snippet_hash: &str,
    ) -> Result<(), CommandError> {
        let connection = self.lock_connection()?;
        connection.execute(
            "UPDATE uncommitted_change_files SET snippet = ?1, snippet_hash = ?2, updated_at = ?3 WHERE id = ?4",
            params![snippet, snippet_hash, now(), file_id],
        )?;
        Ok(())
    }

    pub fn uncommitted_file_by_id(
        &self,
        file_id: i64,
    ) -> Result<Option<UncommittedFileContext>, CommandError> {
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(
            "SELECT f.id, f.path, f.change_kind, f.staged_status, f.added_lines, f.deleted_lines,
                    f.is_binary, f.is_sensitive, f.selected, f.include_in_prompt, f.snippet, f.snippet_hash,
                    f.content_hash, s.repository_id, r.path
             FROM uncommitted_change_files f
             JOIN uncommitted_change_snapshots s ON s.id = f.snapshot_id
             JOIN repositories r ON r.id = s.repository_id
             WHERE f.id = ?1 AND f.is_current = 1",
        )?;
        statement
            .query_row(params![file_id], |row| {
                Ok(UncommittedFileContext {
                    file: map_file(row)?,
                    repository_id: row.get(13)?,
                    repository_path: row.get(14)?,
                })
            })
            .optional()
            .map_err(CommandError::from)
    }

    pub fn selected_uncommitted(
        &self,
        report_date: &str,
        selections: &[UncommittedSelectionInput],
    ) -> Result<Vec<SelectedUncommitted>, CommandError> {
        validate_report_date(report_date)?;
        let policy = self.uncommitted_policy()?;
        let mut repository_ids = HashSet::new();
        let mut result = Vec::new();
        for selection in selections {
            if !repository_ids.insert(selection.repository_id) {
                return Err(CommandError::invalid_input(
                    "同一仓库的未提交修改选择不能重复。",
                ));
            }
            let snapshot = self
                .get_uncommitted_snapshot(selection.repository_id, report_date)?
                .ok_or_else(|| {
                    CommandError::invalid_input("未提交修改快照不存在，请先重新扫描。")
                })?;
            if snapshot.test_status != selection.test_status {
                return Err(CommandError::invalid_input(
                    "未提交工作的测试状态尚未保存，请先保存选择。",
                ));
            }
            let files = validate_selection(&snapshot.files, selection, &policy)?;
            if !files.is_empty() {
                result.push(SelectedUncommitted {
                    repository_alias: snapshot.repository_alias,
                    test_status: snapshot.test_status,
                    files,
                });
            }
        }
        Ok(result)
    }

    pub fn daily_uncommitted_files(
        &self,
        daily_report_id: i64,
    ) -> Result<Vec<UncommittedFile>, CommandError> {
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(
            "SELECT f.id, f.path, f.change_kind, f.staged_status, f.added_lines, f.deleted_lines,
                    f.is_binary, f.is_sensitive, f.selected, f.include_in_prompt, f.snippet, f.snippet_hash,
                    f.content_hash
             FROM uncommitted_change_files f
             JOIN daily_report_uncommitted_files link ON link.uncommitted_file_id = f.id
             WHERE link.daily_report_id = ?1 ORDER BY f.path",
        )?;
        let rows = statement.query_map(params![daily_report_id], map_file)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }
}

pub(super) fn replace_daily_uncommitted_links(
    transaction: &rusqlite::Transaction<'_>,
    daily_report_id: i64,
    selected: &[SelectedUncommitted],
) -> Result<(), CommandError> {
    transaction.execute(
        "DELETE FROM daily_report_uncommitted_files WHERE daily_report_id = ?1",
        params![daily_report_id],
    )?;
    for file in selected.iter().flat_map(|item| &item.files) {
        transaction.execute(
            "INSERT INTO daily_report_uncommitted_files (daily_report_id, uncommitted_file_id) VALUES (?1, ?2)",
            params![daily_report_id, file.id],
        )?;
    }
    Ok(())
}

fn validate_selection(
    files: &[UncommittedFile],
    input: &UncommittedSelectionInput,
    policy: &UncommittedPolicy,
) -> Result<Vec<UncommittedFile>, CommandError> {
    let metadata_ids: HashSet<i64> = input.file_ids.iter().copied().collect();
    let snippet_ids: HashSet<i64> = input.snippet_file_ids.iter().copied().collect();
    if metadata_ids.len() != input.file_ids.len()
        || snippet_ids.len() != input.snippet_file_ids.len()
    {
        return Err(CommandError::invalid_input("未提交文件选择不能重复。"));
    }
    if !snippet_ids.is_subset(&metadata_ids) {
        return Err(CommandError::invalid_input(
            "代码片段必须属于已勾选的未提交文件。",
        ));
    }
    if snippet_ids.len() > policy.max_files {
        return Err(CommandError::invalid_input(format!(
            "最多选择 {} 个代码片段文件，请取消部分文件后重试。",
            policy.max_files
        )));
    }
    let available: HashMap<i64, &UncommittedFile> =
        files.iter().map(|file| (file.id, file)).collect();
    if metadata_ids
        .iter()
        .any(|id| available.get(id).map(|file| !file.selected).unwrap_or(true))
    {
        return Err(CommandError::invalid_input(
            "未提交文件选择已变化，请保存选择或重新扫描。",
        ));
    }
    let mut selected = Vec::new();
    let mut total_bytes = 0_usize;
    for id in &input.file_ids {
        let mut file = (*available.get(id).expect("validated file id")).clone();
        if file.is_sensitive || file.is_binary {
            return Err(CommandError::invalid_input(format!(
                "{} 属于默认排除文件，不能加入发送材料。",
                file.path
            )));
        }
        if snippet_ids.contains(&id) {
            if !file.include_in_prompt
                || file.change_kind == "conflicted"
                || file.content_hash.is_none()
            {
                return Err(CommandError::invalid_input(format!(
                    "{} 的代码片段尚未确认，请加载、预览并保存选择。",
                    file.path
                )));
            }
            let snippet = file.snippet.as_deref().ok_or_else(|| {
                CommandError::invalid_input(format!("{} 的代码片段已失效，请重新加载。", file.path))
            })?;
            if file.snippet_hash.as_deref()
                != Some(format!("{:x}", Sha256::digest(snippet.as_bytes())).as_str())
            {
                return Err(CommandError::invalid_input(format!(
                    "{} 的代码片段校验失败，请重新扫描并加载。",
                    file.path
                )));
            }
            if snippet.len() > policy.max_file_bytes() {
                return Err(CommandError::invalid_input(format!(
                    "{} 的代码片段超过 {} KiB，请缩小范围。",
                    file.path, policy.max_file_kib
                )));
            }
            total_bytes = total_bytes.saturating_add(snippet.len());
        } else {
            file.snippet = None;
        }
        selected.push(file);
    }
    if total_bytes > policy.max_total_bytes() {
        return Err(CommandError::invalid_input(format!(
            "代码片段合计超过 {} KiB，请取消部分片段。",
            policy.max_total_kib
        )));
    }
    Ok(selected)
}

fn find_snapshot(
    connection: &Connection,
    repository_id: i64,
    report_date: &str,
) -> Result<Option<UncommittedSnapshot>, rusqlite::Error> {
    let Some((id, repository_alias, repository_path, report_date, scanned_at, test_status, created_at, updated_at)) = connection
        .query_row(
            "SELECT s.id, r.alias, r.path, s.report_date, s.scanned_at, s.test_status, s.created_at, s.updated_at
             FROM uncommitted_change_snapshots s
             JOIN repositories r ON r.id = s.repository_id
             WHERE s.repository_id = ?1 AND s.report_date = ?2",
            params![repository_id, report_date],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                ))
            },
        )
        .optional()? else {
        return Ok(None);
    };
    Ok(Some(UncommittedSnapshot {
        id,
        repository_id,
        repository_alias,
        repository_path,
        report_date: report_date.to_owned(),
        scanned_at,
        test_status,
        created_at,
        updated_at,
        files: files_for_snapshot(connection, id)?,
    }))
}

fn files_for_snapshot(
    connection: &Connection,
    snapshot_id: i64,
) -> Result<Vec<UncommittedFile>, rusqlite::Error> {
    let mut statement = connection.prepare(
        "SELECT id, path, change_kind, staged_status, added_lines, deleted_lines,
                is_binary, is_sensitive, selected, include_in_prompt, snippet, snippet_hash, content_hash
         FROM uncommitted_change_files WHERE snapshot_id = ?1 AND is_current = 1 ORDER BY path, change_kind",
    )?;
    let rows = statement.query_map(params![snapshot_id], map_file)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

fn map_file(row: &Row<'_>) -> rusqlite::Result<UncommittedFile> {
    Ok(UncommittedFile {
        id: row.get(0)?,
        path: row.get(1)?,
        change_kind: row.get(2)?,
        staged_status: row.get(3)?,
        added_lines: row.get(4)?,
        deleted_lines: row.get(5)?,
        is_binary: row.get(6)?,
        is_sensitive: row.get(7)?,
        selected: row.get(8)?,
        include_in_prompt: row.get(9)?,
        snippet: row.get(10)?,
        snippet_hash: row.get(11)?,
        content_hash: row.get(12)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::RepositoryInput;
    use crate::storage::{DailyGenerationRecord, SaveDailyReportInput};

    fn storage() -> (Storage, i64, tempfile::TempDir) {
        let directory = tempfile::tempdir().unwrap();
        let storage = Storage::open(directory.path().join("test.db")).unwrap();
        let repository = storage
            .save_repository(
                None,
                RepositoryInput {
                    path: directory.path().to_string_lossy().to_string(),
                    alias: "测试仓库".to_owned(),
                },
            )
            .unwrap();
        (storage, repository.id, directory)
    }

    fn file(path: &str, hash: &str) -> NewUncommittedFile {
        NewUncommittedFile {
            path: path.to_owned(),
            change_kind: "modified".to_owned(),
            staged_status: "unstaged".to_owned(),
            added_lines: 3,
            deleted_lines: 1,
            is_binary: false,
            is_sensitive: false,
            content_hash: Some(hash.to_owned()),
        }
    }

    #[test]
    fn selection_is_preserved_but_stale_snippets_are_reset() {
        let (storage, repository_id, _directory) = storage();
        storage
            .upsert_uncommitted_snapshot(
                repository_id,
                "2026-11-21",
                vec![file("src/main.rs", "hash-1")],
            )
            .unwrap();
        let uncommitted_file = storage
            .get_uncommitted_snapshot(repository_id, "2026-11-21")
            .unwrap()
            .unwrap()
            .files[0]
            .clone();
        storage
            .save_uncommitted_snippet(
                uncommitted_file.id,
                "diff --git a/src/main.rs b/src/main.rs",
                &format!(
                    "{:x}",
                    Sha256::digest(b"diff --git a/src/main.rs b/src/main.rs")
                ),
            )
            .unwrap();
        storage
            .save_uncommitted_selection(UncommittedSelectionInput {
                report_date: "2026-11-21".to_owned(),
                repository_id,
                file_ids: vec![uncommitted_file.id],
                snippet_file_ids: vec![uncommitted_file.id],
                test_status: "passed".to_owned(),
            })
            .unwrap();
        let unchanged = storage
            .upsert_uncommitted_snapshot(
                repository_id,
                "2026-11-21",
                vec![file("src/main.rs", "hash-1")],
            )
            .unwrap();
        assert!(unchanged.files[0].include_in_prompt);
        assert!(unchanged.files[0].snippet.is_some());
        storage
            .upsert_uncommitted_snapshot(
                repository_id,
                "2026-11-21",
                vec![file("src/main.rs", "hash-2")],
            )
            .unwrap();
        let updated = storage
            .get_uncommitted_snapshot(repository_id, "2026-11-21")
            .unwrap()
            .unwrap();
        assert!(updated.files[0].selected);
        assert!(!updated.files[0].include_in_prompt);
        assert!(updated.files[0].snippet.is_none());
        assert_eq!(updated.test_status, "passed");
    }

    #[test]
    fn daily_report_links_actual_uncommitted_files() {
        let (storage, repository_id, _directory) = storage();
        let file = storage
            .upsert_uncommitted_snapshot(
                repository_id,
                "2026-11-21",
                vec![file("src/main.rs", "hash-1")],
            )
            .unwrap()
            .files[0]
            .clone();
        let selection = UncommittedSelectionInput {
            report_date: "2026-11-21".to_owned(),
            repository_id,
            file_ids: vec![file.id],
            snippet_file_ids: vec![],
            test_status: "untested".to_owned(),
        };
        let report = storage
            .save_daily_report(SaveDailyReportInput {
                report_date: "2026-11-21".to_owned(),
                manual_input: "修改尚未提交".to_owned(),
                content: "进行中的修改".to_owned(),
                commit_ids: vec![],
                uncommitted: vec![selection.clone()],
                document_summary_ids: vec![],
            })
            .unwrap();
        let files = storage.daily_uncommitted_files(report.id).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "src/main.rs");
        storage
            .save_daily_generation(DailyGenerationRecord {
                report_date: "2026-11-21".to_owned(),
                manual_input: "修改尚未提交".to_owned(),
                content: "进行中的修改".to_owned(),
                model_raw_output: "进行中的修改".to_owned(),
                model_name: "test".to_owned(),
                prompt_snapshot: "prompt".to_owned(),
                input_materials: "{}".to_owned(),
                commit_ids: vec![],
                uncommitted: vec![selection],
                document_summary_ids: vec![],
            })
            .unwrap();
        assert_eq!(storage.daily_uncommitted_files(report.id).unwrap().len(), 1);
        storage
            .upsert_uncommitted_snapshot(repository_id, "2026-11-21", vec![])
            .unwrap();
        assert!(storage
            .get_uncommitted_snapshot(repository_id, "2026-11-21")
            .unwrap()
            .unwrap()
            .files
            .is_empty());
        let history = storage.daily_uncommitted_files(report.id).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].path, "src/main.rs");
        assert!(storage.uncommitted_file_by_id(file.id).unwrap().is_none());
    }

    #[test]
    fn rejects_unsaved_snippets_and_configured_size_overflow() {
        let (storage, repository_id, _directory) = storage();
        let file = storage
            .upsert_uncommitted_snapshot(
                repository_id,
                "2026-11-21",
                vec![file("src/main.rs", "hash-1")],
            )
            .unwrap()
            .files[0]
            .clone();
        let selection = UncommittedSelectionInput {
            report_date: "2026-11-21".to_owned(),
            repository_id,
            file_ids: vec![file.id],
            snippet_file_ids: vec![file.id],
            test_status: "untested".to_owned(),
        };
        assert!(storage
            .save_uncommitted_selection(selection.clone())
            .is_err());
        let snippet = "x".repeat(2048);
        storage
            .save_uncommitted_snippet(
                file.id,
                &snippet,
                &format!("{:x}", Sha256::digest(snippet.as_bytes())),
            )
            .unwrap();
        storage
            .save_uncommitted_selection(selection.clone())
            .unwrap();
        let selected = storage
            .selected_uncommitted("2026-11-21", &[selection.clone()])
            .unwrap();
        assert_eq!(
            selected[0].files[0].snippet.as_deref(),
            Some(snippet.as_str())
        );
        storage
            .save_uncommitted_policy(UncommittedPolicy {
                max_files: 3,
                max_file_kib: 12,
                max_total_kib: 1,
            })
            .unwrap();
        let overflow = storage.selected_uncommitted("2026-11-21", &[selection]);
        assert!(
            overflow.is_err(),
            "2 KiB 片段未触发 1 KiB 合计上限：{overflow:?}"
        );
    }
}
