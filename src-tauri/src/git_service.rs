use crate::error::CommandError;
use crate::models::{
    AuthorIdentity, GitSettingsInput, GitStatus, RepositoryInput, RepositoryScanResult, ScanResult,
};
use crate::storage::{now, Storage};
use chrono::{DateTime, Local, NaiveDate, TimeZone};
use std::collections::{BTreeSet, HashSet};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;
use wait_timeout::ChildExt;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub fn git_status(storage: &Storage) -> Result<GitStatus, CommandError> {
    let settings = storage.git_settings()?;
    let executable = executable(&settings);
    let version = match run_git(
        &executable,
        &["--version".to_owned()],
        None,
        settings.timeout_seconds,
    ) {
        Ok(version) => version.trim().to_owned(),
        Err(error) => error,
    };
    Ok(GitStatus {
        available: version.starts_with("git version"),
        path: executable,
        version,
        include_merges: settings.include_merges,
        timeout_seconds: settings.timeout_seconds,
    })
}

pub fn validate_git_settings(input: &GitSettingsInput) -> Result<(), CommandError> {
    if !(5..=120).contains(&input.timeout_seconds) {
        return Err(CommandError::invalid_input(
            "Git 超时时间应为 5 至 120 秒。",
        ));
    }
    let executable = executable(input);
    let output = run_git(
        &executable,
        &["--version".to_owned()],
        None,
        input.timeout_seconds,
    )
    .map_err(|message| CommandError::service("git_unavailable", message))?;
    if !output.starts_with("git version") {
        return Err(CommandError::service(
            "git_unavailable",
            "指定程序未返回有效的 Git 版本信息。",
        ));
    }
    Ok(())
}

pub fn validate_repository(
    storage: &Storage,
    input: &RepositoryInput,
) -> Result<RepositoryInput, CommandError> {
    let settings = storage.git_settings()?;
    let executable = executable(&settings);
    let path = dunce::canonicalize(input.path.trim())
        .map_err(|_| CommandError::invalid_input("请选择存在的仓库目录。"))?;
    if !path.is_dir() {
        return Err(CommandError::invalid_input("仓库路径必须是目录。"));
    }
    let inside = run_git(
        &executable,
        &["rev-parse".to_owned(), "--is-inside-work-tree".to_owned()],
        Some(&path),
        settings.timeout_seconds,
    )
    .map_err(|message| CommandError::service("invalid_repository", message))?;
    if inside.trim() != "true" {
        return Err(CommandError::service(
            "invalid_repository",
            "所选目录不是 Git 工作仓库。",
        ));
    }
    let root = run_git(
        &executable,
        &["rev-parse".to_owned(), "--show-toplevel".to_owned()],
        Some(&path),
        settings.timeout_seconds,
    )
    .map_err(|message| CommandError::service("invalid_repository", message))?;
    let root = dunce::canonicalize(root.trim())
        .map_err(|_| CommandError::invalid_input("无法确认 Git 仓库根目录。"))?;
    Ok(RepositoryInput {
        path: root.to_string_lossy().to_string(),
        alias: input.alias.clone(),
    })
}

pub fn scan_commits(storage: &Storage, report_date: &str) -> Result<ScanResult, CommandError> {
    let date = NaiveDate::parse_from_str(report_date, "%Y-%m-%d")
        .map_err(|_| CommandError::invalid_input("扫描日期格式应为 YYYY-MM-DD。"))?;
    if date > Local::now().date_naive() {
        return Err(CommandError::invalid_input("不能扫描未来日期的提交。"));
    }
    let repositories = storage.list_repositories()?;
    let authors = storage.list_author_identities()?;
    let matcher = AuthorMatcher::new(&authors);
    if matcher.emails.is_empty() {
        return Err(CommandError::invalid_input(
            "请先配置至少一个作者邮箱，再扫描提交。",
        ));
    }
    let settings = storage.git_settings()?;
    let executable = executable(&settings);
    let mut results = Vec::new();
    let mut total_count = 0;

    for repository in repositories.into_iter().filter(|item| item.enabled) {
        let result = match scan_repository(&executable, &repository.path, date, &settings) {
            Ok(commits) => {
                let mut snapshots = Vec::new();
                let mut seen = BTreeSet::new();
                let mut repository_error = None;
                for commit in commits.into_iter().filter(|commit| matcher.matches(commit)) {
                    if !seen.insert(commit.commit_hash.clone()) {
                        continue;
                    }
                    match storage.upsert_commit(crate::storage::commits::NewCommit {
                        repository_id: repository.id,
                        commit_hash: commit.commit_hash,
                        author_name: commit.author_name,
                        author_email: commit.author_email,
                        committer_name: commit.committer_name,
                        committer_email: commit.committer_email,
                        committed_at: commit.committed_at,
                        report_date: report_date.to_owned(),
                        subject: commit.subject,
                        body: commit.body,
                        is_merge: commit.is_merge,
                        branches: commit.branches,
                        selected: settings.include_merges || !commit.is_merge,
                    }) {
                        Ok(snapshot) => snapshots.push(snapshot),
                        Err(error) => {
                            repository_error = Some(error.message);
                            break;
                        }
                    }
                }
                RepositoryScanResult {
                    repository_id: repository.id,
                    repository_alias: repository.alias,
                    commits: snapshots,
                    error: repository_error,
                }
            }
            Err(error) => RepositoryScanResult {
                repository_id: repository.id,
                repository_alias: repository.alias,
                commits: Vec::new(),
                error: Some(error),
            },
        };
        total_count += result.commits.len();
        results.push(result);
    }

    storage.log(
        if results.iter().any(|result| result.error.is_some()) {
            "warn"
        } else {
            "info"
        },
        "git.commits.scanned",
        "Git 提交扫描完成",
        serde_json::json!({
            "reportDate": report_date,
            "totalCount": total_count,
            "failedRepositories": results.iter().filter(|result| result.error.is_some()).count(),
        }),
    );
    Ok(ScanResult {
        report_date: report_date.to_owned(),
        scanned_at: now(),
        repositories: results,
        total_count,
    })
}

fn scan_repository(
    executable: &str,
    path: &str,
    date: NaiveDate,
    settings: &GitSettingsInput,
) -> Result<Vec<ParsedCommit>, String> {
    let start = local_datetime(date, true)?;
    let end = if date == Local::now().date_naive() {
        Local::now()
    } else {
        local_datetime(date, false)?
    };
    let args = vec![
        "log".to_owned(),
        "--branches".to_owned(),
        format!("--since={}", start.to_rfc3339()),
        format!("--until={}", end.to_rfc3339()),
        "--date=iso-strict".to_owned(),
        "--pretty=format:%H%x1f%an%x1f%ae%x1f%cn%x1f%ce%x1f%cI%x1f%P%x1f%D%x1f%s%x1f%B%x1e"
            .to_owned(),
        "--".to_owned(),
    ];
    let output = run_git(
        executable,
        &args,
        Some(Path::new(path)),
        settings.timeout_seconds,
    )?;
    parse_log(&output)
}

fn local_datetime(date: NaiveDate, start: bool) -> Result<DateTime<Local>, String> {
    let naive = date
        .and_hms_opt(
            if start { 0 } else { 23 },
            if start { 0 } else { 59 },
            if start { 0 } else { 59 },
        )
        .ok_or_else(|| "无法计算扫描时间范围。".to_owned())?;
    Local
        .from_local_datetime(&naive)
        .single()
        .ok_or_else(|| "本机时区转换失败，请检查系统时间设置。".to_owned())
}

fn parse_log(output: &str) -> Result<Vec<ParsedCommit>, String> {
    let mut commits = Vec::new();
    for record in output.split('\x1e') {
        let record = record.trim_matches(['\r', '\n']);
        if record.is_empty() {
            continue;
        }
        let fields: Vec<&str> = record.splitn(10, '\x1f').collect();
        if fields.len() != 10 {
            return Err("Git 返回的提交记录格式不完整。".to_owned());
        }
        commits.push(ParsedCommit {
            commit_hash: fields[0].to_owned(),
            author_name: fields[1].to_owned(),
            author_email: fields[2].to_owned(),
            committer_name: fields[3].to_owned(),
            committer_email: fields[4].to_owned(),
            committed_at: fields[5].to_owned(),
            is_merge: fields[6].split_whitespace().count() > 1,
            branches: fields[7]
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty() && *name != "HEAD" && !name.starts_with("tag:"))
                .map(|name| name.strip_prefix("HEAD -> ").unwrap_or(name).to_owned())
                .collect(),
            subject: fields[8].to_owned(),
            body: fields[9].trim_end().to_owned(),
        });
    }
    Ok(commits)
}

pub(crate) fn executable(settings: &GitSettingsInput) -> String {
    let path = settings.git_path.trim();
    if path.is_empty() {
        "git".to_owned()
    } else {
        path.to_owned()
    }
}

pub(crate) fn run_git(
    executable: &str,
    args: &[String],
    cwd: Option<&Path>,
    timeout_seconds: u64,
) -> Result<String, String> {
    run_git_bounded(executable, args, cwd, timeout_seconds, usize::MAX, &[0])
}

pub(crate) fn run_git_bounded(
    executable: &str,
    args: &[String],
    cwd: Option<&Path>,
    timeout_seconds: u64,
    max_output_bytes: usize,
    allowed_codes: &[i32],
) -> Result<String, String> {
    let mut command = Command::new(executable);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(cwd) = cwd {
        if !cwd.is_dir() {
            return Err(format!("仓库目录不存在：{}", cwd.display()));
        }
        command.current_dir(cwd);
    }
    #[cfg(windows)]
    command.creation_flags(0x08000000);

    let mut child = command.spawn().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            format!("未找到 Git 可执行文件：{executable}。请在仓库设置中指定路径。")
        } else {
            format!("无法启动 Git：{error}")
        }
    })?;
    let stdout = child.stdout.take().ok_or("无法读取 Git 标准输出。")?;
    let stderr = child.stderr.take().ok_or("无法读取 Git 错误输出。")?;
    let stdout_reader = thread::spawn(move || read_stream_bounded(stdout, max_output_bytes));
    let stderr_reader = thread::spawn(move || read_stream(stderr));

    if child
        .wait_timeout(Duration::from_secs(timeout_seconds))
        .map_err(|error| format!("等待 Git 执行失败：{error}"))?
        .is_none()
    {
        let _ = child.kill();
        let _ = child.wait();
        let _ = stdout_reader.join();
        let _ = stderr_reader.join();
        return Err(format!(
            "Git 命令超过 {timeout_seconds} 秒，已终止本次扫描。"
        ));
    }
    let status = child
        .wait()
        .map_err(|error| format!("读取 Git 状态失败：{error}"))?;
    let (stdout, output_overflowed) = stdout_reader
        .join()
        .map_err(|_| "读取 Git 输出失败。")?
        .map_err(|error| format!("读取 Git 输出失败：{error}"))?;
    if output_overflowed {
        return Err("代码片段超过大小限制，请缩小选择范围。".to_owned());
    }
    let stderr = stderr_reader
        .join()
        .map_err(|_| "读取 Git 错误信息失败。")?
        .map_err(|error| format!("读取 Git 错误信息失败：{error}"))?;
    if !allowed_codes.contains(&status.code().unwrap_or(-1)) {
        let detail = String::from_utf8_lossy(&stderr);
        return Err(format!(
            "Git 命令执行失败：{}",
            if detail.trim().is_empty() {
                "请检查仓库状态、权限和 Git 配置。"
            } else {
                detail.trim()
            }
        ));
    }
    String::from_utf8(stdout)
        .map_err(|_| "Git 返回了非 UTF-8 内容，已停止读取以保证代码与路径安全。".to_owned())
}

fn read_stream(mut stream: impl Read) -> std::io::Result<Vec<u8>> {
    let mut buffer = Vec::new();
    stream.read_to_end(&mut buffer)?;
    Ok(buffer)
}

fn read_stream_bounded(
    stream: impl Read,
    max_output_bytes: usize,
) -> std::io::Result<(Vec<u8>, bool)> {
    if max_output_bytes == usize::MAX {
        return Ok((read_stream(stream)?, false));
    }
    let mut buffer = Vec::new();
    stream
        .take((max_output_bytes as u64) + 1)
        .read_to_end(&mut buffer)?;
    let overflowed = buffer.len() > max_output_bytes;
    Ok((buffer, overflowed))
}

#[derive(Debug)]
struct ParsedCommit {
    commit_hash: String,
    author_name: String,
    author_email: String,
    committer_name: String,
    committer_email: String,
    committed_at: String,
    subject: String,
    body: String,
    is_merge: bool,
    branches: Vec<String>,
}

struct AuthorMatcher {
    emails: HashSet<String>,
    names: HashSet<String>,
}

impl AuthorMatcher {
    fn new(authors: &[AuthorIdentity]) -> Self {
        let mut emails = HashSet::new();
        let mut names = HashSet::new();
        for author in authors {
            emails.insert(author.email.to_lowercase());
            if !author.username.is_empty() {
                names.insert(author.username.to_lowercase());
            }
            names.extend(author.aliases.iter().map(|alias| alias.to_lowercase()));
        }
        Self { emails, names }
    }

    fn matches(&self, commit: &ParsedCommit) -> bool {
        self.emails.contains(&commit.author_email.to_lowercase())
            || self.emails.contains(&commit.committer_email.to_lowercase())
            || self.names.contains(&commit.author_name.to_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_unicode_multiline_commits_and_merges() {
        let output = concat!(
            "abcdef123456\x1f张三\x1fzhang@example.com\x1f张三\x1fzhang@example.com\x1f",
            "2026-11-21T10:00:00+08:00\x1fparent1 parent2\x1fHEAD -> main, dev\x1f",
            "修复 Unicode 问题\x1f修复 Unicode 问题\n\n支持中文、emoji 与特殊字符。\n\x1e"
        );
        let commits = parse_log(output).unwrap();
        assert_eq!(commits.len(), 1);
        assert!(commits[0].is_merge);
        assert_eq!(commits[0].branches, ["main", "dev"]);
        assert!(commits[0].body.contains("支持中文、emoji"));
    }

    #[test]
    fn author_matching_uses_email_and_configured_aliases() {
        let authors = vec![AuthorIdentity {
            id: 1,
            email: "dev@example.com".to_owned(),
            username: "developer".to_owned(),
            aliases: vec!["小号".to_owned()],
            created_at: String::new(),
            updated_at: String::new(),
        }];
        let matcher = AuthorMatcher::new(&authors);
        let mut commit = ParsedCommit {
            commit_hash: "abcdef123456".to_owned(),
            author_name: "其他".to_owned(),
            author_email: "DEV@example.com".to_owned(),
            committer_name: "其他".to_owned(),
            committer_email: "other@example.com".to_owned(),
            committed_at: String::new(),
            subject: String::new(),
            body: String::new(),
            is_merge: false,
            branches: Vec::new(),
        };
        assert!(matcher.matches(&commit));
        commit.author_email = "other@example.com".to_owned();
        commit.author_name = "小号".to_owned();
        assert!(matcher.matches(&commit));
        commit.author_name = "无关人员".to_owned();
        assert!(!matcher.matches(&commit));
    }

    fn git(repository: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .args(args)
            .current_dir(repository)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).to_string()
    }

    fn commit(repository: &Path, name: &str, message: &str, date: &str) {
        std::fs::write(repository.join(name), message).unwrap();
        git(repository, &["add", name]);
        let output = Command::new("git")
            .args(["commit", "-m", message])
            .current_dir(repository)
            .env("GIT_AUTHOR_DATE", date)
            .env("GIT_COMMITTER_DATE", date)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn scans_local_branches_with_local_date_and_unicode_paths() {
        let directory = tempfile::tempdir().unwrap();
        let repository = directory.path().join("中文 仓库");
        std::fs::create_dir(&repository).unwrap();
        git(&repository, &["init"]);
        git(&repository, &["symbolic-ref", "HEAD", "refs/heads/main"]);
        git(&repository, &["config", "user.name", "测试用户"]);
        git(&repository, &["config", "user.email", "dev@example.com"]);
        git(&repository, &["config", "commit.gpgsign", "false"]);
        commit(
            &repository,
            "README.md",
            "初始提交：支持中文 ✓",
            "2026-11-21T00:30:00+08:00",
        );
        git(&repository, &["checkout", "-b", "dev"]);
        commit(
            &repository,
            "feature.txt",
            "另一分支的多行提交\n\n第二行内容",
            "2026-11-21T10:00:00+08:00",
        );
        git(&repository, &["checkout", "main"]);
        let settings = GitSettingsInput {
            git_path: String::new(),
            include_merges: false,
            timeout_seconds: 20,
        };
        let commits = scan_repository(
            "git",
            repository.to_str().unwrap(),
            NaiveDate::from_ymd_opt(2026, 11, 21).unwrap(),
            &settings,
        )
        .unwrap();
        assert_eq!(commits.len(), 2);
        assert!(commits
            .iter()
            .any(|commit| commit.subject.contains("初始提交")));
        assert!(commits
            .iter()
            .any(|commit| commit.body.contains("第二行内容")));
    }

    #[test]
    fn scans_multiple_repositories_without_cross_repository_deduplication() {
        let directory = tempfile::tempdir().unwrap();
        let storage = Storage::open(directory.path().join("test.db")).unwrap();
        storage
            .save_author_identity(
                None,
                crate::models::AuthorIdentityInput {
                    email: "dev@example.com".to_owned(),
                    username: "测试用户".to_owned(),
                    aliases: vec![],
                },
            )
            .unwrap();
        for (name, alias) in [
            ("repo-a", "仓库 A"),
            ("repo-b", "仓库 B"),
            ("invalid", "失效仓库"),
        ] {
            let path = directory.path().join(name);
            std::fs::create_dir(&path).unwrap();
            if name != "invalid" {
                git(&path, &["init"]);
                git(&path, &["symbolic-ref", "HEAD", "refs/heads/main"]);
                git(&path, &["config", "user.name", "测试用户"]);
                git(&path, &["config", "user.email", "dev@example.com"]);
                git(&path, &["config", "commit.gpgsign", "false"]);
                commit(&path, "README.md", "相同提交", "2026-11-21T09:00:00+08:00");
                if name == "repo-b" {
                    git(&path, &["config", "user.name", "其他人员"]);
                    git(&path, &["config", "user.email", "other@example.com"]);
                    commit(
                        &path,
                        "other.txt",
                        "非本人提交",
                        "2026-11-21T10:00:00+08:00",
                    );
                }
            }
            storage
                .save_repository(
                    None,
                    RepositoryInput {
                        path: path.to_string_lossy().to_string(),
                        alias: alias.to_owned(),
                    },
                )
                .unwrap();
        }
        let result = scan_commits(&storage, "2026-11-21").unwrap();
        assert_eq!(result.total_count, 2);
        assert!(result.repositories.iter().any(|item| item.error.is_some()));
        let commits: Vec<_> = result
            .repositories
            .iter()
            .flat_map(|item| item.commits.iter())
            .collect();
        let hashes: HashSet<_> = commits.iter().map(|commit| &commit.commit_hash).collect();
        let repository_ids: HashSet<_> =
            commits.iter().map(|commit| commit.repository_id).collect();
        assert_eq!(hashes.len(), 1);
        assert_eq!(repository_ids.len(), 2);
        assert!(commits
            .iter()
            .all(|commit| commit.author_email == "dev@example.com"));
    }

    #[test]
    fn invalid_repository_returns_an_error() {
        let directory = tempfile::tempdir().unwrap();
        let settings = GitSettingsInput {
            git_path: String::new(),
            include_merges: false,
            timeout_seconds: 20,
        };
        let result = scan_repository(
            "git",
            directory.path().to_str().unwrap(),
            NaiveDate::from_ymd_opt(2026, 11, 21).unwrap(),
            &settings,
        );
        assert!(result.is_err());
    }
}
