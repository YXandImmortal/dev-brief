use crate::credential_service;
use crate::error::CommandError;
use crate::models::{
    CommitSnapshot, GenerateDailyInput, GenerationPreview, ModelSettings, OperationResult,
    WorkdayStatus,
};
use crate::storage::{DailyGenerationRecord, DailyReport, Storage};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Duration;

pub fn daily_preview(
    storage: &Storage,
    input: &GenerateDailyInput,
) -> Result<GenerationPreview, CommandError> {
    crate::storage::validate_report_date(&input.report_date)?;
    crate::storage::validate_lengths(&input.manual_input, "")?;
    let commits = storage.commits_by_ids(&input.report_date, &input.commit_ids)?;
    let uncommitted = storage.selected_uncommitted(&input.report_date, &input.uncommitted)?;
    let template = storage.active_prompt("daily")?;
    let settings = storage.model_settings(credential_service::has_api_key()?)?;
    validate_model_url(&settings)?;
    let commit_text = format_commits(&commits);
    let uncommitted_text = format_uncommitted(&uncommitted);
    let workday_status = crate::workday_service::get_status(storage, &input.report_date)?;
    let materials = daily_materials(
        &input.report_date,
        &input.manual_input,
        &commits,
        &uncommitted,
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
        "{}\n\n{}\n\n日历状态：{}（{}）\n未提交修改仅表示进行中的修改或待验证工作，不得写成已完成或已通过测试；测试状态只能采用下方用户标记。",
        render_template(&template.content, &mut variables),
        uncommitted_text,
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
    let api_key = credential_service::api_key()?;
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
    let output = request_chat(&settings, api_key, &preview.prompt).await?;
    storage.save_daily_generation(DailyGenerationRecord {
        report_date: input.report_date,
        manual_input: input.manual_input,
        content: output.clone(),
        model_raw_output: output,
        model_name: settings.model,
        prompt_snapshot: preview.prompt,
        input_materials: preview.materials,
        commit_ids: input.commit_ids,
        uncommitted: input.uncommitted,
    })
}

pub async fn test_connection(storage: &Storage) -> Result<OperationResult, CommandError> {
    let settings = storage.model_settings(true)?;
    validate_model_url(&settings)?;
    let api_key = credential_service::api_key()?;
    request_chat(&settings, &api_key, "请仅回复 OK，用于验证 API 连接。").await?;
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
) -> Result<String, CommandError> {
    validate_model_url(settings)?;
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
            "max_tokens": 3000,
            "stream": false
        }))
        .send()
        .await
        .map_err(|error| {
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
        })?;
    let status = response.status();
    let body = response.text().await.map_err(|_| {
        CommandError::service(
            "invalid_response",
            "DeepSeek 返回了无法读取的响应，请稍后重试或检查兼容接口。",
        )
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
        return Err(CommandError::service(code, message));
    }
    let body: Value = serde_json::from_str(&body).map_err(|_| {
        CommandError::service(
            "invalid_response",
            "DeepSeek 返回了无法解析的响应，请稍后重试或检查兼容接口。",
        )
    })?;
    body.get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .and_then(|choice| choice.get("message"))
        .and_then(|message| message.get("content"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|content| !content.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| {
            CommandError::service(
                "invalid_response",
                "接口响应中没有有效的报告文本，请检查模型兼容性或重试。",
            )
        })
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

    #[test]
    fn generated_request_matches_the_uncommitted_preview() {
        let (base_url, server) = mock_deepseek_server();
        let (_directory, storage, mut input, file_id) = uncommitted_fixture();
        storage
            .save_model_settings(ModelSettingsInput {
                base_url,
                model: "mock-model".to_owned(),
                timeout_seconds: 5,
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

    fn mock_deepseek_server() -> (String, thread::JoinHandle<String>) {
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
            let body = request_text.split_once("\r\n\r\n").unwrap().1;
            let request: Value = serde_json::from_str(body).unwrap();
            assert_eq!(request["model"].as_str(), Some("mock-model"));
            let prompt = request["messages"][0]["content"]
                .as_str()
                .unwrap()
                .to_owned();
            assert!(prompt.contains("联调测试"));
            let body = r#"{"choices":[{"message":{"content":"今日工作\n完成本地模拟生成。"}}]}"#;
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
