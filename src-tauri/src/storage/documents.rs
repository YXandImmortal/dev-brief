use super::{mark_weekly_stale, now, Storage};
use crate::error::CommandError;
use crate::models::{
    DocumentDetail, DocumentItem, DocumentSnapshot, DocumentSource, DocumentSummary,
};
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row, Transaction};
use std::collections::HashSet;

#[derive(Debug)]
pub(crate) struct NewDocumentSnapshot {
    pub content_hash: String,
    pub extracted_text: String,
    pub size_bytes: u64,
    pub parser_name: String,
    pub parser_version: String,
}

#[derive(Debug)]
pub(crate) struct NewDocumentSummary {
    pub document_id: i64,
    pub snapshot_id: i64,
    pub summary_text: String,
    pub model_raw_output: String,
    pub model_name: String,
    pub prompt_snapshot: String,
    pub input_materials: String,
}

struct CurrentSummary {
    id: i64,
    snapshot_id: i64,
    text: String,
    raw_output: Option<String>,
    model_name: Option<String>,
    prompt: Option<String>,
    materials: String,
    generated_at: Option<String>,
}

impl Storage {
    pub fn list_documents(&self) -> Result<Vec<DocumentItem>, CommandError> {
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(
            "SELECT id, path, file_name, extension, work_status, note, removed,
                    created_at, updated_at
             FROM documents WHERE removed = 0 ORDER BY file_name COLLATE NOCASE, id",
        )?;
        let documents = statement
            .query_map([], map_document)?
            .collect::<Result<Vec<_>, _>>()?;
        documents
            .into_iter()
            .map(|document| hydrate_document(&connection, document))
            .collect()
    }

    pub fn get_document(&self, document_id: i64) -> Result<DocumentItem, CommandError> {
        let connection = self.lock_connection()?;
        document_by_id(&connection, document_id)?
            .ok_or_else(|| CommandError::not_found("未找到所选文档，请刷新文档列表。"))
    }

    pub fn get_document_detail(&self, document_id: i64) -> Result<DocumentDetail, CommandError> {
        let connection = self.lock_connection()?;
        let document = document_by_id(&connection, document_id)?
            .ok_or_else(|| CommandError::not_found("未找到所选文档，请刷新文档列表。"))?;
        let mut snapshot_statement = connection.prepare(
            "SELECT id, document_id, content_hash, extracted_text, char_count, size_bytes,
                    parser_name, parser_version, parse_status, parse_error, scanned_at, is_current
             FROM document_snapshots WHERE document_id = ?1 ORDER BY id DESC LIMIT 50",
        )?;
        let snapshots = snapshot_statement
            .query_map(params![document_id], map_snapshot)?
            .collect::<Result<Vec<_>, _>>()?;
        let mut summary_statement = connection.prepare(
            "SELECT m.id, s.document_id, m.snapshot_id, m.version, m.summary_text,
                    m.model_raw_output, m.model_name, m.prompt_snapshot, m.input_materials,
                    m.model_generated_at, m.work_status, m.note, m.status, m.is_current,
                    m.is_selected, m.created_at, m.updated_at
             FROM document_summaries m
             JOIN document_snapshots s ON s.id = m.snapshot_id
             WHERE s.document_id = ?1 ORDER BY m.id DESC LIMIT 50",
        )?;
        let summaries = summary_statement
            .query_map(params![document_id], map_summary)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(DocumentDetail {
            document,
            snapshots,
            summaries,
        })
    }

    pub(crate) fn upsert_document(
        &self,
        path: &str,
        file_name: &str,
        extension: &str,
    ) -> Result<i64, CommandError> {
        let connection = self.lock_connection()?;
        connection.execute(
            "INSERT INTO documents (
                path, file_name, extension, work_status, note, removed, created_at, updated_at
             ) VALUES (?1, ?2, ?3, 'editing', '', 0, ?4, ?4)
             ON CONFLICT(path) DO UPDATE SET
                file_name = excluded.file_name,
                extension = excluded.extension,
                removed = 0,
                updated_at = excluded.updated_at",
            params![path, file_name, extension, now()],
        )?;
        connection
            .query_row(
                "SELECT id FROM documents WHERE path = ?1 COLLATE NOCASE",
                params![path],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| CommandError::service("storage_error", "保存后未能读取文档档案。"))
    }

    pub(crate) fn record_document_snapshot(
        &self,
        document_id: i64,
        input: NewDocumentSnapshot,
    ) -> Result<DocumentItem, CommandError> {
        if input.content_hash.len() != 64 || input.extracted_text.trim().is_empty() {
            return Err(CommandError::invalid_input("文档快照内容不完整。"));
        }
        let char_count = input.extracted_text.chars().count();
        let mut connection = self.lock_connection()?;
        let transaction = connection.transaction()?;
        let existing: Option<(i64, bool)> = transaction
            .query_row(
                "SELECT id, is_current FROM document_snapshots
                 WHERE document_id = ?1 AND content_hash = ?2 AND parse_status = 'parsed'",
                params![document_id, input.content_hash],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        if let Some((snapshot_id, is_current)) = existing {
            if !is_current {
                transaction.execute(
                    "UPDATE document_snapshots SET is_current = 0 WHERE document_id = ?1",
                    params![document_id],
                )?;
                transaction.execute(
                    "UPDATE document_snapshots SET is_current = 1 WHERE id = ?1",
                    params![snapshot_id],
                )?;
                clear_document_summary_selections(&transaction, document_id)?;
                mark_document_weekly_stale(&transaction, document_id)?;
            }
        } else {
            transaction.execute(
                "UPDATE document_snapshots SET is_current = 0 WHERE document_id = ?1",
                params![document_id],
            )?;
            clear_document_summary_selections(&transaction, document_id)?;
            transaction.execute(
                "INSERT INTO document_snapshots (
                    document_id, content_hash, extracted_text, char_count, size_bytes,
                    parser_name, parser_version, parse_status, parse_error, scanned_at, is_current
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'parsed', NULL, ?8, 1)",
                params![
                    document_id,
                    input.content_hash,
                    input.extracted_text,
                    char_count as i64,
                    input.size_bytes as i64,
                    input.parser_name,
                    input.parser_version,
                    now()
                ],
            )?;
            mark_document_weekly_stale(&transaction, document_id)?;
        }
        transaction.commit()?;
        drop(connection);
        self.get_document(document_id)
    }

    pub(crate) fn record_document_parse_failure(
        &self,
        document_id: i64,
        content_hash: &str,
        size_bytes: u64,
        parser_name: &str,
        error: &str,
    ) -> Result<DocumentItem, CommandError> {
        let connection = self.lock_connection()?;
        connection.execute(
            "INSERT INTO document_snapshots (
                document_id, content_hash, extracted_text, char_count, size_bytes,
                parser_name, parser_version, parse_status, parse_error, scanned_at, is_current
             ) VALUES (?1, ?2, NULL, 0, ?3, ?4, 1, 'failed', ?5, ?6, 0)",
            params![
                document_id,
                content_hash,
                size_bytes as i64,
                parser_name,
                error,
                now()
            ],
        )?;
        drop(connection);
        self.get_document(document_id)
    }

    pub fn remove_document(&self, document_id: i64) -> Result<DocumentItem, CommandError> {
        let mut connection = self.lock_connection()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE documents SET removed = 1, updated_at = ?2 WHERE id = ?1",
            params![document_id, now()],
        )?;
        if affected == 0 {
            return Err(CommandError::not_found("未找到要移除的文档。"));
        }
        clear_document_summary_selections(&transaction, document_id)?;
        mark_document_weekly_stale(&transaction, document_id)?;
        transaction.commit()?;
        drop(connection);
        self.get_document(document_id)
    }

    pub fn update_document_status(
        &self,
        document_id: i64,
        work_status: &str,
        note: &str,
    ) -> Result<DocumentItem, CommandError> {
        if !matches!(work_status, "editing" | "review" | "completed") {
            return Err(CommandError::invalid_input("文档编写状态不正确。"));
        }
        if note.chars().count() > 2000 {
            return Err(CommandError::invalid_input(
                "文档补充说明不能超过 2000 个字符。",
            ));
        }
        let mut connection = self.lock_connection()?;
        let transaction = connection.transaction()?;
        let previous: Option<(String, String)> = transaction
            .query_row(
                "SELECT work_status, note FROM documents WHERE id = ?1 AND removed = 0",
                params![document_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some(previous) = previous else {
            return Err(CommandError::not_found("未找到可修改的文档。"));
        };
        if previous.0 != work_status || previous.1 != note {
            transaction.execute(
                "UPDATE documents SET work_status = ?2, note = ?3, updated_at = ?4 WHERE id = ?1",
                params![document_id, work_status, note, now()],
            )?;
            clear_document_summary_selections(&transaction, document_id)?;
            branch_current_summary(&transaction, document_id, None, work_status, note)?;
            mark_document_weekly_stale(&transaction, document_id)?;
        }
        transaction.commit()?;
        drop(connection);
        self.get_document(document_id)
    }

    pub(crate) fn create_document_summary(
        &self,
        input: NewDocumentSummary,
    ) -> Result<DocumentItem, CommandError> {
        if input.summary_text.trim().is_empty() || input.summary_text.chars().count() > 50_000 {
            return Err(CommandError::invalid_input(
                "文档摘要不能为空，且不能超过 50000 个字符。",
            ));
        }
        let mut connection = self.lock_connection()?;
        let transaction = connection.transaction()?;
        let document: Option<(String, String)> = transaction
            .query_row(
                "SELECT d.work_status, d.note FROM documents d
                 JOIN document_snapshots s ON s.document_id = d.id
                 WHERE d.id = ?1 AND s.id = ?2 AND d.removed = 0
                   AND s.is_current = 1 AND s.parse_status = 'parsed'",
                params![input.document_id, input.snapshot_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((work_status, note)) = document else {
            return Err(CommandError::invalid_input(
                "文档快照已变化或不可用，请重新解析后再生成摘要。",
            ));
        };
        let timestamp = now();
        let version: i64 = transaction.query_row(
            "SELECT COALESCE(MAX(version), 0) + 1 FROM document_summaries WHERE snapshot_id = ?1",
            params![input.snapshot_id],
            |row| row.get(0),
        )?;
        transaction.execute(
            "UPDATE document_summaries SET is_current = 0, is_selected = 0, updated_at = ?2
             WHERE snapshot_id = ?1",
            params![input.snapshot_id, timestamp],
        )?;
        clear_document_summary_selections(&transaction, input.document_id)?;
        transaction.execute(
            "INSERT INTO document_summaries (
                snapshot_id, version, summary_text, model_raw_output, model_name,
                prompt_snapshot, input_materials, model_generated_at, work_status, note,
                status, is_current, is_selected, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'draft', 1, 0, ?8, ?8)",
            params![
                input.snapshot_id,
                version,
                input.summary_text,
                input.model_raw_output,
                input.model_name,
                input.prompt_snapshot,
                input.input_materials,
                timestamp,
                work_status,
                note
            ],
        )?;
        mark_document_weekly_stale(&transaction, input.document_id)?;
        transaction.commit()?;
        drop(connection);
        self.get_document(input.document_id)
    }

    pub fn save_document_summary(
        &self,
        summary_id: i64,
        summary_text: &str,
    ) -> Result<DocumentItem, CommandError> {
        if summary_text.chars().count() > 50_000 {
            return Err(CommandError::invalid_input(
                "文档摘要不能超过 50000 个字符。",
            ));
        }
        let mut connection = self.lock_connection()?;
        let transaction = connection.transaction()?;
        let current: Option<(i64, String, String, String)> = transaction
            .query_row(
                "SELECT s.document_id, m.summary_text, d.work_status, d.note
                 FROM document_summaries m
                 JOIN document_snapshots s ON s.id = m.snapshot_id
                 JOIN documents d ON d.id = s.document_id
                 WHERE m.id = ?1 AND m.is_current = 1 AND s.is_current = 1
                   AND s.parse_status = 'parsed' AND d.removed = 0",
                params![summary_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?;
        let Some((document_id, previous, work_status, note)) = current else {
            return Err(CommandError::invalid_input(
                "该摘要已不是当前版本，请刷新后再编辑。",
            ));
        };
        if previous != summary_text {
            clear_document_summary_selections(&transaction, document_id)?;
            branch_current_summary(
                &transaction,
                document_id,
                Some(summary_text),
                &work_status,
                &note,
            )?;
            mark_document_weekly_stale(&transaction, document_id)?;
        }
        transaction.commit()?;
        drop(connection);
        self.get_document(document_id)
    }

    pub fn confirm_document_summary(
        &self,
        summary_id: i64,
        selected: bool,
    ) -> Result<DocumentItem, CommandError> {
        let mut connection = self.lock_connection()?;
        let transaction = connection.transaction()?;
        let source: Option<(i64, String, bool, bool)> = transaction
            .query_row(
                "SELECT s.document_id, m.summary_text, m.is_current, s.is_current
                 FROM document_summaries m JOIN document_snapshots s ON s.id = m.snapshot_id
                 WHERE m.id = ?1",
                params![summary_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?;
        let Some((document_id, text, summary_current, snapshot_current)) = source else {
            return Err(CommandError::not_found("未找到所选文档摘要。"));
        };
        if selected && (!summary_current || !snapshot_current || text.trim().is_empty()) {
            return Err(CommandError::invalid_input(
                "只有当前快照的非空摘要才能确认纳入日报。",
            ));
        }
        if selected {
            let available: bool = transaction.query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM documents d JOIN document_snapshots s ON s.document_id = d.id
                    JOIN document_summaries m ON m.snapshot_id = s.id
                    WHERE m.id = ?1 AND d.removed = 0 AND s.parse_status = 'parsed'
                 )",
                params![summary_id],
                |row| row.get(0),
            )?;
            if !available {
                return Err(CommandError::invalid_input("文档已移除或解析结果不可用。"));
            }
        }
        clear_document_summary_selections(&transaction, document_id)?;
        if selected {
            transaction.execute(
                "UPDATE document_summaries AS m SET status = 'confirmed', is_selected = 1,
                    work_status = (SELECT d.work_status FROM documents d
                        JOIN document_snapshots s ON s.document_id = d.id
                        WHERE s.id = m.snapshot_id),
                    note = (SELECT d.note FROM documents d
                        JOIN document_snapshots s ON s.document_id = d.id
                        WHERE s.id = m.snapshot_id),
                    updated_at = ?2
                 WHERE m.id = ?1 AND EXISTS (
                    SELECT 1 FROM documents d JOIN document_snapshots s ON s.document_id = d.id
                    WHERE s.id = m.snapshot_id AND d.removed = 0 AND s.parse_status = 'parsed'
                 )",
                params![summary_id, now()],
            )?;
        }
        mark_document_weekly_stale(&transaction, document_id)?;
        transaction.commit()?;
        drop(connection);
        self.get_document(document_id)
    }

    pub fn selected_document_summaries(
        &self,
        ids: &[i64],
    ) -> Result<Vec<DocumentSource>, CommandError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let unique = ids.iter().collect::<HashSet<_>>();
        if unique.len() != ids.len() || ids.len() > 50 {
            return Err(CommandError::invalid_input("文档摘要选择重复或数量过多。"));
        }
        let placeholders = (1..=ids.len())
            .map(|index| format!("?{index}"))
            .collect::<Vec<_>>()
            .join(",");
        let sql = format!(
            "SELECT m.id, d.id, s.id, m.version, d.file_name, m.work_status, m.note,
                    m.summary_text, s.content_hash, s.parser_name, s.parser_version,
                    m.is_current AND s.is_current
             FROM document_summaries m
             JOIN document_snapshots s ON s.id = m.snapshot_id
             JOIN documents d ON d.id = s.document_id
             WHERE m.id IN ({placeholders}) AND m.status = 'confirmed' AND m.is_selected = 1
               AND m.is_current = 1 AND s.is_current = 1 AND s.parse_status = 'parsed'
               AND d.removed = 0
             ORDER BY d.file_name COLLATE NOCASE, m.id"
        );
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(&sql)?;
        let sources = statement
            .query_map(params_from_iter(ids.iter()), map_document_source)?
            .collect::<Result<Vec<_>, _>>()?;
        if sources.len() != ids.len() {
            return Err(CommandError::invalid_input(
                "部分文档摘要未确认、已过期或已移除，请刷新文档材料后重新选择。",
            ));
        }
        let documents = sources
            .iter()
            .map(|source| source.document_id)
            .collect::<HashSet<_>>();
        if documents.len() != sources.len() {
            return Err(CommandError::invalid_input(
                "同一文档只能选择一个当前摘要版本。",
            ));
        }
        Ok(sources)
    }

    pub fn daily_documents(
        &self,
        daily_report_id: i64,
    ) -> Result<Vec<DocumentSource>, CommandError> {
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(
            "SELECT m.id, d.id, s.id, m.version, d.file_name, m.work_status, m.note,
                    m.summary_text, s.content_hash, s.parser_name, s.parser_version,
                    m.is_current AND s.is_current
             FROM daily_report_documents rd
             JOIN document_summaries m ON m.id = rd.document_summary_id
             JOIN document_snapshots s ON s.id = m.snapshot_id
             JOIN documents d ON d.id = s.document_id
             WHERE rd.daily_report_id = ?1 ORDER BY d.file_name COLLATE NOCASE, m.id",
        )?;
        let documents = statement
            .query_map(params![daily_report_id], map_document_source)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(documents)
    }
}

pub(crate) fn replace_daily_document_links(
    transaction: &Transaction<'_>,
    daily_report_id: i64,
    documents: &[DocumentSource],
) -> Result<(), CommandError> {
    transaction.execute(
        "DELETE FROM daily_report_documents WHERE daily_report_id = ?1",
        params![daily_report_id],
    )?;
    for document in documents {
        transaction.execute(
            "INSERT INTO daily_report_documents (daily_report_id, document_summary_id)
             VALUES (?1, ?2)",
            params![daily_report_id, document.summary_id],
        )?;
    }
    Ok(())
}

fn document_by_id(
    connection: &Connection,
    document_id: i64,
) -> Result<Option<DocumentItem>, CommandError> {
    let mut statement = connection.prepare(
        "SELECT id, path, file_name, extension, work_status, note, removed, created_at, updated_at
         FROM documents WHERE id = ?1",
    )?;
    let document = statement
        .query_row(params![document_id], map_document)
        .optional()?;
    document
        .map(|document| hydrate_document(connection, document))
        .transpose()
}

fn hydrate_document(
    connection: &Connection,
    mut document: DocumentItem,
) -> Result<DocumentItem, CommandError> {
    let mut snapshot_statement = connection.prepare(
        "SELECT id, document_id, content_hash, extracted_text, char_count, size_bytes,
                parser_name, parser_version, parse_status, parse_error, scanned_at, is_current
         FROM document_snapshots WHERE document_id = ?1 AND is_current = 1",
    )?;
    document.snapshot = snapshot_statement
        .query_row(params![document.id], map_snapshot)
        .optional()?;
    let mut summary_statement = connection.prepare(
        "SELECT m.id, s.document_id, m.snapshot_id, m.version, m.summary_text,
                m.model_raw_output, m.model_name, m.prompt_snapshot, m.input_materials,
                m.model_generated_at, m.work_status, m.note, m.status, m.is_current,
                m.is_selected, m.created_at, m.updated_at
         FROM document_summaries m JOIN document_snapshots s ON s.id = m.snapshot_id
         WHERE s.document_id = ?1 AND s.is_current = 1 AND m.is_current = 1",
    )?;
    document.summary = summary_statement
        .query_row(params![document.id], map_summary)
        .optional()?;
    let mut report_statement = connection.prepare(
        "SELECT DISTINCT rd.daily_report_id FROM daily_report_documents rd
         JOIN document_summaries m ON m.id = rd.document_summary_id
         JOIN document_snapshots s ON s.id = m.snapshot_id
         WHERE s.document_id = ?1 ORDER BY rd.daily_report_id",
    )?;
    document.daily_report_ids = report_statement
        .query_map(params![document.id], |row| row.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(document)
}

fn branch_current_summary(
    transaction: &Transaction<'_>,
    document_id: i64,
    summary_text: Option<&str>,
    work_status: &str,
    note: &str,
) -> Result<(), CommandError> {
    let current = transaction
        .query_row(
            "SELECT m.id, m.snapshot_id, m.summary_text, m.model_raw_output, m.model_name,
                    m.prompt_snapshot, m.input_materials, m.model_generated_at
             FROM document_summaries m JOIN document_snapshots s ON s.id = m.snapshot_id
             WHERE s.document_id = ?1 AND s.is_current = 1 AND m.is_current = 1",
            params![document_id],
            |row| {
                Ok(CurrentSummary {
                    id: row.get(0)?,
                    snapshot_id: row.get(1)?,
                    text: row.get(2)?,
                    raw_output: row.get(3)?,
                    model_name: row.get(4)?,
                    prompt: row.get(5)?,
                    materials: row.get(6)?,
                    generated_at: row.get(7)?,
                })
            },
        )
        .optional()?;
    let Some(current) = current else {
        return Ok(());
    };
    let linked: bool = transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM daily_report_documents WHERE document_summary_id = ?1)",
        params![current.id],
        |row| row.get(0),
    )?;
    let timestamp = now();
    let text = summary_text.unwrap_or(&current.text);
    if linked {
        let version: i64 = transaction.query_row(
            "SELECT COALESCE(MAX(version), 0) + 1 FROM document_summaries WHERE snapshot_id = ?1",
            params![current.snapshot_id],
            |row| row.get(0),
        )?;
        transaction.execute(
            "UPDATE document_summaries SET is_current = 0, is_selected = 0 WHERE id = ?1",
            params![current.id],
        )?;
        transaction.execute(
            "INSERT INTO document_summaries (
                snapshot_id, version, summary_text, model_raw_output, model_name,
                prompt_snapshot, input_materials, model_generated_at, work_status, note,
                status, is_current, is_selected, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'draft', 1, 0, ?11, ?11)",
            params![
                current.snapshot_id,
                version,
                text,
                current.raw_output,
                current.model_name,
                current.prompt,
                current.materials,
                current.generated_at,
                work_status,
                note,
                timestamp
            ],
        )?;
    } else {
        transaction.execute(
            "UPDATE document_summaries
             SET summary_text = ?2, work_status = ?3, note = ?4,
                 status = 'draft', is_selected = 0, updated_at = ?5
             WHERE id = ?1",
            params![current.id, text, work_status, note, timestamp],
        )?;
    }
    Ok(())
}

fn clear_document_summary_selections(
    transaction: &Transaction<'_>,
    document_id: i64,
) -> Result<(), CommandError> {
    transaction.execute(
        "UPDATE document_summaries SET is_selected = 0, updated_at = ?2
         WHERE snapshot_id IN (SELECT id FROM document_snapshots WHERE document_id = ?1)",
        params![document_id, now()],
    )?;
    Ok(())
}

fn mark_document_weekly_stale(
    transaction: &Transaction<'_>,
    document_id: i64,
) -> Result<(), CommandError> {
    let mut statement = transaction.prepare(
        "SELECT DISTINCT rd.daily_report_id FROM daily_report_documents rd
         JOIN document_summaries m ON m.id = rd.document_summary_id
         JOIN document_snapshots s ON s.id = m.snapshot_id
         WHERE s.document_id = ?1",
    )?;
    let report_ids = statement
        .query_map(params![document_id], |row| row.get::<_, i64>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(statement);
    for report_id in report_ids {
        mark_weekly_stale(transaction, report_id)?;
    }
    Ok(())
}

fn map_document(row: &Row<'_>) -> rusqlite::Result<DocumentItem> {
    Ok(DocumentItem {
        id: row.get(0)?,
        path: row.get(1)?,
        file_name: row.get(2)?,
        extension: row.get(3)?,
        work_status: row.get(4)?,
        note: row.get(5)?,
        removed: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
        snapshot: None,
        summary: None,
        daily_report_ids: Vec::new(),
    })
}

fn map_snapshot(row: &Row<'_>) -> rusqlite::Result<DocumentSnapshot> {
    Ok(DocumentSnapshot {
        id: row.get(0)?,
        document_id: row.get(1)?,
        content_hash: row.get(2)?,
        extracted_text: row.get(3)?,
        char_count: row.get::<_, i64>(4)? as usize,
        size_bytes: row.get::<_, i64>(5)? as u64,
        parser_name: row.get(6)?,
        parser_version: row.get(7)?,
        parse_status: row.get(8)?,
        parse_error: row.get(9)?,
        scanned_at: row.get(10)?,
        is_current: row.get(11)?,
    })
}

fn map_summary(row: &Row<'_>) -> rusqlite::Result<DocumentSummary> {
    Ok(DocumentSummary {
        id: row.get(0)?,
        document_id: row.get(1)?,
        snapshot_id: row.get(2)?,
        version: row.get(3)?,
        summary_text: row.get(4)?,
        model_raw_output: row.get(5)?,
        model_name: row.get(6)?,
        prompt_snapshot: row.get(7)?,
        input_materials: row.get(8)?,
        model_generated_at: row.get(9)?,
        work_status: row.get(10)?,
        note: row.get(11)?,
        status: row.get(12)?,
        is_current: row.get(13)?,
        is_selected: row.get(14)?,
        created_at: row.get(15)?,
        updated_at: row.get(16)?,
    })
}

fn map_document_source(row: &Row<'_>) -> rusqlite::Result<DocumentSource> {
    Ok(DocumentSource {
        summary_id: row.get(0)?,
        document_id: row.get(1)?,
        snapshot_id: row.get(2)?,
        summary_version: row.get(3)?,
        file_name: row.get(4)?,
        work_status: row.get(5)?,
        note: row.get(6)?,
        summary_text: row.get(7)?,
        content_hash: row.get(8)?,
        parser_name: row.get(9)?,
        parser_version: row.get(10)?,
        is_current: row.get(11)?,
    })
}
