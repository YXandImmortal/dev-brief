use crate::ai_service;
use crate::credential_service;
use crate::document_ai_service;
use crate::document_service;
use crate::error::CommandError;
use crate::git_service;
use crate::models::{
    AuthorIdentity, AuthorIdentityInput, CommitSnapshot, ConfirmDocumentSummaryInput,
    DocumentDetail, DocumentImportResult, DocumentItem, DocumentPolicy, DocumentSource,
    GenerateDailyInput, GenerateWeeklyInput, GenerationPreview, GitSettingsInput, GitStatus,
    ModelSettings, ModelSettingsInput, OperationResult, PromptTemplate, PromptTemplateInput,
    ReminderLog, ReminderRule, ReminderRuleInput, ReportVersion, Repository, RepositoryInput,
    SaveDocumentSummaryInput, SaveWeeklyReportInput, ScanResult, UncommittedFile,
    UncommittedPolicy, UncommittedScanResult, UncommittedSelectionInput, UncommittedSnapshot,
    UncommittedSnippet, UpdateDocumentStatusInput, WeeklyCoverageDay, WeeklyGenerationPreview,
    WeeklyReport, WorkdayOverride, WorkdayOverrideInput, WorkdaySettings, WorkdayStatus,
};
use crate::reminder_service;
use crate::storage::{DailyReport, SaveDailyReportInput, Storage};
use crate::system_service;
use crate::uncommitted_service;
use crate::weekly_ai_service;
use crate::workday_service;
use chrono::{Local, Utc};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;

#[tauri::command]
pub fn get_today_daily_report(storage: State<'_, Storage>) -> Result<DailyReport, CommandError> {
    let report_date = Local::now().format("%Y-%m-%d").to_string();
    storage.get_or_create(&report_date)
}

#[tauri::command]
pub fn save_daily_report(
    input: SaveDailyReportInput,
    storage: State<'_, Storage>,
) -> Result<DailyReport, CommandError> {
    storage.save_daily_report(input)
}

#[tauri::command]
pub fn archive_daily_report(
    report_date: String,
    storage: State<'_, Storage>,
) -> Result<DailyReport, CommandError> {
    storage.archive_daily_report(&report_date)
}

#[tauri::command]
pub fn get_daily_report(
    report_date: String,
    storage: State<'_, Storage>,
) -> Result<DailyReport, CommandError> {
    storage.get_or_create(&report_date)
}

#[tauri::command]
pub fn list_daily_reports(
    limit: Option<u32>,
    storage: State<'_, Storage>,
) -> Result<Vec<DailyReport>, CommandError> {
    storage.list_daily_reports(limit.unwrap_or(90))
}

#[tauri::command]
pub fn list_daily_commits(
    report_date: String,
    storage: State<'_, Storage>,
) -> Result<Vec<CommitSnapshot>, CommandError> {
    let report = storage.get_or_create(&report_date)?;
    storage.daily_commits(report.id)
}

#[tauri::command]
pub fn list_daily_uncommitted_files(
    report_date: String,
    storage: State<'_, Storage>,
) -> Result<Vec<UncommittedFile>, CommandError> {
    let report = storage.get_or_create(&report_date)?;
    storage.daily_uncommitted_files(report.id)
}

#[tauri::command]
pub fn list_daily_documents(
    report_date: String,
    storage: State<'_, Storage>,
) -> Result<Vec<DocumentSource>, CommandError> {
    let report = storage.get_or_create(&report_date)?;
    storage.daily_documents(report.id)
}

#[tauri::command]
pub fn list_report_versions(
    report_type: String,
    report_id: i64,
    storage: State<'_, Storage>,
) -> Result<Vec<ReportVersion>, CommandError> {
    storage.list_report_versions(&report_type, report_id)
}

#[tauri::command]
pub fn preview_daily_generation(
    input: GenerateDailyInput,
    storage: State<'_, Storage>,
) -> Result<GenerationPreview, CommandError> {
    ai_service::daily_preview(&storage, &input)
}

#[tauri::command]
pub async fn generate_daily_report(
    input: GenerateDailyInput,
    storage: State<'_, Storage>,
) -> Result<DailyReport, CommandError> {
    ai_service::generate_daily(&storage, input).await
}

#[tauri::command]
pub async fn test_model_connection(
    storage: State<'_, Storage>,
) -> Result<OperationResult, CommandError> {
    ai_service::test_connection(&storage).await
}

#[tauri::command]
pub fn get_weekly_report(
    kind: String,
    week_start: String,
    storage: State<'_, Storage>,
) -> Result<WeeklyReport, CommandError> {
    storage.get_or_create_weekly(&kind, &week_start)
}

#[tauri::command]
pub fn list_weekly_reports(
    kind: Option<String>,
    storage: State<'_, Storage>,
) -> Result<Vec<WeeklyReport>, CommandError> {
    storage.list_weekly_reports(kind.as_deref())
}

#[tauri::command]
pub fn get_weekly_coverage(
    week_start: String,
    selected_dates: Option<Vec<String>>,
    storage: State<'_, Storage>,
) -> Result<Vec<WeeklyCoverageDay>, CommandError> {
    storage.weekly_coverage(&week_start, selected_dates.as_deref())
}

#[tauri::command]
pub fn get_weekly_selected_dates(
    weekly_report_id: i64,
    storage: State<'_, Storage>,
) -> Result<Vec<String>, CommandError> {
    storage.weekly_selected_dates(weekly_report_id)
}

#[tauri::command]
pub fn save_weekly_report(
    input: SaveWeeklyReportInput,
    storage: State<'_, Storage>,
) -> Result<WeeklyReport, CommandError> {
    storage.save_weekly_report(input)
}

#[tauri::command]
pub fn archive_weekly_report(
    kind: String,
    week_start: String,
    storage: State<'_, Storage>,
) -> Result<WeeklyReport, CommandError> {
    storage.archive_weekly_report(&kind, &week_start)
}

#[tauri::command]
pub fn preview_weekly_generation(
    input: GenerateWeeklyInput,
    storage: State<'_, Storage>,
) -> Result<WeeklyGenerationPreview, CommandError> {
    weekly_ai_service::weekly_preview(&storage, &input)
}

#[tauri::command]
pub async fn generate_weekly_report(
    input: GenerateWeeklyInput,
    storage: State<'_, Storage>,
) -> Result<WeeklyReport, CommandError> {
    weekly_ai_service::generate_weekly(&storage, input).await
}

#[tauri::command]
pub fn export_text(
    content: String,
    path: String,
    format: String,
) -> Result<OperationResult, CommandError> {
    system_service::export_text(&content, &path, &format)
}

#[tauri::command]
pub fn list_repositories(storage: State<'_, Storage>) -> Result<Vec<Repository>, CommandError> {
    storage.list_repositories()
}

#[tauri::command(async)]
pub fn save_repository(
    id: Option<i64>,
    input: RepositoryInput,
    storage: State<'_, Storage>,
) -> Result<Repository, CommandError> {
    let input = git_service::validate_repository(&storage, &input)?;
    storage.save_repository(id, input)
}

#[tauri::command]
pub fn set_repository_enabled(
    id: i64,
    enabled: bool,
    storage: State<'_, Storage>,
) -> Result<(), CommandError> {
    storage.set_repository_enabled(id, enabled)
}

#[tauri::command]
pub fn delete_repository(id: i64, storage: State<'_, Storage>) -> Result<(), CommandError> {
    storage.delete_repository(id)
}

#[tauri::command]
pub fn list_author_identities(
    storage: State<'_, Storage>,
) -> Result<Vec<AuthorIdentity>, CommandError> {
    storage.list_author_identities()
}

#[tauri::command]
pub fn save_author_identity(
    id: Option<i64>,
    input: AuthorIdentityInput,
    storage: State<'_, Storage>,
) -> Result<AuthorIdentity, CommandError> {
    storage.save_author_identity(id, input)
}

#[tauri::command]
pub fn delete_author_identity(id: i64, storage: State<'_, Storage>) -> Result<(), CommandError> {
    storage.delete_author_identity(id)
}

#[tauri::command(async)]
pub fn get_git_status(storage: State<'_, Storage>) -> Result<GitStatus, CommandError> {
    git_service::git_status(&storage)
}

#[tauri::command(async)]
pub fn save_git_settings(
    input: GitSettingsInput,
    storage: State<'_, Storage>,
) -> Result<GitStatus, CommandError> {
    git_service::validate_git_settings(&input)?;
    storage.save_git_settings(input)?;
    git_service::git_status(&storage)
}

#[tauri::command(async)]
pub fn scan_git_commits(
    report_date: String,
    storage: State<'_, Storage>,
) -> Result<ScanResult, CommandError> {
    git_service::scan_commits(&storage, &report_date)
}

#[tauri::command]
pub fn get_model_settings(storage: State<'_, Storage>) -> Result<ModelSettings, CommandError> {
    storage.model_settings(credential_service::has_api_key()?)
}

#[tauri::command]
pub fn save_model_settings(
    input: ModelSettingsInput,
    storage: State<'_, Storage>,
) -> Result<ModelSettings, CommandError> {
    let url = reqwest::Url::parse(input.base_url.trim())
        .map_err(|_| CommandError::invalid_input("API 基础地址格式不正确。"))?;
    if url.scheme() != "https" || url.host_str().is_none() {
        return Err(CommandError::invalid_input(
            "API 基础地址必须使用有效的 HTTPS 地址。",
        ));
    }
    storage.save_model_settings(input)?;
    storage.model_settings(credential_service::has_api_key()?)
}

#[tauri::command]
pub fn save_api_key(
    api_key: String,
    storage: State<'_, Storage>,
) -> Result<ModelSettings, CommandError> {
    credential_service::set_api_key(&api_key)?;
    storage.model_settings(true)
}

#[tauri::command]
pub fn delete_api_key(storage: State<'_, Storage>) -> Result<ModelSettings, CommandError> {
    credential_service::delete_api_key()?;
    storage.model_settings(false)
}

#[tauri::command]
pub fn list_prompt_templates(
    storage: State<'_, Storage>,
) -> Result<Vec<PromptTemplate>, CommandError> {
    storage.list_prompt_templates()
}

#[tauri::command]
pub fn save_prompt_template(
    input: PromptTemplateInput,
    storage: State<'_, Storage>,
) -> Result<PromptTemplate, CommandError> {
    storage.save_prompt_template(input)
}

#[tauri::command(async)]
pub fn import_documents(
    paths: Vec<String>,
    text_encoding: Option<String>,
    storage: State<'_, Storage>,
) -> Result<DocumentImportResult, CommandError> {
    document_service::import_documents(&storage, paths, text_encoding)
}

#[tauri::command]
pub fn list_documents(storage: State<'_, Storage>) -> Result<Vec<DocumentItem>, CommandError> {
    storage.list_documents()
}

#[tauri::command]
pub fn get_document(
    document_id: i64,
    storage: State<'_, Storage>,
) -> Result<DocumentDetail, CommandError> {
    storage.get_document_detail(document_id)
}

#[tauri::command]
pub fn remove_document(
    document_id: i64,
    storage: State<'_, Storage>,
) -> Result<DocumentItem, CommandError> {
    storage.remove_document(document_id)
}

#[tauri::command]
pub fn update_document_status(
    input: UpdateDocumentStatusInput,
    storage: State<'_, Storage>,
) -> Result<DocumentItem, CommandError> {
    storage.update_document_status(input.document_id, &input.work_status, &input.note)
}

#[tauri::command]
pub fn preview_document_summary(
    document_id: i64,
    storage: State<'_, Storage>,
) -> Result<GenerationPreview, CommandError> {
    document_ai_service::document_summary_preview(&storage, document_id)
}

#[tauri::command]
pub async fn generate_document_summary(
    document_id: i64,
    allow_overwrite: bool,
    storage: State<'_, Storage>,
) -> Result<DocumentItem, CommandError> {
    document_ai_service::generate_document_summary(&storage, document_id, allow_overwrite).await
}

#[tauri::command]
pub fn save_document_summary(
    input: SaveDocumentSummaryInput,
    storage: State<'_, Storage>,
) -> Result<DocumentItem, CommandError> {
    storage.save_document_summary(input.summary_id, &input.summary_text)
}

#[tauri::command]
pub fn confirm_document_summary(
    input: ConfirmDocumentSummaryInput,
    storage: State<'_, Storage>,
) -> Result<DocumentItem, CommandError> {
    storage.confirm_document_summary(input.summary_id, input.selected)
}

#[tauri::command]
pub fn get_document_policy(storage: State<'_, Storage>) -> Result<DocumentPolicy, CommandError> {
    storage.document_policy()
}

#[tauri::command]
pub fn save_document_policy(
    input: DocumentPolicy,
    storage: State<'_, Storage>,
) -> Result<DocumentPolicy, CommandError> {
    storage.save_document_policy(input)?;
    storage.document_policy()
}

#[tauri::command(async)]
pub fn scan_uncommitted_changes(
    report_date: String,
    repository_id: Option<i64>,
    storage: State<'_, Storage>,
) -> Result<UncommittedScanResult, CommandError> {
    uncommitted_service::scan_uncommitted_changes(&storage, &report_date, repository_id)
}

#[tauri::command]
pub fn get_uncommitted_selection(
    report_date: String,
    repository_id: i64,
    storage: State<'_, Storage>,
) -> Result<Option<UncommittedSnapshot>, CommandError> {
    storage.get_uncommitted_snapshot(repository_id, &report_date)
}

#[tauri::command]
pub fn save_uncommitted_selection(
    input: UncommittedSelectionInput,
    storage: State<'_, Storage>,
) -> Result<UncommittedSnapshot, CommandError> {
    storage.save_uncommitted_selection(input)
}

#[tauri::command(async)]
pub fn get_uncommitted_snippet(
    file_id: i64,
    storage: State<'_, Storage>,
) -> Result<UncommittedSnippet, CommandError> {
    uncommitted_service::get_uncommitted_snippet(&storage, file_id)
}

#[tauri::command]
pub fn get_uncommitted_policy(
    storage: State<'_, Storage>,
) -> Result<UncommittedPolicy, CommandError> {
    storage.uncommitted_policy()
}

#[tauri::command]
pub fn save_uncommitted_policy(
    input: UncommittedPolicy,
    storage: State<'_, Storage>,
) -> Result<UncommittedPolicy, CommandError> {
    storage.save_uncommitted_policy(input)?;
    storage.uncommitted_policy()
}

#[tauri::command]
pub fn get_workday_settings(storage: State<'_, Storage>) -> Result<WorkdaySettings, CommandError> {
    storage.workday_settings()
}

#[tauri::command]
pub fn save_workday_weekdays(
    weekdays: Vec<u8>,
    storage: State<'_, Storage>,
) -> Result<(), CommandError> {
    storage.save_workday_weekdays(&weekdays)
}

#[tauri::command]
pub fn upsert_workday_override(
    input: WorkdayOverrideInput,
    storage: State<'_, Storage>,
) -> Result<WorkdayOverride, CommandError> {
    storage.upsert_workday_override(input)
}

#[tauri::command]
pub fn delete_workday_override(id: i64, storage: State<'_, Storage>) -> Result<(), CommandError> {
    storage.delete_workday_override(id)
}

#[tauri::command]
pub fn get_workday_status(
    date: String,
    storage: State<'_, Storage>,
) -> Result<WorkdayStatus, CommandError> {
    workday_service::get_status(&storage, &date)
}

#[tauri::command]
pub fn list_reminder_rules(storage: State<'_, Storage>) -> Result<Vec<ReminderRule>, CommandError> {
    storage.list_reminder_rules()
}

#[tauri::command]
pub fn save_reminder_rule(
    input: ReminderRuleInput,
    storage: State<'_, Storage>,
) -> Result<(), CommandError> {
    storage.save_reminder_rule(input)
}

#[tauri::command]
pub fn list_reminder_logs(
    limit: Option<u32>,
    storage: State<'_, Storage>,
) -> Result<Vec<ReminderLog>, CommandError> {
    storage.list_reminder_logs(limit.unwrap_or(50))
}

#[tauri::command]
pub fn send_test_notification(app: AppHandle) -> Result<OperationResult, CommandError> {
    reminder_service::send_test_notification(&app)
}

#[tauri::command]
pub fn get_autostart_enabled(app: AppHandle) -> Result<bool, CommandError> {
    app.autolaunch()
        .is_enabled()
        .map_err(|_| CommandError::service("autostart_failed", "无法读取开机启动状态。"))
}

#[tauri::command]
pub fn set_autostart_enabled(
    enabled: bool,
    app: AppHandle,
    storage: State<'_, Storage>,
) -> Result<bool, CommandError> {
    let manager = app.autolaunch();
    let result = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    result.map_err(|_| {
        CommandError::service(
            "autostart_failed",
            "开机启动设置失败，请检查当前用户启动项权限。",
        )
    })?;
    storage.set_setting("autostart", &enabled.to_string())?;
    Ok(enabled)
}

#[tauri::command]
pub fn get_database_path(app: AppHandle) -> Result<String, CommandError> {
    let path = app
        .path()
        .app_data_dir()
        .map_err(|_| CommandError::service("storage_error", "无法确认应用数据目录。"))?
        .join("devbrief.db");
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn list_diagnostic_logs(
    limit: Option<u32>,
    storage: State<'_, Storage>,
) -> Result<crate::logging_service::LogOverview, CommandError> {
    storage.recent_logs(limit.unwrap_or(50))
}

#[tauri::command]
pub fn clear_diagnostic_logs(storage: State<'_, Storage>) -> Result<OperationResult, CommandError> {
    storage.clear_logs()
}

#[tauri::command(async)]
pub fn export_diagnostic_logs(
    path: String,
    storage: State<'_, Storage>,
) -> Result<OperationResult, CommandError> {
    storage.export_logs(&path)
}

#[tauri::command(async)]
pub fn backup_database(
    path: String,
    storage: State<'_, Storage>,
) -> Result<OperationResult, CommandError> {
    let path = storage.backup_to(&path)?;
    storage.log(
        "info",
        "database.backup.completed",
        "数据库备份已完成",
        serde_json::json!({"path": path}),
    );
    Ok(OperationResult {
        success: true,
        message: "数据库备份已完成，不包含 API Key。".to_owned(),
        path: Some(path),
    })
}

#[tauri::command(async)]
pub fn restore_database(
    path: String,
    app: AppHandle,
    storage: State<'_, Storage>,
) -> Result<OperationResult, CommandError> {
    let backup_dir = app
        .path()
        .app_data_dir()
        .map_err(|_| CommandError::service("storage_error", "无法确认应用数据目录。"))?
        .join("backups");
    std::fs::create_dir_all(&backup_dir)?;
    let safety_path = backup_dir.join(format!(
        "before-restore-{}.db",
        Utc::now().format("%Y%m%d-%H%M%S%.3f")
    ));
    let safety_path = storage.backup_to(&safety_path.to_string_lossy())?;
    if let Err(error) = storage.restore_from(&path) {
        return Err(CommandError::service(
            "restore_failed",
            format!("{} 恢复前安全备份保存在：{}", error.message, safety_path),
        ));
    }
    storage.log(
        "info",
        "database.restored",
        "数据库恢复完成",
        serde_json::json!({"source": path}),
    );
    let result = OperationResult {
        success: true,
        message: "数据库恢复完成，已保留恢复前安全备份。".to_owned(),
        path: Some(safety_path),
    };
    let _ = app.emit("database-restored", &result);
    Ok(result)
}
