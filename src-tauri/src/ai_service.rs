use crate::credential_service;
use crate::error::CommandError;
use crate::models::{
    CommitSnapshot, GenerateDailyInput, GenerationPreview, ModelSettings, OperationResult,
    WorkdayStatus,
};
use crate::storage::{DailyGenerationRecord, DailyReport, Storage};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ChatResponse {
    pub content: String,
    pub http_status: u16,
    pub request_id: Option<String>,
    pub finish_reason: Option<String>,
    pub elapsed_ms: u64,
    pub prompt_chars: usize,
    pub content_chars: usize,
    pub reasoning_chars: usize,
    pub completion_tokens: Option<u64>,
}

pub fn daily_preview(
    storage: &Storage,
    input: &GenerateDailyInput,
) -> Result<GenerationPreview, CommandError> {
    crate::storage::validate_report_date(&input.report_date)?;
    crate::storage::validate_lengths(&input.manual_input, "")?;
    let commits = storage.commits_by_ids(&input.report_date, &input.commit_ids)?;
    let uncommitted = storage.selected_uncommitted(&input.report_date, &input.uncommitted)?;
    let document_summaries = storage.selected_document_summaries(&input.document_summary_ids)?;
    let template = storage.active_prompt("daily")?;
    let settings = storage.model_settings(credential_service::has_api_key()?)?;
    validate_model_url(&settings)?;
    let commit_text = format_commits(&commits);
    let uncommitted_text = format_uncommitted(&uncommitted);
    let document_text = format_document_summaries(&document_summaries);
    let workday_status = crate::workday_service::get_status(storage, &input.report_date)?;
    let materials = daily_materials(
        &input.report_date,
        &input.manual_input,
        &commits,
        &uncommitted,
        &document_summaries,
        &workday_status,
    )?;
    let mut variables = HashMap::from([
        ("reportType".to_owned(), "公司日报".to_owned()),
        ("date".to_owned(), input.report_date.clone()),
        ("commits".to_owned(), commit_text),
        (
            "manualInput".to_owned(),
            if input.manual_input.trim().is_empty() {
                "（用户未补充手工工作内容）".to_owned()
            } else {
                input.manual_input.clone()
            },
        ),
    ]);
    let prompt = format!(
        "{}\n\n{}\n\n{}\n\n日历状态：{}（{}）\n未提交修改仅表示进行中的修改或待验证工作，不得写成已完成或已通过测试；测试状态只能采用下方用户标记。\n文档摘要仅作为对应文档的工作事实，编写状态只能采用用户标记；不得把文档内容推断为已通过测试。",
        render_template(&template.content, &mut variables),
        uncommitted_text,
        document_text,
        workday_status.label,
        if workday_status.reason.is_empty() {
            "用户提供的日历事实"
        } else {
            &workday_status.reason
        }
    );
    Ok(GenerationPreview {
        prompt,
        materials,
        model: settings.model,
        template_id: template.id,
        template_version: template.version,
    })
}

pub async fn generate_daily(
    storage: &Storage,
    input: GenerateDailyInput,
) -> Result<DailyReport, CommandError> {
    let api_key = credential_api_key(storage, "daily_report")?;
    generate_daily_with_key(storage, input, &api_key).await
}

async fn generate_daily_with_key(
    storage: &Storage,
    input: GenerateDailyInput,
    api_key: &str,
) -> Result<DailyReport, CommandError> {
    if let Some(existing) = storage.get_daily_report(&input.report_date)? {
        if !existing.content.trim().is_empty() && !input.allow_overwrite {
            return Err(CommandError::service(
                "overwrite_required",
                "当前已有草稿，重新生成会把旧稿保存为历史版本。请确认后继续。",
            ));
        }
    }
    let preview = daily_preview(storage, &input)?;
    let settings = storage.model_settings(true)?;
    let output = request_chat_logged(storage, &settings, api_key, &preview.prompt, "daily_report")
        .await?
        .content;
    let report = storage.save_daily_generation(DailyGenerationRecord {
        report_date: input.report_date,
        manual_input: input.manual_input,
        content: output.clone(),
        model_raw_output: output,
        model_name: settings.model.clone(),
        prompt_snapshot: preview.prompt,
        input_materials: preview.materials,
        commit_ids: input.commit_ids,
        uncommitted: input.uncommitted,
        document_summary_ids: input.document_summary_ids,
    })?;
    storage.log(
        "info",
        "daily_report.generated",
        "日报草稿已保存",
        json!({"reportId": report.id, "reportDate": report.report_date, "model": settings.model.clone()}),
    );
    Ok(report)
}

pub async fn test_connection(storage: &Storage) -> Result<OperationResult, CommandError> {
    let settings = storage.model_settings(true)?;
    validate_model_url(&settings)?;
    let api_key = credential_api_key(storage, "connection_test")?;
    request_chat_logged(
        storage,
        &settings,
        &api_key,
        "请仅回复 OK，用于验证 API 连接。",
        "connection_test",
    )
    .await?;
    Ok(OperationResult {
        success: true,
        message: format!("连接成功，模型 {} 已返回有效响应。", settings.model),
        path: None,
    })
}

fn daily_materials(
    report_date: &str,
    manual_input: &str,
    commits: &[CommitSnapshot],
    uncommitted: &[crate::storage::uncommitted::SelectedUncommitted],
    document_summaries: &[crate::models::DocumentSource],
    workday_status: &WorkdayStatus,
) -> Result<String, CommandError> {
    let materials = json!({
        "reportType": "公司日报",
        "date": report_date,
        "manualInput": manual_input,
        "workdayStatus": workday_status,
        "commits": commits.iter().map(|commit| json!({
            "repository": commit.repository_alias,
            "hash": commit.commit_hash,
            "authorName": commit.author_name,
            "authorEmail": commit.author_email,
            "committedAt": commit.committed_at,
            "subject": commit.subject,
            "body": commit.body,
            "isMerge": commit.is_merge,
            "branches": commit.branches,
        })).collect::<Vec<_>>(),
        "uncommittedChanges": uncommitted.iter().map(|repository| json!({
            "repository": repository.repository_alias,
            "workInProgress": true,
            "testStatus": repository.test_status,
            "testStatusSource": if repository.test_status == "passed" { "用户明确确认" } else { "用户标记；工具未执行测试" },
            "files": repository.files.iter().map(|file| json!({
                "path": file.path,
                "changeKind": file.change_kind,
                "stagedStatus": file.staged_status,
                "addedLines": file.added_lines,
                "deletedLines": file.deleted_lines,
                "contentHash": file.content_hash,
                "snippet": if file.include_in_prompt { file.snippet.as_deref() } else { None },
            })).collect::<Vec<_>>()
        })).collect::<Vec<_>>(),
        "documentSummaries": document_summaries.iter().map(|document| json!({
            "summaryId": document.summary_id,
            "summaryVersion": document.summary_version,
            "fileName": document.file_name,
            "workStatus": document.work_status,
            "workStatusSource": "用户明确标记",
            "note": document.note,
            "summary": document.summary_text,
            "contentHash": document.content_hash,
            "parserName": document.parser_name,
            "parserVersion": document.parser_version,
        })).collect::<Vec<_>>()
    });
    serde_json::to_string_pretty(&materials)
        .map_err(|_| CommandError::invalid_input("无法组装发送材料，请检查输入内容。"))
}

fn format_commits(commits: &[CommitSnapshot]) -> String {
    if commits.is_empty() {
        return "（未选择 Git 提交；空提交日也可以依据手工描述生成报告）".to_owned();
    }
    commits
        .iter()
        .map(|commit| {
            format!(
                "仓库：{}\n哈希：{}\n作者：{} <{}>\n提交时间：{}\n合并提交：{}\n分支：{}\n提交说明：{}",
                commit.repository_alias,
                commit.commit_hash,
                commit.author_name,
                commit.author_email,
                commit.committed_at,
                if commit.is_merge { "是" } else { "否" },
                if commit.branches.is_empty() {
                    "未记录".to_owned()
                } else {
                    commit.branches.join("、")
                },
                commit.body
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n---\n\n")
}

fn format_document_summaries(documents: &[crate::models::DocumentSource]) -> String {
    if documents.is_empty() {
        return "文档摘要：未选择，或没有已确认的文档摘要。".to_owned();
    }
    let sections = documents
        .iter()
        .map(|document| {
            let work_status = match document.work_status.as_str() {
                "completed" => "已完成（用户明确标记）",
                "review" => "待审核（用户明确标记）",
                _ => "编写中（用户明确标记）",
            };
            format!(
                "文档名称：{}\n摘要版本：v{}\n编写状态：{}\n用户说明：{}\n内容哈希：{}\n解析器：{} v{}\n已确认摘要：\n{}",
                document.file_name,
                document.summary_version,
                work_status,
                if document.note.trim().is_empty() {
                    "无"
                } else {
                    &document.note
                },
                document.content_hash,
                document.parser_name,
                document.parser_version,
                document.summary_text
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n---\n\n");
    format!("已确认文档摘要（不包含原始文档全文）：\n{sections}")
}

fn format_uncommitted(repositories: &[crate::storage::uncommitted::SelectedUncommitted]) -> String {
    if repositories.is_empty() {
        return "未提交修改：未选择，或未扫描到变更。".to_owned();
    }
    let mut sections = vec!["未提交修改（进行中的修改，不代表已完成）：".to_owned()];
    for repository in repositories {
        let status = match repository.test_status.as_str() {
            "pending" => "待测试",
            "passed" => "已通过（用户明确确认；工具未执行测试）",
            _ => "未测试",
        };
        sections.push(format!(
            "仓库：{}\n测试状态：{}\n变更文件数：{}",
            repository.repository_alias,
            status,
            repository.files.len()
        ));
        for file in &repository.files {
            sections.push(format!(
                "文件：{}\n变更类型：{}\n暂存状态：{}\n增加行数：{}\n删除行数：{}",
                file.path,
                file.change_kind,
                file.staged_status,
                file.added_lines,
                file.deleted_lines
            ));
            if file.include_in_prompt {
                if let Some(snippet) = &file.snippet {
                    sections.push(format!("用户主动选择的 diff 片段：\n{snippet}"));
                }
            }
        }
    }
    sections.join("\n\n")
}

pub(crate) fn render_template(template: &str, variables: &mut HashMap<String, String>) -> String {
    let mut rendered = template.to_owned();
    for (key, value) in variables.drain() {
        rendered = rendered.replace(&format!("{{{{{key}}}}}"), &value);
    }
    rendered
}

pub(crate) fn validate_model_url(settings: &ModelSettings) -> Result<(), CommandError> {
    let url = reqwest::Url::parse(settings.base_url.trim())
        .map_err(|_| CommandError::invalid_input("API 基础地址格式不正确。"))?;
    if url.scheme() != "https" || url.host_str().is_none() {
        return Err(CommandError::invalid_input(
            "DeepSeek 接口必须使用有效的 HTTPS 地址。",
        ));
    }
    Ok(())
}

fn http_client(settings: &ModelSettings) -> Result<reqwest::Client, CommandError> {
    let builder = reqwest::Client::builder().timeout(Duration::from_secs(settings.timeout_seconds));
    #[cfg(test)]
    let builder = builder.danger_accept_invalid_certs(true);
    builder
        .build()
        .map_err(|_| CommandError::service("network_error", "无法初始化网络客户端。"))
}

pub(crate) async fn request_chat(
    settings: &ModelSettings,
    api_key: &str,
    prompt: &str,
) -> Result<ChatResponse, CommandError> {
    validate_model_url(settings)?;
    let started = Instant::now();
    let endpoint = format!(
        "{}/chat/completions",
        settings.base_url.trim_end_matches('/')
    );
    let client = http_client(settings)?;
    let response = client
        .post(endpoint)
        .bearer_auth(api_key)
        .json(&json!({
            "model": settings.model,
            "messages": [{"role": "user", "content": prompt}],
            "temperature": 0.2,
            "max_tokens": settings.max_tokens,
            "stream": false
        }))
        .send()
        .await
        .map_err(|error| {
            let details = json!({
                "model": settings.model,
                "promptChars": prompt.chars().count(),
                "elapsedMs": started.elapsed().as_millis() as u64,
            });
            if error.is_timeout() {
                CommandError::service(
                    "request_timeout",
                    format!(
                        "请求超过 {} 秒，请检查网络后手动重试。当前内容未丢失。",
                        settings.timeout_seconds
                    ),
                )
            } else {
                CommandError::service(
                    "network_error",
                    "无法连接 DeepSeek 接口，请检查网络、代理和接口地址。当前内容未丢失。",
                )
            }
            .with_details(details)
        })?;
    let status = response.status();
    let request_id = response
        .headers()
        .get("x-request-id")
        .or_else(|| response.headers().get("x-ds-request-id"))
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let body = response.text().await.map_err(|_| {
        CommandError::service(
            "invalid_response",
            "DeepSeek 返回了无法读取的响应，请稍后重试或检查兼容接口。",
        )
        .with_details(json!({
            "httpStatus": status.as_u16(),
            "requestId": request_id,
            "elapsedMs": started.elapsed().as_millis() as u64,
        }))
    })?;
    if !status.is_success() {
        let code = match status.as_u16() {
            401 | 403 => "authentication_failed",
            402 => "insufficient_balance",
            429 => "rate_limited",
            _ => "api_error",
        };
        let message = match status.as_u16() {
            401 | 403 => "API Key 无效或没有访问权限，请检查模型设置。",
            402 => "API 账户余额不足或计费不可用，请检查账户状态。",
            429 => "请求受到限流，请稍后手动重试。",
            400 => "接口拒绝了请求，请检查模型名称和提示词配置。",
            500..=599 => "DeepSeek 服务暂时异常，请稍后手动重试。",
            _ => "DeepSeek 请求失败，请检查接口配置后重试。",
        };
        let api_message = api_error_message(&body, api_key);
        return Err(CommandError::service(
            code,
            match &api_message {
                Some(detail) => format!("{message}（HTTP {}）接口信息：{detail}", status.as_u16()),
                None => format!("{message}（HTTP {}）", status.as_u16()),
            },
        )
        .with_details(json!({
            "model": settings.model,
            "httpStatus": status.as_u16(),
            "requestId": request_id,
            "elapsedMs": started.elapsed().as_millis() as u64,
            "promptChars": prompt.chars().count(),
            "apiMessage": api_message,
        })));
    }
    let body: Value = serde_json::from_str(&body).map_err(|_| {
        CommandError::service(
            "invalid_response",
            "DeepSeek 返回了无法解析的响应，请稍后重试或检查兼容接口。",
        )
        .with_details(json!({
            "httpStatus": status.as_u16(),
            "requestId": request_id,
            "elapsedMs": started.elapsed().as_millis() as u64,
        }))
    })?;
    let choice = body
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .ok_or_else(|| {
            CommandError::service("invalid_response", "接口响应中没有有效的报告选项。")
                .with_details(json!({"httpStatus": status.as_u16(), "requestId": request_id}))
        })?;
    let finish_reason = choice
        .get("finish_reason")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let message = choice.get("message");
    let content = message
        .and_then(|message| message.get("content"))
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default();
    let reasoning_chars = message
        .and_then(|message| message.get("reasoning_content"))
        .and_then(Value::as_str)
        .map(|reasoning| reasoning.chars().count())
        .unwrap_or(0);
    let completion_tokens = body
        .get("usage")
        .and_then(|usage| usage.get("completion_tokens"))
        .and_then(Value::as_u64);
    let details = json!({
        "model": settings.model,
        "httpStatus": status.as_u16(),
        "requestId": request_id,
        "finishReason": finish_reason,
        "elapsedMs": started.elapsed().as_millis() as u64,
        "promptChars": prompt.chars().count(),
        "contentChars": content.chars().count(),
        "reasoningChars": reasoning_chars,
        "completionTokens": completion_tokens,
    });
    if finish_reason.as_deref() == Some("length") {
        return Err(CommandError::service(
            "response_truncated",
            if content.is_empty() {
                "模型的推理内容已耗尽输出上限，尚未生成正文。请提高输出上限或减少材料后重试；当前草稿未改变。"
            } else {
                "模型输出达到上限并被截断，未保存这份不完整报告。请提高输出上限或手动重试。"
            },
        )
        .with_details(details));
    }
    if content.is_empty() {
        return Err(CommandError::service(
            "invalid_response",
            "接口响应中没有有效的报告文本，请检查模型兼容性或重试。",
        )
        .with_details(details));
    }
    Ok(ChatResponse {
        content: content.to_owned(),
        http_status: status.as_u16(),
        request_id,
        finish_reason,
        elapsed_ms: started.elapsed().as_millis() as u64,
        prompt_chars: prompt.chars().count(),
        content_chars: content.chars().count(),
        reasoning_chars,
        completion_tokens,
    })
}

pub(crate) fn credential_api_key(
    storage: &Storage,
    operation: &str,
) -> Result<String, CommandError> {
    credential_service::api_key().map_err(|error| {
        storage.log(
            "error",
            "ai.credentials.failed",
            "无法读取模型凭据",
            json!({"operation": operation, "errorCode": error.code}),
        );
        error
    })
}

pub(crate) async fn request_chat_logged(
    storage: &Storage,
    settings: &ModelSettings,
    api_key: &str,
    prompt: &str,
    operation: &str,
) -> Result<ChatResponse, CommandError> {
    storage.log(
        "info",
        "ai.request.started",
        "模型请求已发起",
        json!({
            "operation": operation,
            "model": settings.model,
            "promptChars": prompt.chars().count(),
            "timeoutSeconds": settings.timeout_seconds,
            "maxTokens": settings.max_tokens,
        }),
    );
    let result = request_chat(settings, api_key, prompt).await;
    match &result {
        Ok(response) => storage.log(
            "info",
            "ai.request.completed",
            "模型请求成功",
            json!({
                "operation": operation,
                "model": settings.model,
                "httpStatus": response.http_status,
                "requestId": response.request_id,
                "finishReason": response.finish_reason,
                "elapsedMs": response.elapsed_ms,
                "promptChars": response.prompt_chars,
                "contentChars": response.content_chars,
                "reasoningChars": response.reasoning_chars,
                "completionTokens": response.completion_tokens,
            }),
        ),
        Err(error) => storage.log(
            "error",
            "ai.request.failed",
            if api_key.is_empty() {
                error.message.clone()
            } else {
                error.message.replace(api_key, "[已隐藏]")
            },
            json!({
                "operation": operation,
                "model": settings.model,
                "errorCode": error.code,
                "diagnostics": error.details,
            }),
        ),
    }
    result
}

fn api_error_message(body: &str, api_key: &str) -> Option<String> {
    let body: Value = serde_json::from_str(body).ok()?;
    let message = body.get("error")?.get("message")?.as_str()?.trim();
    if message.is_empty() {
        return None;
    }
    let redacted = if api_key.is_empty() {
        message.to_owned()
    } else {
        message.replace(api_key, "[已隐藏]")
    };
    Some(redacted.chars().take(240).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ModelSettingsInput;
    use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
    use rustls::{ServerConfig, ServerConnection, StreamOwned};
    use sha2::Digest;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn replaces_known_variables_and_handles_empty_values() {
        let mut variables = HashMap::from([
            ("date".to_owned(), "2026-11-21".to_owned()),
            ("commits".to_owned(), "（无提交）".to_owned()),
            ("missing".to_owned(), "".to_owned()),
        ]);
        let rendered = render_template(
            "日期：{{date}}\n提交：{{commits}}\n空值：{{missing}}",
            &mut variables,
        );
        assert_eq!(rendered, "日期：2026-11-21\n提交：（无提交）\n空值：");
        assert!(variables.is_empty());
    }

    fn uncommitted_fixture() -> (tempfile::TempDir, Storage, GenerateDailyInput, i64) {
        let directory = tempfile::tempdir().unwrap();
        let storage = Storage::open(directory.path().join("test.db")).unwrap();
        let repository = storage
            .save_repository(
                None,
                crate::models::RepositoryInput {
                    path: directory.path().to_string_lossy().to_string(),
                    alias: "虚构工作仓库".to_owned(),
                },
            )
            .unwrap();
        let file = storage
            .upsert_uncommitted_snapshot(
                repository.id,
                "2026-11-21",
                vec![crate::storage::uncommitted::NewUncommittedFile {
                    path: "src/progress.ts".to_owned(),
                    change_kind: "modified".to_owned(),
                    staged_status: "unstaged".to_owned(),
                    added_lines: 4,
                    deleted_lines: 1,
                    is_binary: false,
                    is_sensitive: false,
                    content_hash: Some("source-hash-1".to_owned()),
                }],
            )
            .unwrap()
            .files[0]
            .clone();
        let input = GenerateDailyInput {
            report_date: "2026-11-21".to_owned(),
            manual_input: "联调测试".to_owned(),
            commit_ids: vec![],
            uncommitted: vec![crate::models::UncommittedSelectionInput {
                report_date: "2026-11-21".to_owned(),
                repository_id: repository.id,
                file_ids: vec![file.id],
                snippet_file_ids: vec![],
                test_status: "untested".to_owned(),
            }],
            document_summary_ids: vec![],
            allow_overwrite: false,
        };
        (directory, storage, input, file.id)
    }

    #[test]
    fn uncommitted_snippets_require_explicit_selection() {
        let (_directory, storage, mut input, file_id) = uncommitted_fixture();
        let metadata_only = daily_preview(&storage, &input).unwrap();
        assert!(metadata_only.prompt.contains("src/progress.ts"));
        assert!(metadata_only.prompt.contains("未测试"));
        assert!(metadata_only.prompt.contains("进行中的修改"));
        assert!(!metadata_only.prompt.contains("const progress"));
        let snippet = "@@ -1 +1 @@\n+const progress = 'pending';";
        storage
            .save_uncommitted_snippet(
                file_id,
                snippet,
                &format!("{:x}", sha2::Sha256::digest(snippet.as_bytes())),
            )
            .unwrap();
        input.uncommitted[0].snippet_file_ids.push(file_id);
        storage
            .save_uncommitted_selection(input.uncommitted[0].clone())
            .unwrap();
        let selected = daily_preview(&storage, &input).unwrap();
        assert!(selected.prompt.contains(snippet));
        assert!(selected.materials.contains("const progress"));
    }

    fn add_commit_and_document(
        directory: &tempfile::TempDir,
        storage: &Storage,
        input: &mut GenerateDailyInput,
    ) {
        let commit = storage
            .upsert_commit(crate::storage::commits::NewCommit {
                repository_id: input.uncommitted[0].repository_id,
                commit_hash: "a".repeat(40),
                author_name: "虚构作者".to_owned(),
                author_email: "author@example.test".to_owned(),
                committer_name: "虚构作者".to_owned(),
                committer_email: "author@example.test".to_owned(),
                committed_at: "2026-11-21T10:00:00+08:00".to_owned(),
                report_date: "2026-11-21".to_owned(),
                subject: "feat: 虚构提交".to_owned(),
                body: "feat: 虚构提交\n\n补充走访登记".to_owned(),
                is_merge: false,
                branches: vec!["main".to_owned()],
                selected: true,
            })
            .unwrap();
        let path = directory.path().join("虚构测试记录.md");
        std::fs::write(&path, "# 测试记录\n原始文档全文唯一标记\n记录待复核事项。").unwrap();
        let document = crate::document_service::import_documents(
            storage,
            vec![path.to_string_lossy().to_string()],
            None,
        )
        .unwrap()
        .items
        .remove(0)
        .document
        .unwrap();
        let summary = storage
            .create_document_summary(crate::storage::documents::NewDocumentSummary {
                document_id: document.id,
                snapshot_id: document.snapshot.as_ref().unwrap().id,
                summary_text: "测试记录摘要：已整理待复核事项".to_owned(),
                model_raw_output: "测试记录摘要：已整理待复核事项".to_owned(),
                model_name: "mock-model".to_owned(),
                prompt_snapshot: "synthetic document prompt".to_owned(),
                input_materials: "{}".to_owned(),
            })
            .unwrap();
        let summary_id = summary.summary.as_ref().unwrap().id;
        storage.confirm_document_summary(summary_id, true).unwrap();
        input.commit_ids.push(commit.id);
        input.document_summary_ids.push(summary_id);
    }

    #[test]
    fn three_fact_sources_share_the_preview_and_actual_request() {
        let (_directory, storage, mut input, _file_id) = uncommitted_fixture();
        add_commit_and_document(&_directory, &storage, &mut input);
        let preview = daily_preview(&storage, &input).unwrap();
        assert!(preview.prompt.contains("feat: 虚构提交"));
        assert!(preview.prompt.contains("src/progress.ts"));
        assert!(preview.prompt.contains("测试记录摘要：已整理待复核事项"));
        assert!(preview.prompt.contains("联调测试"));
        assert!(preview.materials.contains("documentSummaries"));
        assert!(!preview.prompt.contains("原始文档全文唯一标记"));
        assert!(!preview.materials.contains("原始文档全文唯一标记"));

        let (base_url, server) = mock_deepseek_server();
        storage
            .save_model_settings(ModelSettingsInput {
                base_url,
                model: "mock-model".to_owned(),
                timeout_seconds: 5,
                max_tokens: 6000,
            })
            .unwrap();
        let report = tauri::async_runtime::block_on(generate_daily_with_key(
            &storage,
            input,
            "synthetic-test-key",
        ))
        .unwrap();
        assert_eq!(server.join().unwrap(), preview.prompt);
        assert_eq!(report.input_materials, preview.materials);
        assert_eq!(storage.daily_commits(report.id).unwrap().len(), 1);
        assert_eq!(storage.daily_uncommitted_files(report.id).unwrap().len(), 1);
        assert_eq!(storage.daily_documents(report.id).unwrap().len(), 1);
        assert_eq!(report.status, "draft");
    }

    #[test]
    fn generated_request_matches_the_uncommitted_preview() {
        let (base_url, server) = mock_deepseek_server();
        let (_directory, storage, mut input, file_id) = uncommitted_fixture();
        storage
            .save_model_settings(ModelSettingsInput {
                base_url,
                model: "mock-model".to_owned(),
                timeout_seconds: 5,
                max_tokens: 6000,
            })
            .unwrap();
        let snippet = "@@ -1 +1 @@\n+const progress = 'pending';";
        storage
            .save_uncommitted_snippet(
                file_id,
                snippet,
                &format!("{:x}", sha2::Sha256::digest(snippet.as_bytes())),
            )
            .unwrap();
        input.uncommitted[0].snippet_file_ids.push(file_id);
        storage
            .save_uncommitted_selection(input.uncommitted[0].clone())
            .unwrap();
        let preview = daily_preview(&storage, &input).unwrap();
        let report = tauri::async_runtime::block_on(generate_daily_with_key(
            &storage,
            input,
            "synthetic-test-key",
        ))
        .unwrap();
        let actual_prompt = server.join().unwrap();
        assert_eq!(actual_prompt, preview.prompt);
        assert_eq!(report.input_materials, preview.materials);
        assert_eq!(storage.daily_uncommitted_files(report.id).unwrap().len(), 1);
    }

    #[test]
    fn generates_a_draft_from_an_https_compatible_api() {
        let (base_url, server) = mock_deepseek_server();
        assert_eq!(reqwest::Url::parse(&base_url).unwrap().scheme(), "https");
        let directory = tempfile::tempdir().unwrap();
        let storage = Storage::open(directory.path().join("test.db")).unwrap();
        storage
            .save_model_settings(ModelSettingsInput {
                base_url,
                model: "mock-model".to_owned(),
                timeout_seconds: 5,
                max_tokens: 6000,
            })
            .unwrap();
        let report = tauri::async_runtime::block_on(async {
            generate_daily_with_key(
                &storage,
                GenerateDailyInput {
                    report_date: "2026-11-21".to_owned(),
                    manual_input: "联调测试".to_owned(),
                    commit_ids: vec![],
                    uncommitted: vec![],
                    document_summary_ids: vec![],
                    allow_overwrite: false,
                },
                "synthetic-test-key",
            )
            .await
        })
        .unwrap();
        server.join().unwrap();
        assert_eq!(report.content, "今日工作\n完成本地模拟生成。");
        assert_eq!(
            report.model_raw_output.as_deref(),
            Some("今日工作\n完成本地模拟生成。")
        );
        assert_eq!(report.model_name.as_deref(), Some("mock-model"));
        assert_eq!(report.status, "draft");
        assert!(report.archived_at.is_none());
        assert!(report.prompt_snapshot.unwrap().contains("联调测试"));
    }

    #[test]
    #[ignore = "requires DEVBRIEF_REAL_API_TEST=1 and an explicitly supplied prompt"]
    fn probes_the_configured_real_model_without_saving_reports() {
        if std::env::var("DEVBRIEF_REAL_API_TEST").as_deref() != Ok("1") {
            return;
        }
        use rusqlite::{Connection, OpenFlags, OptionalExtension};

        let database = std::env::var_os("DEVBRIEF_PROBE_DB")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap())
                    .join("com.devbrief.desktop")
                    .join("devbrief.db")
            });
        let connection =
            Connection::open_with_flags(&database, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let setting = |key: &str, default: &str| {
            connection
                .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                    row.get::<_, String>(0)
                })
                .optional()
                .unwrap()
                .unwrap_or_else(|| default.to_owned())
        };
        let settings = ModelSettings {
            base_url: setting("model_base_url", "https://api.deepseek.com"),
            model: setting("model_name", "deepseek-chat"),
            timeout_seconds: setting("model_timeout_seconds", "60").parse().unwrap_or(60),
            max_tokens: setting("model_max_tokens", "6000").parse().unwrap_or(6000),
            has_api_key: true,
        };
        let directory = tempfile::tempdir().unwrap();
        let storage = Storage::open(directory.path().join("probe.db")).unwrap();
        storage
            .save_model_settings(ModelSettingsInput {
                base_url: settings.base_url.clone(),
                model: settings.model.clone(),
                timeout_seconds: settings.timeout_seconds,
                max_tokens: settings.max_tokens,
            })
            .unwrap();
        let settings = storage.model_settings(true).unwrap();
        let prompt = std::env::var_os("DEVBRIEF_PROBE_PROMPT_PATH")
            .map(|path| std::fs::read_to_string(path).unwrap())
            .unwrap_or_else(|| "请仅回复 OK，用于验证 API 连接。".to_owned());
        let api_key = credential_service::api_key().unwrap();
        let result = tauri::async_runtime::block_on(request_chat_logged(
            &storage,
            &settings,
            &api_key,
            &prompt,
            "diagnostic_probe",
        ));
        let logs = storage.recent_logs(10).unwrap();
        let serialized_logs = serde_json::to_string(&logs.entries).unwrap();
        assert!(!serialized_logs.contains(&api_key));
        assert!(!serialized_logs.contains(&prompt));
        println!(
            "REAL_API_LOG_CHECK entries={} no_secrets=true",
            logs.entries.len()
        );
        match result {
            Ok(response) => {
                let tail = response
                    .content
                    .chars()
                    .skip(response.content_chars.saturating_sub(240))
                    .collect::<String>();
                println!(
                    "REAL_API_OK {}",
                    serde_json::to_string_pretty(&json!({
                        "model": settings.model,
                        "maxTokens": settings.max_tokens,
                        "httpStatus": response.http_status,
                        "requestId": response.request_id,
                        "finishReason": response.finish_reason,
                        "elapsedMs": response.elapsed_ms,
                        "promptChars": response.prompt_chars,
                        "contentChars": response.content_chars,
                        "reasoningChars": response.reasoning_chars,
                        "completionTokens": response.completion_tokens,
                        "contentTail": tail,
                    }))
                    .unwrap()
                );
            }
            Err(error) => println!(
                "REAL_API_ERROR {}",
                serde_json::to_string_pretty(&error).unwrap()
            ),
        }
    }

    #[test]
    fn rejects_truncated_content_and_preserves_finish_reason() {
        let (base_url, server) = mock_deepseek_server_with_body(
            r#"{"choices":[{"finish_reason":"length","message":{"content":"未完成的日报","reasoning_content":"推理内容"}}],"usage":{"completion_tokens":3000}}"#,
        );
        let directory = tempfile::tempdir().unwrap();
        let storage = Storage::open(directory.path().join("test.db")).unwrap();
        storage
            .save_model_settings(ModelSettingsInput {
                base_url,
                model: "mock-model".to_owned(),
                timeout_seconds: 5,
                max_tokens: 3000,
            })
            .unwrap();
        let settings = storage.model_settings(false).unwrap();
        let error = tauri::async_runtime::block_on(request_chat(
            &settings,
            "synthetic-test-key",
            "联调测试",
        ))
        .unwrap_err();
        server.join().unwrap();
        assert_eq!(error.code, "response_truncated");
        assert!(error.message.contains("不完整报告"));
        assert_eq!(error.details.unwrap()["finishReason"], "length");
    }

    #[test]
    fn validates_output_limits_and_redacts_api_error_secrets() {
        let directory = tempfile::tempdir().unwrap();
        let storage = Storage::open(directory.path().join("test.db")).unwrap();
        assert_eq!(storage.model_settings(false).unwrap().max_tokens, 6000);
        let error = storage
            .save_model_settings(ModelSettingsInput {
                base_url: "https://api.deepseek.com".to_owned(),
                model: "deepseek-chat".to_owned(),
                timeout_seconds: 60,
                max_tokens: 128,
            })
            .unwrap_err();
        assert_eq!(error.code, "invalid_input");
        let message = api_error_message(
            r#"{"error":{"message":"invalid key sk-synthetic-key-123456"}}"#,
            "sk-synthetic-key-123456",
        )
        .unwrap();
        assert!(!message.contains("sk-synthetic-key-123456"));
        assert!(message.contains("[已隐藏]"));
    }

    fn mock_deepseek_server() -> (String, thread::JoinHandle<String>) {
        mock_deepseek_server_with_body(
            r#"{"choices":[{"message":{"content":"今日工作\n完成本地模拟生成。"}}]}"#,
        )
    }

    fn mock_deepseek_server_with_body(body: &'static str) -> (String, thread::JoinHandle<String>) {
        let certified = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).unwrap();
        let certificate: CertificateDer<'static> = certified.cert.der().clone();
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(
            certified.signing_key.serialize_der(),
        ));
        let config = ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(vec![certificate], key)
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let connection = ServerConnection::new(Arc::new(config)).unwrap();
            let mut tls = StreamOwned::new(connection, stream);
            let mut request = Vec::new();
            let mut buffer = [0_u8; 4096];
            while !request_complete(&request) {
                match tls.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(read) => request.extend_from_slice(&buffer[..read]),
                }
            }
            let request_text = String::from_utf8_lossy(&request);
            let request_body = request_text.split_once("\r\n\r\n").unwrap().1;
            let request: Value = serde_json::from_str(request_body).unwrap();
            assert_eq!(request["model"].as_str(), Some("mock-model"));
            let prompt = request["messages"][0]["content"]
                .as_str()
                .unwrap()
                .to_owned();
            assert!(prompt.contains("联调测试"));
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            tls.write_all(response.as_bytes()).unwrap();
            tls.flush().unwrap();
            prompt
        });
        (format!("https://localhost:{}", address.port()), server)
    }

    fn request_complete(request: &[u8]) -> bool {
        let Some(header_end) = request.windows(4).position(|window| window == b"\r\n\r\n") else {
            return false;
        };
        let headers = String::from_utf8_lossy(&request[..header_end]).to_lowercase();
        let content_length = headers
            .lines()
            .find_map(|line| line.strip_prefix("content-length:"))
            .and_then(|value| value.trim().parse::<usize>().ok())
            .unwrap_or(0);
        request.len() >= header_end + 4 + content_length
    }
}
