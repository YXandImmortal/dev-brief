use super::{now, Storage};
use crate::error::CommandError;
use crate::models::{
    AuthorIdentity, AuthorIdentityInput, DocumentPolicy, GitSettingsInput, ModelSettings,
    ModelSettingsInput, PromptTemplate, PromptTemplateInput, ReminderRule, ReminderRuleInput,
    Repository, RepositoryInput, UncommittedPolicy,
};
use chrono::NaiveTime;
use rusqlite::{params, OptionalExtension, Row};
use std::collections::HashSet;
use std::path::Path;

impl Storage {
    pub fn list_repositories(&self) -> Result<Vec<Repository>, CommandError> {
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(
            "SELECT id, path, alias, enabled, created_at, updated_at
             FROM repositories ORDER BY alias COLLATE NOCASE, id",
        )?;
        let rows = statement.query_map([], map_repository)?;
        collect_rows(rows)
    }

    pub fn save_repository(
        &self,
        id: Option<i64>,
        input: RepositoryInput,
    ) -> Result<Repository, CommandError> {
        let alias = input.alias.trim();
        if alias.is_empty() || alias.chars().count() > 80 {
            return Err(CommandError::invalid_input(
                "仓库别名不能为空，且不能超过 80 个字符。",
            ));
        }
        let path = canonical_directory(&input.path)?;
        let connection = self.lock_connection()?;
        let timestamp = now();
        let repository_id = match id {
            Some(id) => {
                let affected = connection.execute(
                    "UPDATE repositories SET path = ?1, alias = ?2, updated_at = ?3 WHERE id = ?4",
                    params![path, alias, timestamp, id],
                )?;
                if affected == 0 {
                    return Err(CommandError::not_found("未找到要修改的仓库。"));
                }
                id
            }
            None => {
                connection.execute(
                    "INSERT INTO repositories (path, alias, enabled, created_at, updated_at)
                     VALUES (?1, ?2, 1, ?3, ?3)",
                    params![path, alias, timestamp],
                )?;
                connection.last_insert_rowid()
            }
        };
        find_repository(&connection, repository_id)?
            .ok_or_else(|| CommandError::not_found("保存后未能读取仓库。"))
    }

    pub fn set_repository_enabled(&self, id: i64, enabled: bool) -> Result<(), CommandError> {
        let connection = self.lock_connection()?;
        let affected = connection.execute(
            "UPDATE repositories SET enabled = ?1, updated_at = ?2 WHERE id = ?3",
            params![enabled, now(), id],
        )?;
        if affected == 0 {
            return Err(CommandError::not_found("未找到要修改的仓库。"));
        }
        Ok(())
    }

    pub fn delete_repository(&self, id: i64) -> Result<(), CommandError> {
        let connection = self.lock_connection()?;
        if connection.execute("DELETE FROM repositories WHERE id = ?1", params![id])? == 0 {
            return Err(CommandError::not_found("未找到要删除的仓库。"));
        }
        Ok(())
    }

    pub fn list_author_identities(&self) -> Result<Vec<AuthorIdentity>, CommandError> {
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(
            "SELECT id, email, username, aliases, created_at, updated_at
             FROM author_identities ORDER BY email COLLATE NOCASE, id",
        )?;
        let rows = statement.query_map([], map_author_identity)?;
        collect_rows(rows)
    }

    pub fn save_author_identity(
        &self,
        id: Option<i64>,
        input: AuthorIdentityInput,
    ) -> Result<AuthorIdentity, CommandError> {
        let email = input.email.trim().to_lowercase();
        if email.len() > 254 || !email.contains('@') || email.contains(char::is_whitespace) {
            return Err(CommandError::invalid_input("请输入有效的作者邮箱。"));
        }
        let username = input.username.trim().to_owned();
        let mut seen = HashSet::new();
        let aliases: Vec<String> = input
            .aliases
            .iter()
            .map(|alias| alias.trim())
            .filter(|alias| !alias.is_empty())
            .filter(|alias| seen.insert(alias.to_lowercase()))
            .map(str::to_owned)
            .collect();
        let aliases_json = serde_json::to_string(&aliases)
            .map_err(|_| CommandError::invalid_input("作者别名格式不正确。"))?;
        let connection = self.lock_connection()?;
        let timestamp = now();
        let identity_id = match id {
            Some(id) => {
                let affected = connection.execute(
                    "UPDATE author_identities
                     SET email = ?1, username = ?2, aliases = ?3, updated_at = ?4 WHERE id = ?5",
                    params![email, username, aliases_json, timestamp, id],
                )?;
                if affected == 0 {
                    return Err(CommandError::not_found("未找到要修改的作者身份。"));
                }
                id
            }
            None => {
                connection.execute(
                    "INSERT INTO author_identities (email, username, aliases, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?4)",
                    params![email, username, aliases_json, timestamp],
                )?;
                connection.last_insert_rowid()
            }
        };
        let mut statement = connection.prepare(
            "SELECT id, email, username, aliases, created_at, updated_at
             FROM author_identities WHERE id = ?1",
        )?;
        statement
            .query_row(params![identity_id], map_author_identity)
            .optional()?
            .ok_or_else(|| CommandError::not_found("保存后未能读取作者身份。"))
    }

    pub fn delete_author_identity(&self, id: i64) -> Result<(), CommandError> {
        let connection = self.lock_connection()?;
        if connection.execute("DELETE FROM author_identities WHERE id = ?1", params![id])? == 0 {
            return Err(CommandError::not_found("未找到要删除的作者身份。"));
        }
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, CommandError> {
        let connection = self.lock_connection()?;
        connection
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(CommandError::from)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), CommandError> {
        if key.is_empty() || key.len() > 100 {
            return Err(CommandError::invalid_input("设置项名称不正确。"));
        }
        let connection = self.lock_connection()?;
        connection.execute(
            "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value, now()],
        )?;
        Ok(())
    }

    pub fn setting_bool(&self, key: &str, default: bool) -> Result<bool, CommandError> {
        Ok(match self.get_setting(key)?.as_deref() {
            Some("true") => true,
            Some("false") => false,
            _ => default,
        })
    }

    pub fn setting_u64(&self, key: &str, default: u64) -> Result<u64, CommandError> {
        Ok(self
            .get_setting(key)?
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(default))
    }

    pub fn git_settings(&self) -> Result<GitSettingsInput, CommandError> {
        Ok(GitSettingsInput {
            git_path: self.get_setting("git_path")?.unwrap_or_default(),
            include_merges: self.setting_bool("include_merges", false)?,
            timeout_seconds: self.setting_u64("git_timeout_seconds", 20)?,
        })
    }

    pub fn save_git_settings(&self, input: GitSettingsInput) -> Result<(), CommandError> {
        if !(5..=120).contains(&input.timeout_seconds) {
            return Err(CommandError::invalid_input(
                "Git 超时时间应为 5 至 120 秒。",
            ));
        }
        self.set_setting("git_path", input.git_path.trim())?;
        self.set_setting("include_merges", &input.include_merges.to_string())?;
        self.set_setting("git_timeout_seconds", &input.timeout_seconds.to_string())?;
        Ok(())
    }

    pub fn uncommitted_policy(&self) -> Result<UncommittedPolicy, CommandError> {
        Ok(UncommittedPolicy {
            max_files: self.setting_u64("uncommitted_max_files", 3)? as usize,
            max_file_kib: self.setting_u64("uncommitted_max_file_kib", 12)? as usize,
            max_total_kib: self.setting_u64("uncommitted_max_total_kib", 24)? as usize,
        })
    }

    pub fn save_uncommitted_policy(&self, input: UncommittedPolicy) -> Result<(), CommandError> {
        if !(1..=10).contains(&input.max_files) {
            return Err(CommandError::invalid_input(
                "代码片段文件数应设置为 1 至 10 个。",
            ));
        }
        if !(1..=1024).contains(&input.max_file_kib) {
            return Err(CommandError::invalid_input(
                "单文件片段上限应设置为 1 至 1024 KiB。",
            ));
        }
        if !(1..=2048).contains(&input.max_total_kib) {
            return Err(CommandError::invalid_input(
                "片段合计上限应设置为 1 至 2048 KiB。",
            ));
        }
        self.set_setting("uncommitted_max_files", &input.max_files.to_string())?;
        self.set_setting("uncommitted_max_file_kib", &input.max_file_kib.to_string())?;
        self.set_setting(
            "uncommitted_max_total_kib",
            &input.max_total_kib.to_string(),
        )?;
        Ok(())
    }

    pub fn document_policy(&self) -> Result<DocumentPolicy, CommandError> {
        let sensitive_patterns = self
            .get_setting("document_sensitive_patterns")?
            .and_then(|value| serde_json::from_str::<Vec<String>>(&value).ok())
            .unwrap_or_default();
        Ok(DocumentPolicy {
            max_documents: self.setting_u64("document_max_documents", 10)? as usize,
            max_file_kib: self.setting_u64("document_max_file_kib", 2048)? as usize,
            max_document_chars: self.setting_u64("document_max_document_chars", 50_000)? as usize,
            max_total_chars: self.setting_u64("document_max_total_chars", 100_000)? as usize,
            sensitive_patterns,
        })
    }

    pub fn save_document_policy(&self, input: DocumentPolicy) -> Result<(), CommandError> {
        if !(1..=50).contains(&input.max_documents) {
            return Err(CommandError::invalid_input(
                "文档数量上限应设置为 1 至 50 个。",
            ));
        }
        if !(1..=10_240).contains(&input.max_file_kib) {
            return Err(CommandError::invalid_input(
                "单文件大小上限应设置为 1 至 10240 KiB。",
            ));
        }
        if !(100..=200_000).contains(&input.max_document_chars) {
            return Err(CommandError::invalid_input(
                "单文档字符上限应设置为 100 至 200000。",
            ));
        }
        if !(100..=500_000).contains(&input.max_total_chars)
            || input.max_total_chars < input.max_document_chars
        {
            return Err(CommandError::invalid_input(
                "合计字符上限应为 100 至 500000，且不能小于单文档上限。",
            ));
        }
        if input.sensitive_patterns.len() > 50
            || input.sensitive_patterns.iter().any(|pattern| {
                pattern.trim().is_empty()
                    || pattern.chars().count() > 100
                    || pattern.chars().any(char::is_control)
            })
        {
            return Err(CommandError::invalid_input(
                "敏感路径规则最多 50 条，每条应为 1 至 100 个非控制字符。",
            ));
        }
        let mut seen = HashSet::new();
        let patterns = input
            .sensitive_patterns
            .iter()
            .map(|pattern| pattern.trim().to_lowercase())
            .filter(|pattern| seen.insert(pattern.clone()))
            .collect::<Vec<_>>();
        let patterns = serde_json::to_string(&patterns)
            .map_err(|_| CommandError::invalid_input("敏感路径规则格式不正确。"))?;
        self.set_setting("document_max_documents", &input.max_documents.to_string())?;
        self.set_setting("document_max_file_kib", &input.max_file_kib.to_string())?;
        self.set_setting(
            "document_max_document_chars",
            &input.max_document_chars.to_string(),
        )?;
        self.set_setting(
            "document_max_total_chars",
            &input.max_total_chars.to_string(),
        )?;
        self.set_setting("document_sensitive_patterns", &patterns)?;
        Ok(())
    }

    pub fn model_settings(&self, has_api_key: bool) -> Result<ModelSettings, CommandError> {
        Ok(ModelSettings {
            base_url: self
                .get_setting("model_base_url")?
                .unwrap_or_else(|| "https://api.deepseek.com".to_owned()),
            model: self
                .get_setting("model_name")?
                .unwrap_or_else(|| "deepseek-chat".to_owned()),
            timeout_seconds: self.setting_u64("model_timeout_seconds", 120)?,
            max_tokens: self.setting_u64("model_max_tokens", 6000)?,
            has_api_key,
        })
    }

    pub fn save_model_settings(&self, input: ModelSettingsInput) -> Result<(), CommandError> {
        if input.model.trim().is_empty() || input.model.chars().count() > 120 {
            return Err(CommandError::invalid_input("模型名称不能为空。"));
        }
        if !(5..=300).contains(&input.timeout_seconds) {
            return Err(CommandError::invalid_input(
                "模型超时时间应为 5 至 300 秒。",
            ));
        }
        self.set_setting("model_base_url", input.base_url.trim())?;
        self.set_setting("model_name", input.model.trim())?;
        if !(256..=16_384).contains(&input.max_tokens) {
            return Err(CommandError::invalid_input(
                "模型输出上限应设置为 256 至 16384 tokens。",
            ));
        }
        self.set_setting("model_timeout_seconds", &input.timeout_seconds.to_string())?;
        self.set_setting("model_max_tokens", &input.max_tokens.to_string())?;
        Ok(())
    }

    pub fn list_prompt_templates(&self) -> Result<Vec<PromptTemplate>, CommandError> {
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(
            "SELECT id, kind, name, content, version, active, created_at, updated_at
             FROM prompt_templates WHERE active = 1 ORDER BY kind",
        )?;
        let rows = statement.query_map([], map_prompt_template)?;
        collect_rows(rows)
    }

    pub fn active_prompt(&self, kind: &str) -> Result<PromptTemplate, CommandError> {
        validate_prompt_kind(kind)?;
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(
            "SELECT id, kind, name, content, version, active, created_at, updated_at
             FROM prompt_templates WHERE kind = ?1 AND active = 1",
        )?;
        statement
            .query_row(params![kind], map_prompt_template)
            .optional()?
            .ok_or_else(|| CommandError::not_found("未找到启用的提示词模板，请在设置中重新配置。"))
    }

    pub fn save_prompt_template(
        &self,
        input: PromptTemplateInput,
    ) -> Result<PromptTemplate, CommandError> {
        validate_prompt_kind(&input.kind)?;
        if input.name.trim().is_empty() || input.content.trim().is_empty() {
            return Err(CommandError::invalid_input("模板名称和内容不能为空。"));
        }
        if input.content.chars().count() > 50_000 {
            return Err(CommandError::invalid_input(
                "提示词模板不能超过 50000 个字符。",
            ));
        }
        let mut connection = self.lock_connection()?;
        let timestamp = now();
        let transaction = connection.transaction()?;
        let version: i64 = transaction.query_row(
            "SELECT COALESCE(MAX(version), 0) + 1 FROM prompt_templates WHERE kind = ?1",
            params![input.kind],
            |row| row.get(0),
        )?;
        transaction.execute(
            "UPDATE prompt_templates SET active = 0, updated_at = ?1 WHERE kind = ?2",
            params![timestamp, input.kind],
        )?;
        transaction.execute(
            "INSERT INTO prompt_templates (
                kind, name, content, version, active, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, 1, ?5, ?5)",
            params![
                input.kind,
                input.name.trim(),
                input.content,
                version,
                timestamp
            ],
        )?;
        let id = transaction.last_insert_rowid();
        transaction.commit()?;
        let mut statement = connection.prepare(
            "SELECT id, kind, name, content, version, active, created_at, updated_at
             FROM prompt_templates WHERE id = ?1",
        )?;
        statement
            .query_row(params![id], map_prompt_template)
            .optional()?
            .ok_or_else(|| CommandError::not_found("保存后未能读取提示词模板。"))
    }

    pub fn list_reminder_rules(&self) -> Result<Vec<ReminderRule>, CommandError> {
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(
            "SELECT kind, enabled, weekdays, time_of_day, advance_minutes, catch_up, updated_at
             FROM reminder_rules ORDER BY CASE kind WHEN 'daily' THEN 1 WHEN 'company' THEN 2 ELSE 3 END",
        )?;
        let rows = statement.query_map([], map_reminder_rule)?;
        collect_rows(rows)
    }

    pub fn save_reminder_rule(&self, input: ReminderRuleInput) -> Result<(), CommandError> {
        validate_report_kind(&input.kind)?;
        if input.kind != "daily" && input.weekdays.len() != 1 {
            return Err(CommandError::invalid_input(
                "每类周报只能设置一个每周截止日。",
            ));
        }
        if input.weekdays.is_empty()
            || input
                .weekdays
                .iter()
                .any(|weekday| !(1..=7).contains(weekday))
        {
            return Err(CommandError::invalid_input("提醒日期配置不正确。"));
        }
        let unique: HashSet<_> = input.weekdays.iter().collect();
        if unique.len() != input.weekdays.len() {
            return Err(CommandError::invalid_input("提醒日期不能重复。"));
        }
        let time = NaiveTime::parse_from_str(&input.time_of_day, "%H:%M")
            .map_err(|_| CommandError::invalid_input("提醒时间格式应为 HH:MM。"))?;
        if time.format("%H:%M").to_string() != input.time_of_day {
            return Err(CommandError::invalid_input("提醒时间格式应为 HH:MM。"));
        }
        if !(0..=1440).contains(&input.advance_minutes) {
            return Err(CommandError::invalid_input(
                "提醒提前量应在 0 至 1440 分钟之间。",
            ));
        }
        let weekdays = serde_json::to_string(&input.weekdays)
            .map_err(|_| CommandError::invalid_input("提醒日期格式不正确。"))?;
        let connection = self.lock_connection()?;
        connection.execute(
            "UPDATE reminder_rules SET enabled = ?1, weekdays = ?2, time_of_day = ?3,
             advance_minutes = ?4, catch_up = ?5, updated_at = ?6 WHERE kind = ?7",
            params![
                input.enabled,
                weekdays,
                input.time_of_day,
                input.advance_minutes,
                input.catch_up,
                now(),
                input.kind
            ],
        )?;
        Ok(())
    }
}

fn canonical_directory(path: &str) -> Result<String, CommandError> {
    let path = Path::new(path.trim());
    if !path.is_absolute() || !path.is_dir() {
        return Err(CommandError::invalid_input("请选择存在的仓库目录。"));
    }
    dunce::canonicalize(path)
        .map(|path| path.to_string_lossy().to_string())
        .map_err(|_| CommandError::invalid_input("仓库目录不存在或当前不可访问。"))
}

fn find_repository(
    connection: &rusqlite::Connection,
    id: i64,
) -> Result<Option<Repository>, rusqlite::Error> {
    let mut statement = connection.prepare(
        "SELECT id, path, alias, enabled, created_at, updated_at FROM repositories WHERE id = ?1",
    )?;
    statement.query_row(params![id], map_repository).optional()
}

fn map_repository(row: &Row<'_>) -> rusqlite::Result<Repository> {
    Ok(Repository {
        id: row.get(0)?,
        path: row.get(1)?,
        alias: row.get(2)?,
        enabled: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

fn map_author_identity(row: &Row<'_>) -> rusqlite::Result<AuthorIdentity> {
    let aliases: String = row.get(3)?;
    Ok(AuthorIdentity {
        id: row.get(0)?,
        email: row.get(1)?,
        username: row.get(2)?,
        aliases: serde_json::from_str(&aliases).unwrap_or_default(),
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

fn map_prompt_template(row: &Row<'_>) -> rusqlite::Result<PromptTemplate> {
    Ok(PromptTemplate {
        id: row.get(0)?,
        kind: row.get(1)?,
        name: row.get(2)?,
        content: row.get(3)?,
        version: row.get(4)?,
        active: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

fn map_reminder_rule(row: &Row<'_>) -> rusqlite::Result<ReminderRule> {
    let weekdays: String = row.get(2)?;
    Ok(ReminderRule {
        kind: row.get(0)?,
        enabled: row.get(1)?,
        weekdays: serde_json::from_str(&weekdays).unwrap_or_default(),
        time_of_day: row.get(3)?,
        advance_minutes: row.get(4)?,
        catch_up: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

fn collect_rows<T>(
    rows: impl Iterator<Item = Result<T, rusqlite::Error>>,
) -> Result<Vec<T>, CommandError> {
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(CommandError::from)
}

pub(crate) fn validate_prompt_kind(kind: &str) -> Result<(), CommandError> {
    if matches!(kind, "daily" | "company" | "school" | "document_summary") {
        Ok(())
    } else {
        Err(CommandError::invalid_input("提示词模板类型不正确。"))
    }
}

pub(crate) fn validate_report_kind(kind: &str) -> Result<(), CommandError> {
    if matches!(kind, "daily" | "company" | "school") {
        Ok(())
    } else {
        Err(CommandError::invalid_input("报告类型不正确。"))
    }
}
