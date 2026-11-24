use crate::error::CommandError;
use crate::git_service::{executable, run_git, run_git_bounded};
use crate::models::{UncommittedRepositoryResult, UncommittedScanResult, UncommittedSnippet};
use crate::storage::uncommitted::NewUncommittedFile;
use crate::storage::{now, Storage};
use chrono::{Local, NaiveDate};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path};

use std::sync::atomic::{AtomicU64, Ordering};

static EMPTY_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn scan_uncommitted_changes(
    storage: &Storage,
    report_date: &str,
    repository_id: Option<i64>,
) -> Result<UncommittedScanResult, CommandError> {
    let date = NaiveDate::parse_from_str(report_date, "%Y-%m-%d")
        .map_err(|_| CommandError::invalid_input("扫描日期格式应为 YYYY-MM-DD。"))?;
    if date > Local::now().date_naive() {
        return Err(CommandError::invalid_input("不能扫描未来日期的修改。"));
    }
    let settings = storage.git_settings()?;
    let executable = executable(&settings);
    let repositories = storage
        .list_repositories()?
        .into_iter()
        .filter(|repository| {
            repository.enabled && repository_id.map(|id| id == repository.id).unwrap_or(true)
        })
        .collect::<Vec<_>>();
    if let Some(id) = repository_id {
        if !repositories.iter().any(|repository| repository.id == id) {
            return Err(CommandError::invalid_input("请选择已配置且启用的仓库。"));
        }
    }
    let mut results = Vec::new();
    let mut total_files = 0;

    for repository in repositories {
        match scan_repository(&executable, &repository.path, settings.timeout_seconds) {
            Ok(files) => {
                let snapshot =
                    storage.upsert_uncommitted_snapshot(repository.id, report_date, files)?;
                total_files += snapshot.files.len();
                results.push(UncommittedRepositoryResult {
                    repository_id: repository.id,
                    repository_alias: repository.alias,
                    snapshot: Some(snapshot),
                    error: None,
                });
            }
            Err(error) => results.push(UncommittedRepositoryResult {
                repository_id: repository.id,
                repository_alias: repository.alias,
                snapshot: None,
                error: Some(error),
            }),
        }
    }
    storage.log(
        if results.iter().any(|result| result.error.is_some()) {
            "warn"
        } else {
            "info"
        },
        "git.uncommitted.scanned",
        "未提交修改扫描完成",
        serde_json::json!({
            "reportDate": report_date,
            "totalFiles": total_files,
            "failedRepositories": results.iter().filter(|result| result.error.is_some()).count(),
        }),
    );
    Ok(UncommittedScanResult {
        report_date: report_date.to_owned(),
        scanned_at: now(),
        repositories: results,
        total_files,
    })
}

pub fn get_uncommitted_snippet(
    storage: &Storage,
    file_id: i64,
) -> Result<UncommittedSnippet, CommandError> {
    let context = storage
        .uncommitted_file_by_id(file_id)?
        .ok_or_else(|| CommandError::not_found("未找到要读取的未提交文件。"))?;
    if context.file.is_sensitive {
        return Err(CommandError::service(
            "sensitive_content",
            "该文件符合敏感信息排除规则，不能发送代码片段。",
        ));
    }
    if context.file.is_binary || context.file.change_kind == "conflicted" {
        return Err(CommandError::invalid_input(
            "二进制或冲突异常文件不能发送代码片段。",
        ));
    }
    let repository_enabled = storage.list_repositories()?.into_iter().any(|repository| {
        repository.id == context.repository_id
            && repository.enabled
            && repository.path == context.repository_path
    });
    if !repository_enabled {
        return Err(CommandError::invalid_input(
            "文件所属仓库已停用或路径已变化，请重新扫描。",
        ));
    }
    let settings = storage.git_settings()?;
    let policy = storage.uncommitted_policy()?;
    let executable = executable(&settings);
    let relative_path =
        safe_relative_path(&context.file.path).map_err(CommandError::invalid_input)?;
    safe_source_path(&context.repository_path, &relative_path)
        .map_err(CommandError::invalid_input)?;
    let current_hash = source_hash(
        &executable,
        &context.repository_path,
        &relative_path,
        context.file.change_kind == "deleted",
        settings.timeout_seconds,
    )
    .map_err(|message| CommandError::service("git_error", message))?;
    if context.file.content_hash.as_deref() != Some(current_hash.as_str()) {
        return Err(CommandError::invalid_input(
            "文件内容在扫描后已变化，请重新扫描并确认代码片段。",
        ));
    }
    let snippet = if context.file.change_kind == "untracked" {
        let empty = create_empty_file()?;
        let output = run_git_bounded(
            &executable,
            &[
                "diff".to_owned(),
                "--no-index".to_owned(),
                "--unified=2".to_owned(),
                "--".to_owned(),
                empty.to_string_lossy().to_string(),
                relative_path.clone(),
            ],
            Some(Path::new(&context.repository_path)),
            settings.timeout_seconds,
            policy.max_file_bytes(),
            &[0, 1],
        );
        let _ = fs::remove_file(&empty);
        let output = output.map_err(|message| CommandError::service("git_error", message))?;
        normalize_untracked_snippet(&output, &relative_path)
    } else {
        let has_head = run_git(
            &executable,
            &[
                "rev-parse".to_owned(),
                "--verify".to_owned(),
                "HEAD".to_owned(),
            ],
            Some(Path::new(&context.repository_path)),
            settings.timeout_seconds,
        )
        .is_ok();
        let mut args = vec!["diff".to_owned(), "--unified=2".to_owned()];
        if has_head {
            args.push("HEAD".to_owned());
        } else {
            args.push("--cached".to_owned());
        }
        args.extend(["--".to_owned(), relative_path]);
        run_git_bounded(
            &executable,
            &args,
            Some(Path::new(&context.repository_path)),
            settings.timeout_seconds,
            policy.max_file_bytes(),
            &[0],
        )
        .map_err(|message| CommandError::service("git_error", message))?
    };
    ensure_snippet_safe(&snippet, &policy)?;
    let snippet_hash = format!("{:x}", Sha256::digest(snippet.as_bytes()));
    storage.save_uncommitted_snippet(file_id, &snippet, &snippet_hash)?;
    Ok(UncommittedSnippet {
        file_id,
        path: context.file.path,
        size_bytes: snippet.len(),
        snippet,
        snippet_hash,
    })
}

fn scan_repository(
    executable: &str,
    repository_path: &str,
    timeout_seconds: u64,
) -> Result<Vec<NewUncommittedFile>, String> {
    let status_output = run_git(
        executable,
        &[
            "status".to_owned(),
            "--porcelain=v1".to_owned(),
            "-z".to_owned(),
        ],
        Some(Path::new(repository_path)),
        timeout_seconds,
    )?;
    let has_head = run_git(
        executable,
        &[
            "rev-parse".to_owned(),
            "--verify".to_owned(),
            "HEAD".to_owned(),
        ],
        Some(Path::new(repository_path)),
        timeout_seconds,
    )
    .is_ok();
    let numstat = if has_head {
        let output = run_git(
            executable,
            &[
                "diff".to_owned(),
                "--numstat".to_owned(),
                "-z".to_owned(),
                "HEAD".to_owned(),
            ],
            Some(Path::new(repository_path)),
            timeout_seconds,
        )?;
        parse_numstat(&output)?
    } else {
        HashMap::new()
    };
    let records: Vec<&str> = status_output
        .split('\0')
        .filter(|record| !record.is_empty())
        .collect();
    let mut files = Vec::new();
    let mut index = 0;
    while index < records.len() {
        let record = records[index];
        if record.len() < 4 || record.starts_with("!!") {
            index += 1;
            continue;
        }
        let x = record.as_bytes()[0] as char;
        let y = record.as_bytes()[1] as char;
        let path = record[3..].to_owned();
        let is_rename = matches!(x, 'R' | 'C');
        if is_rename && index + 1 < records.len() {
            index += 1;
        }
        let relative_path = safe_relative_path(&path)?;
        safe_source_path(repository_path, &relative_path)?;
        let (mut added_lines, deleted_lines, mut is_binary) = numstat
            .get(&relative_path)
            .copied()
            .unwrap_or((0, 0, is_binary_extension(&relative_path)));
        if x == '?' && y == '?' {
            let empty = create_empty_file().map_err(|error| error.message)?;
            let output = run_git_bounded(
                executable,
                &[
                    "diff".to_owned(),
                    "--no-index".to_owned(),
                    "--numstat".to_owned(),
                    "--".to_owned(),
                    empty.to_string_lossy().to_string(),
                    relative_path.clone(),
                ],
                Some(Path::new(repository_path)),
                timeout_seconds,
                64 * 1024,
                &[0, 1],
            );
            let _ = fs::remove_file(&empty);
            let (added, binary) = parse_untracked_numstat(&output?)?;
            added_lines = added;
            is_binary = binary;
        }
        let change_kind = if x == '?' && y == '?' {
            "untracked"
        } else if x == 'U' || y == 'U' || (x == 'A' && y == 'A') || (x == 'D' && y == 'D') {
            "conflicted"
        } else if is_rename {
            "renamed"
        } else if x == 'A' || y == 'A' {
            "added"
        } else if x == 'D' || y == 'D' {
            "deleted"
        } else {
            "modified"
        };
        let staged_status = if change_kind == "untracked" {
            "untracked"
        } else if change_kind == "conflicted" {
            "conflicted"
        } else if x != ' ' && y == ' ' {
            "staged"
        } else if x == ' ' && y != ' ' {
            "unstaged"
        } else {
            "mixed"
        };
        let content_hash = source_hash(
            executable,
            repository_path,
            &relative_path,
            change_kind == "deleted",
            timeout_seconds,
        )
        .ok();
        files.push(NewUncommittedFile {
            path: relative_path.clone(),
            change_kind: change_kind.to_owned(),
            staged_status: staged_status.to_owned(),
            added_lines,
            deleted_lines,
            is_binary: is_binary || is_binary_extension(&relative_path),
            is_sensitive: is_sensitive_path(&relative_path),
            content_hash,
        });
        index += 1;
    }
    Ok(files)
}

fn parse_numstat(output: &str) -> Result<HashMap<String, (i64, i64, bool)>, String> {
    let records = output
        .split('\0')
        .filter(|record| !record.is_empty())
        .collect::<Vec<_>>();
    let mut result = HashMap::new();
    let mut index = 0;
    while index < records.len() {
        let fields = records[index].split('\t').collect::<Vec<_>>();
        if fields.len() != 3 {
            return Err("Git 返回了无法识别的增删行统计。".to_owned());
        }
        let path = if fields[2].is_empty() {
            if index + 2 >= records.len() {
                return Err("Git 返回的重命名统计不完整。".to_owned());
            }
            index += 2;
            records[index].to_owned()
        } else {
            fields[2].to_owned()
        };
        let binary = fields[0] == "-" || fields[1] == "-";
        let added = fields[0].parse().unwrap_or(0);
        let deleted = fields[1].parse().unwrap_or(0);
        result.insert(path, (added, deleted, binary));
        index += 1;
    }
    Ok(result)
}

fn parse_untracked_numstat(output: &str) -> Result<(i64, bool), String> {
    let record = output.split('\0').next().unwrap_or(output);
    let fields = record.trim_end().splitn(3, '\t').collect::<Vec<_>>();
    if fields.len() != 3 {
        return Err("Git 返回了无法识别的未跟踪文件统计。".to_owned());
    }
    let binary = fields[0] == "-" || fields[1] == "-";
    let added = if binary {
        0
    } else {
        fields[0]
            .parse()
            .map_err(|_| "Git 返回了无效的新增行数。".to_owned())?
    };
    Ok((added, binary))
}

fn source_hash(
    executable: &str,
    repository_path: &str,
    path: &str,
    deleted: bool,
    timeout_seconds: u64,
) -> Result<String, String> {
    if deleted {
        rev_parse_blob(executable, repository_path, path, timeout_seconds)
    } else {
        hash_object(executable, repository_path, path, timeout_seconds)
    }
}

fn safe_source_path(
    repository_path: &str,
    relative_path: &str,
) -> Result<std::path::PathBuf, String> {
    let root = dunce::canonicalize(repository_path)
        .map_err(|_| "无法确认文件所属的 Git 仓库根目录。".to_owned())?;
    let candidate = root.join(relative_path);
    if fs::symlink_metadata(&candidate)
        .map(|metadata| metadata.file_type().is_symlink())
        .unwrap_or(false)
    {
        return Err(format!("符号链接文件不能作为代码来源：{relative_path}"));
    }
    let existing = if candidate.exists() {
        candidate.clone()
    } else {
        candidate
            .parent()
            .filter(|parent| parent.exists())
            .map(Path::to_path_buf)
            .ok_or_else(|| format!("文件及所属目录不存在：{relative_path}"))?
    };
    let canonical = dunce::canonicalize(existing)
        .map_err(|_| format!("无法安全解析文件路径：{relative_path}"))?;
    if !canonical.starts_with(&root) {
        return Err(format!("文件路径超出已确认的仓库：{relative_path}"));
    }
    Ok(candidate)
}

fn create_empty_file() -> Result<std::path::PathBuf, CommandError> {
    for _ in 0..10 {
        let path = std::env::temp_dir().join(format!(
            "devbrief-empty-{}-{}.tmp",
            std::process::id(),
            EMPTY_FILE_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(_) => return Ok(path),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => break,
        }
    }
    Err(CommandError::service(
        "storage_error",
        "无法创建安全的临时空文件。",
    ))
}

fn hash_object(
    executable: &str,
    repository_path: &str,
    path: &str,
    timeout_seconds: u64,
) -> Result<String, String> {
    run_git(
        executable,
        &["hash-object".to_owned(), "--".to_owned(), path.to_owned()],
        Some(Path::new(repository_path)),
        timeout_seconds,
    )
    .map(|output| output.trim().to_owned())
}

fn rev_parse_blob(
    executable: &str,
    repository_path: &str,
    path: &str,
    timeout_seconds: u64,
) -> Result<String, String> {
    run_git(
        executable,
        &[
            "rev-parse".to_owned(),
            "--verify".to_owned(),
            format!("HEAD:{path}"),
        ],
        Some(Path::new(repository_path)),
        timeout_seconds,
    )
    .map(|output| output.trim().to_owned())
}

fn normalize_untracked_snippet(snippet: &str, relative_path: &str) -> String {
    let mut in_hunks = false;
    let mut normalized = snippet
        .lines()
        .map(|line| {
            if line.starts_with("@@") {
                in_hunks = true;
            }
            if in_hunks {
                return line.to_owned();
            }
            if line.starts_with("diff --git ") {
                format!("diff --git a/{relative_path} b/{relative_path}")
            } else if line.starts_with("--- ") {
                "--- /dev/null".to_owned()
            } else if line.starts_with("+++ ") {
                format!("+++ b/{relative_path}")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    if snippet.ends_with('\n') {
        normalized.push('\n');
    }
    normalized
}

fn safe_relative_path(path: &str) -> Result<String, String> {
    let candidate = Path::new(path);
    if path.is_empty()
        || path.starts_with('-')
        || path.chars().any(char::is_control)
        || candidate.is_absolute()
        || candidate
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(format!("文件路径不安全：{path}"));
    }
    Ok(path.to_owned())
}

fn is_sensitive_path(path: &str) -> bool {
    let lower = path.to_lowercase();
    let filename = lower.rsplit('/').next().unwrap_or(&lower);
    if filename.starts_with(".env")
        || filename.contains("secret")
        || filename.contains("credential")
        || filename.contains("password")
        || filename.contains("token")
        || filename.contains("private_key")
        || filename.contains("id_rsa")
        || filename.contains("id_ed25519")
        || filename.ends_with(".pem")
        || filename.ends_with(".key")
        || filename.ends_with(".p12")
        || filename.ends_with(".pfx")
        || filename.ends_with(".crt")
        || filename.ends_with(".jks")
        || filename.ends_with(".keystore")
        || filename.ends_with(".kdbx")
    {
        return true;
    }
    if lower.split('/').any(|part| {
        matches!(
            part,
            "node_modules"
                | "dist"
                | "target"
                | "build"
                | "coverage"
                | "vendor"
                | ".next"
                | "out"
                | ".git"
        )
    }) {
        return true;
    }
    matches!(
        filename,
        "package-lock.json"
            | "pnpm-lock.yaml"
            | "cargo.lock"
            | "yarn.lock"
            | "composer.lock"
            | "pipfile.lock"
            | "gemfile.lock"
            | "poetry.lock"
    )
}

fn is_binary_extension(path: &str) -> bool {
    let lower = path.to_lowercase();
    [
        ".png", ".jpg", ".jpeg", ".gif", ".pdf", ".zip", ".exe", ".dll", ".db", ".bin", ".ico",
        ".jar", ".class",
    ]
    .iter()
    .any(|extension| lower.ends_with(extension))
}

fn ensure_snippet_safe(
    snippet: &str,
    policy: &crate::models::UncommittedPolicy,
) -> Result<(), CommandError> {
    if snippet.trim().is_empty() {
        return Err(CommandError::invalid_input(
            "没有可发送的文本 diff，请仅使用文件元数据。",
        ));
    }
    if snippet.len() > policy.max_file_bytes() {
        return Err(CommandError::service(
            "snippet_too_large",
            format!("代码片段超过 {} KiB，请缩小选择范围。", policy.max_file_kib),
        ));
    }
    let lower = snippet.to_lowercase();
    for pattern in [
        "api_key",
        "secret",
        "password",
        "private_key",
        "authorization:",
        "bearer ",
        "begin rsa private key",
        "begin openssh private key",
    ] {
        if lower.contains(pattern) {
            return Err(CommandError::service(
                "sensitive_content",
                "代码片段可能包含敏感信息，已阻止发送。",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::RepositoryInput;
    use std::process::Command;

    fn git(repository: &Path, args: &[&str]) {
        let output = Command::new("git")
            .args(args)
            .current_dir(repository)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn setup_repository() -> (tempfile::TempDir, Storage, i64) {
        let directory = tempfile::tempdir().unwrap();
        let repository = directory.path().join("中文 仓库");
        fs::create_dir(&repository).unwrap();
        git(&repository, &["init"]);
        git(&repository, &["symbolic-ref", "HEAD", "refs/heads/main"]);
        git(&repository, &["config", "user.name", "测试用户"]);
        git(&repository, &["config", "user.email", "dev@example.com"]);
        git(&repository, &["config", "commit.gpgsign", "false"]);
        fs::write(repository.join("main.txt"), "first line\n").unwrap();
        git(&repository, &["add", "main.txt"]);
        git(&repository, &["commit", "-m", "initial"]);
        let storage = Storage::open(directory.path().join("test.db")).unwrap();
        let id = storage
            .save_repository(
                None,
                RepositoryInput {
                    path: repository.to_string_lossy().to_string(),
                    alias: "测试仓库".to_owned(),
                },
            )
            .unwrap()
            .id;
        (directory, storage, id)
    }

    #[test]
    fn scans_metadata_and_reads_untracked_snippet() {
        let (_directory, storage, repository_id) = setup_repository();
        let repository_path = storage.list_repositories().unwrap()[0].path.clone();
        fs::write(
            Path::new(&repository_path).join("main.txt"),
            "first line\nchanged\n",
        )
        .unwrap();
        fs::write(
            Path::new(&repository_path).join("new file.txt"),
            "new content\n",
        )
        .unwrap();
        fs::write(Path::new(&repository_path).join(".env"), "SECRET=hidden\n").unwrap();
        let result = scan_uncommitted_changes(&storage, "2026-11-21", Some(repository_id)).unwrap();
        assert_eq!(result.total_files, 3);
        let snapshot = result.repositories[0].snapshot.as_ref().unwrap();
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.path == "new file.txt" && file.change_kind == "untracked"));
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.path == ".env" && file.is_sensitive && !file.selected));
        let untracked = snapshot
            .files
            .iter()
            .find(|file| file.path == "new file.txt")
            .unwrap();
        assert_eq!(untracked.added_lines, 1);
        let snippet = get_uncommitted_snippet(&storage, untracked.id).unwrap();
        assert!(snippet.snippet.contains("new content"));
        assert!(snippet.snippet.contains("--- /dev/null"));
        assert!(!snippet.snippet.contains("devbrief-empty"));
        assert!(snippet.snippet_hash.len() > 20);
    }

    #[test]
    fn empty_repository_and_empty_worktree_are_valid() {
        let directory = tempfile::tempdir().unwrap();
        let repository = directory.path().join("empty repository");
        fs::create_dir(&repository).unwrap();
        git(&repository, &["init"]);
        git(&repository, &["symbolic-ref", "HEAD", "refs/heads/main"]);
        fs::write(repository.join("first file.txt"), "第一行\n第二行\n").unwrap();
        let storage = Storage::open(directory.path().join("test.db")).unwrap();
        let repository_id = storage
            .save_repository(
                None,
                RepositoryInput {
                    path: repository.to_string_lossy().to_string(),
                    alias: "尚无提交的仓库".to_owned(),
                },
            )
            .unwrap()
            .id;
        let result = scan_uncommitted_changes(&storage, "2026-11-21", Some(repository_id)).unwrap();
        let snapshot = result.repositories[0].snapshot.as_ref().unwrap();
        assert_eq!(snapshot.files.len(), 1);
        assert_eq!(snapshot.files[0].change_kind, "untracked");
        assert_eq!(snapshot.files[0].added_lines, 2);
        let snippet = get_uncommitted_snippet(&storage, snapshot.files[0].id).unwrap();
        assert!(snippet.snippet.contains("第一行"));

        let (_directory, storage, repository_id) = setup_repository();
        let result = scan_uncommitted_changes(&storage, "2026-11-21", Some(repository_id)).unwrap();
        assert_eq!(result.total_files, 0);
        assert_eq!(
            result.repositories[0]
                .snapshot
                .as_ref()
                .unwrap()
                .test_status,
            "untested"
        );
    }

    #[test]
    fn scans_renames_staged_changes_and_rejects_invalid_utf8() {
        let (_directory, storage, repository_id) = setup_repository();
        let repository_path = storage.list_repositories().unwrap()[0].path.clone();
        let repository = Path::new(&repository_path);
        git(repository, &["mv", "main.txt", "重 命名.txt"]);
        fs::write(repository.join("暂 存.txt"), "第一版\n").unwrap();
        git(repository, &["add", "暂 存.txt"]);
        fs::write(repository.join("暂 存.txt"), "第一版\n工作区修改\n").unwrap();
        fs::write(repository.join("invalid.txt"), [0x66, 0x80, 0x0a]).unwrap();
        let snapshot = scan_uncommitted_changes(&storage, "2026-11-21", Some(repository_id))
            .unwrap()
            .repositories
            .remove(0)
            .snapshot
            .unwrap();
        let renamed = snapshot
            .files
            .iter()
            .find(|file| file.path == "重 命名.txt")
            .unwrap_or_else(|| panic!("未找到重命名记录：{:?}", snapshot.files));
        assert_eq!(renamed.change_kind, "renamed");
        assert_eq!(renamed.staged_status, "staged");
        assert_eq!(renamed.added_lines, 0);
        assert_eq!(renamed.deleted_lines, 0);
        let renamed_snippet = get_uncommitted_snippet(&storage, renamed.id).unwrap();
        assert!(renamed_snippet.snippet.contains("diff --git"));
        assert!(renamed_snippet.snippet.contains("first line"));
        let mixed = snapshot
            .files
            .iter()
            .find(|file| file.path == "暂 存.txt")
            .unwrap();
        assert_eq!(mixed.staged_status, "mixed");
        assert_eq!(mixed.added_lines, 2);
        let invalid = snapshot
            .files
            .iter()
            .find(|file| file.path == "invalid.txt")
            .unwrap();
        let error = get_uncommitted_snippet(&storage, invalid.id).unwrap_err();
        assert!(error.message.contains("UTF-8"));
    }

    #[test]
    fn deleted_files_use_head_and_conflicts_cannot_send_snippets() {
        let (_directory, storage, repository_id) = setup_repository();
        let repository_path = storage.list_repositories().unwrap()[0].path.clone();
        let repository = Path::new(&repository_path);
        fs::remove_file(repository.join("main.txt")).unwrap();
        let snapshot = scan_uncommitted_changes(&storage, "2026-11-21", Some(repository_id))
            .unwrap()
            .repositories
            .remove(0)
            .snapshot
            .unwrap();
        assert_eq!(snapshot.files[0].change_kind, "deleted");
        assert!(get_uncommitted_snippet(&storage, snapshot.files[0].id)
            .unwrap()
            .snippet
            .contains("-first line"));

        git(repository, &["checkout", "--", "main.txt"]);
        git(repository, &["checkout", "-b", "feature"]);
        fs::write(repository.join("main.txt"), "feature\n").unwrap();
        git(repository, &["add", "main.txt"]);
        git(repository, &["commit", "-m", "feature"]);
        git(repository, &["checkout", "main"]);
        fs::write(repository.join("main.txt"), "main\n").unwrap();
        git(repository, &["add", "main.txt"]);
        git(repository, &["commit", "-m", "main"]);
        let merge = Command::new("git")
            .args(["merge", "feature"])
            .current_dir(repository)
            .output()
            .unwrap();
        assert!(!merge.status.success());
        let snapshot = scan_uncommitted_changes(&storage, "2026-11-21", Some(repository_id))
            .unwrap()
            .repositories
            .remove(0)
            .snapshot
            .unwrap();
        assert_eq!(snapshot.files[0].change_kind, "conflicted");
        assert!(get_uncommitted_snippet(&storage, snapshot.files[0].id).is_err());
    }

    #[test]
    fn symlink_escape_is_rejected_when_the_platform_permits_symlinks() {
        let (_directory, storage, repository_id) = setup_repository();
        let repository_path = storage.list_repositories().unwrap()[0].path.clone();
        let repository = Path::new(&repository_path);
        let outside = repository.parent().unwrap().join("outside.txt");
        fs::write(&outside, "不属于仓库的虚构文本\n").unwrap();
        #[cfg(windows)]
        let link = std::os::windows::fs::symlink_file(&outside, repository.join("linked.txt"));
        #[cfg(not(windows))]
        let link = std::os::unix::fs::symlink(&outside, repository.join("linked.txt"));
        if link.is_ok() {
            let result =
                scan_uncommitted_changes(&storage, "2026-11-21", Some(repository_id)).unwrap();
            assert!(result.repositories[0]
                .error
                .as_deref()
                .unwrap_or("")
                .contains("符号链接"));
            assert!(safe_source_path(&repository_path, "linked.txt").is_err());
        }
    }

    #[test]
    fn rejects_sensitive_and_oversized_snippets() {
        let (_directory, storage, repository_id) = setup_repository();
        let repository_path = storage.list_repositories().unwrap()[0].path.clone();
        fs::write(Path::new(&repository_path).join(".env"), "SECRET=hidden\n").unwrap();
        fs::write(
            Path::new(&repository_path).join("large.txt"),
            "x".repeat(13 * 1024),
        )
        .unwrap();
        let snapshot = scan_uncommitted_changes(&storage, "2026-11-21", Some(repository_id))
            .unwrap()
            .repositories
            .remove(0)
            .snapshot
            .unwrap();
        let sensitive = snapshot
            .files
            .iter()
            .find(|file| file.path == ".env")
            .unwrap();
        assert!(get_uncommitted_snippet(&storage, sensitive.id).is_err());
        let large = snapshot
            .files
            .iter()
            .find(|file| file.path == "large.txt")
            .unwrap();
        assert!(get_uncommitted_snippet(&storage, large.id).is_err());
        assert!(safe_relative_path("../outside.txt").is_err());
    }
}
