use crate::error::CommandError;
use crate::models::OperationResult;
use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;
static WRITE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub timestamp: String,
    pub level: String,
    pub event: String,
    pub message: String,
    #[serde(default)]
    pub details: Value,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogOverview {
    pub path: String,
    pub entries: Vec<LogEntry>,
}

pub fn append(
    path: &Path,
    level: &str,
    event: &str,
    message: &str,
    details: Value,
) -> std::io::Result<()> {
    let lock = WRITE_LOCK.get_or_init(|| Mutex::new(()));
    let _guard = lock
        .lock()
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::Other, "log lock unavailable"))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let entry = LogEntry {
        timestamp: Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
        level: level.to_owned(),
        event: event.to_owned(),
        message: sanitize_text(message),
        details: sanitize_value(details),
    };
    let mut line = serde_json::to_string(&entry).map_err(std::io::Error::other)?;
    line.push('\n');
    if path.metadata().map(|metadata| metadata.len()).unwrap_or(0) >= MAX_LOG_BYTES {
        let rotated = rotated_path(path);
        if rotated.exists() {
            fs::remove_file(&rotated)?;
        }
        fs::rename(path, &rotated)?;
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    file.write_all(line.as_bytes())
}

pub fn recent(path: &Path, limit: u32) -> Result<LogOverview, CommandError> {
    let limit = limit.clamp(1, 200) as usize;
    let mut entries = Vec::new();
    for file in [rotated_path(path), path.to_path_buf()] {
        if !file.exists() {
            continue;
        }
        let content = fs::read(&file)?;
        for line in String::from_utf8_lossy(&content).lines().rev() {
            if let Ok(entry) = serde_json::from_str::<LogEntry>(line) {
                entries.push(entry);
                if entries.len() == limit {
                    return Ok(LogOverview {
                        path: path.to_string_lossy().to_string(),
                        entries,
                    });
                }
            }
        }
    }
    Ok(LogOverview {
        path: path.to_string_lossy().to_string(),
        entries,
    })
}

pub fn clear(path: &Path) -> Result<(), CommandError> {
    for file in [path.to_path_buf(), rotated_path(path)] {
        if file.exists() {
            fs::remove_file(file)?;
        }
    }
    Ok(())
}

pub fn export_recent(
    path: &Path,
    destination: &Path,
    limit: u32,
) -> Result<OperationResult, CommandError> {
    if !destination.is_absolute()
        || !destination
            .extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| matches!(extension.to_ascii_lowercase().as_str(), "txt" | "jsonl"))
            .unwrap_or(false)
        || !destination.parent().map(Path::is_dir).unwrap_or(false)
    {
        return Err(CommandError::invalid_input(
            "请选择有效的 .txt 或 .jsonl 导出路径。",
        ));
    }
    if destination.exists() {
        return Err(CommandError::invalid_input(
            "目标文件已存在，请选择新的文件名。",
        ));
    }
    let overview = recent(path, limit)?;
    let mut content = String::new();
    for entry in overview.entries.iter().rev() {
        content.push_str(
            &serde_json::to_string(entry)
                .map_err(|_| CommandError::service("log_export_failed", "无法格式化诊断日志。"))?,
        );
        content.push('\n');
    }
    if content.is_empty() {
        return Err(CommandError::invalid_input("当前没有可导出的诊断日志。"));
    }
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?
        .write_all(content.as_bytes())?;
    Ok(OperationResult {
        success: true,
        message: format!(
            "已导出最近 {} 条诊断日志，不包含 API Key、完整提示词或代码片段。",
            overview.entries.len()
        ),
        path: Some(destination.to_string_lossy().to_string()),
    })
}

fn rotated_path(path: &Path) -> PathBuf {
    path.with_file_name("devbrief.old.jsonl")
}

fn sanitize_value(value: Value) -> Value {
    match value {
        Value::Object(object) => Value::Object(
            object
                .into_iter()
                .map(|(key, value)| {
                    let normalized = key.to_ascii_lowercase();
                    if matches!(
                        normalized.as_str(),
                        "apikey"
                            | "api_key"
                            | "authorization"
                            | "prompt"
                            | "promptsnapshot"
                            | "content"
                            | "manualinput"
                            | "modelrawoutput"
                            | "inputmaterials"
                            | "snippet"
                            | "diff"
                    ) {
                        (key, Value::String("[已省略]".to_owned()))
                    } else {
                        (key, sanitize_value(value))
                    }
                })
                .collect(),
        ),
        Value::Array(values) => Value::Array(values.into_iter().map(sanitize_value).collect()),
        Value::String(value) => Value::String(sanitize_text(&value)),
        other => other,
    }
}

fn sanitize_text(text: &str) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some(index) = rest.find("Bearer ") {
        let start = index + "Bearer ".len();
        result.push_str(&rest[..start]);
        result.push_str("[已隐藏]");
        rest = &rest[start..];
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        rest = &rest[end..];
    }
    result.push_str(rest);
    let result = mask_api_tokens(&result);
    result.chars().take(1000).collect()
}

fn mask_api_tokens(text: &str) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some(index) = rest.find("sk-") {
        result.push_str(&rest[..index]);
        let candidate = &rest[index..];
        let length = candidate
            .char_indices()
            .take_while(|(_, character)| {
                character.is_ascii_alphanumeric() || matches!(character, '-' | '_')
            })
            .map(|(index, character)| index + character.len_utf8())
            .last()
            .unwrap_or(0);
        if length >= 8 {
            result.push_str("[已隐藏]");
            rest = &candidate[length..];
        } else {
            result.push_str("sk-");
            rest = &candidate[3..];
        }
    }
    result.push_str(rest);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn logs_sanitized_metadata_and_exports_without_secrets() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("devbrief.jsonl");
        append(
            &path,
            "error",
            "ai.request.failed",
            "请求失败 Bearer synthetic-token sk-synthetic-key-123456",
            json!({
                "prompt": "不应写入日志的提示词",
                "apiKey": "不应写入日志的密钥",
                "finishReason": "stop",
                "nested": { "authorization": "Bearer synthetic-token" }
            }),
        )
        .unwrap();
        let stored = fs::read_to_string(&path).unwrap();
        assert!(!stored.contains("synthetic-token"));
        assert!(!stored.contains("synthetic-key"));
        assert!(!stored.contains("不应写入日志"));
        assert!(stored.contains("finishReason"));
        let overview = recent(&path, 20).unwrap();
        assert_eq!(overview.entries.len(), 1);
        assert_eq!(overview.entries[0].details["finishReason"], "stop");
        let destination = directory.path().join("diagnostics.txt");
        let result = export_recent(&path, &destination, 200).unwrap();
        assert!(result.success);
        assert!(!fs::read_to_string(destination)
            .unwrap()
            .contains("synthetic-key"));
        clear(&path).unwrap();
        assert!(recent(&path, 20).unwrap().entries.is_empty());
    }

    #[test]
    fn rotates_oversized_logs_without_unbounded_growth() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("devbrief.jsonl");
        for _ in 0..2200 {
            append(&path, "info", "test.entry", &"x".repeat(1000), Value::Null).unwrap();
        }
        assert!(rotated_path(&path).exists());
        assert!(path.metadata().unwrap().len() <= MAX_LOG_BYTES + 2048);
        assert_eq!(recent(&path, 5).unwrap().entries.len(), 5);
    }
}
