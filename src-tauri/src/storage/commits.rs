use super::{now, Storage};
use crate::error::CommandError;
use crate::models::CommitSnapshot;
use rusqlite::{params, params_from_iter, OptionalExtension, Row, ToSql};

#[derive(Debug)]
pub struct NewCommit {
    pub repository_id: i64,
    pub commit_hash: String,
    pub author_name: String,
    pub author_email: String,
    pub committer_name: String,
    pub committer_email: String,
    pub committed_at: String,
    pub report_date: String,
    pub subject: String,
    pub body: String,
    pub is_merge: bool,
    pub branches: Vec<String>,
    pub selected: bool,
}

impl Storage {
    pub fn upsert_commit(&self, input: NewCommit) -> Result<CommitSnapshot, CommandError> {
        if input.commit_hash.len() < 7 || input.report_date.len() != 10 {
            return Err(CommandError::invalid_input("提交快照数据不完整。"));
        }
        let branches = serde_json::to_string(&input.branches)
            .map_err(|_| CommandError::invalid_input("提交分支信息格式不正确。"))?;
        let connection = self.lock_connection()?;
        connection.execute(
            "INSERT INTO commits (
                repository_id, commit_hash, author_name, author_email, committer_name,
                committer_email, committed_at, report_date, subject, body, is_merge,
                branches, scanned_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT(repository_id, commit_hash) DO UPDATE SET
                author_name = excluded.author_name,
                author_email = excluded.author_email,
                committer_name = excluded.committer_name,
                committer_email = excluded.committer_email,
                committed_at = excluded.committed_at,
                report_date = excluded.report_date,
                subject = excluded.subject,
                body = excluded.body,
                is_merge = excluded.is_merge,
                branches = excluded.branches,
                scanned_at = excluded.scanned_at",
            params![
                input.repository_id,
                input.commit_hash,
                input.author_name,
                input.author_email,
                input.committer_name,
                input.committer_email,
                input.committed_at,
                input.report_date,
                input.subject,
                input.body,
                input.is_merge,
                branches,
                now()
            ],
        )?;
        find_commit(
            &connection,
            input.repository_id,
            &input.commit_hash,
            input.selected,
        )?
        .ok_or_else(|| CommandError::not_found("保存后未能读取提交快照。"))
    }

    pub fn commits_by_ids(
        &self,
        report_date: &str,
        ids: &[i64],
    ) -> Result<Vec<CommitSnapshot>, CommandError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let placeholders = (2..=ids.len() + 1)
            .map(|index| format!("?{index}"))
            .collect::<Vec<_>>()
            .join(",");
        let sql = format!(
            "SELECT c.id, c.repository_id, r.alias, r.path, c.commit_hash,
                    c.author_name, c.author_email, c.committer_name, c.committer_email,
                    c.committed_at, c.report_date, c.subject, c.body, c.is_merge, c.branches
             FROM commits c JOIN repositories r ON r.id = c.repository_id
             WHERE c.report_date = ?1 AND c.id IN ({placeholders})
             ORDER BY c.committed_at, c.id"
        );
        let mut parameters: Vec<&dyn ToSql> = vec![&report_date];
        parameters.extend(ids.iter().map(|id| id as &dyn ToSql));
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(&sql)?;
        let rows =
            statement.query_map(params_from_iter(parameters), |row| map_commit(row, true))?;
        let commits = rows.collect::<Result<Vec<_>, _>>()?;
        if commits.len() != ids.iter().collect::<std::collections::HashSet<_>>().len() {
            return Err(CommandError::invalid_input(
                "部分所选提交不存在或不属于当前报告日期，请重新扫描后选择。",
            ));
        }
        Ok(commits)
    }

    pub fn daily_commits(&self, daily_report_id: i64) -> Result<Vec<CommitSnapshot>, CommandError> {
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(
            "SELECT c.id, c.repository_id, r.alias, r.path, c.commit_hash,
                    c.author_name, c.author_email, c.committer_name, c.committer_email,
                    c.committed_at, c.report_date, c.subject, c.body, c.is_merge, c.branches
             FROM daily_report_commits drc
             JOIN commits c ON c.id = drc.commit_id
             JOIN repositories r ON r.id = c.repository_id
             WHERE drc.daily_report_id = ?1 ORDER BY c.committed_at, c.id",
        )?;
        let rows = statement.query_map(params![daily_report_id], |row| map_commit(row, true))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }
}

fn find_commit(
    connection: &rusqlite::Connection,
    repository_id: i64,
    hash: &str,
    selected: bool,
) -> Result<Option<CommitSnapshot>, rusqlite::Error> {
    let mut statement = connection.prepare(
        "SELECT c.id, c.repository_id, r.alias, r.path, c.commit_hash,
                c.author_name, c.author_email, c.committer_name, c.committer_email,
                c.committed_at, c.report_date, c.subject, c.body, c.is_merge, c.branches
         FROM commits c JOIN repositories r ON r.id = c.repository_id
         WHERE c.repository_id = ?1 AND c.commit_hash = ?2",
    )?;
    statement
        .query_row(params![repository_id, hash], |row| {
            map_commit(row, selected)
        })
        .optional()
}

fn map_commit(row: &Row<'_>, selected: bool) -> rusqlite::Result<CommitSnapshot> {
    let hash: String = row.get(4)?;
    let branches: String = row.get(14)?;
    Ok(CommitSnapshot {
        id: row.get(0)?,
        repository_id: row.get(1)?,
        repository_alias: row.get(2)?,
        repository_path: row.get(3)?,
        short_hash: hash.chars().take(8).collect(),
        commit_hash: hash,
        author_name: row.get(5)?,
        author_email: row.get(6)?,
        committer_name: row.get(7)?,
        committer_email: row.get(8)?,
        committed_at: row.get(9)?,
        report_date: row.get(10)?,
        subject: row.get(11)?,
        body: row.get(12)?,
        is_merge: row.get(13)?,
        branches: serde_json::from_str(&branches).unwrap_or_default(),
        selected,
    })
}
