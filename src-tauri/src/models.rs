use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Repository {
    pub id: i64,
    pub path: String,
    pub alias: String,
    pub enabled: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryInput {
    pub path: String,
    pub alias: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthorIdentity {
    pub id: i64,
    pub email: String,
    pub username: String,
    pub aliases: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthorIdentityInput {
    pub email: String,
    pub username: String,
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitSnapshot {
    pub id: i64,
    pub repository_id: i64,
    pub repository_alias: String,
    pub repository_path: String,
    pub commit_hash: String,
    pub short_hash: String,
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryScanResult {
    pub repository_id: i64,
    pub repository_alias: String,
    pub commits: Vec<CommitSnapshot>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub report_date: String,
    pub scanned_at: String,
    pub repositories: Vec<RepositoryScanResult>,
    pub total_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptTemplate {
    pub id: i64,
    pub kind: String,
    pub name: String,
    pub content: String,
    pub version: i64,
    pub active: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptTemplateInput {
    pub kind: String,
    pub name: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelSettings {
    pub base_url: String,
    pub model: String,
    pub timeout_seconds: u64,
    pub max_tokens: u64,
    pub has_api_key: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelSettingsInput {
    pub base_url: String,
    pub model: String,
    pub timeout_seconds: u64,
    pub max_tokens: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerationPreview {
    pub prompt: String,
    pub materials: String,
    pub model: String,
    pub template_id: i64,
    pub template_version: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateDailyInput {
    pub report_date: String,
    pub manual_input: String,
    pub commit_ids: Vec<i64>,
    #[serde(default)]
    pub uncommitted: Vec<UncommittedSelectionInput>,
    #[serde(default)]
    pub document_summary_ids: Vec<i64>,
    pub allow_overwrite: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportVersion {
    pub id: i64,
    pub report_type: String,
    pub report_id: i64,
    pub content: String,
    pub model_raw_output: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyReport {
    pub id: i64,
    pub kind: String,
    pub week_start: String,
    pub week_end: String,
    pub manual_input: String,
    pub next_week_plan: String,
    pub content: String,
    pub model_raw_output: Option<String>,
    pub model_name: Option<String>,
    pub prompt_snapshot: Option<String>,
    pub input_materials: String,
    pub model_generated_at: Option<String>,
    pub status: String,
    pub source_signature: String,
    pub stale: bool,
    pub selection_configured: bool,
    pub created_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveWeeklyReportInput {
    pub kind: String,
    pub week_start: String,
    pub manual_input: String,
    pub next_week_plan: String,
    pub content: String,
    pub selected_dates: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateWeeklyInput {
    pub kind: String,
    pub week_start: String,
    pub selected_dates: Vec<String>,
    pub manual_input: String,
    pub next_week_plan: String,
    pub allow_overwrite: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyCoverageDay {
    pub date: String,
    pub daily_report_id: Option<i64>,
    pub status: String,
    pub selected: bool,
    pub excluded: bool,
    pub is_workday: bool,
    pub override_kind: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyGenerationPreview {
    pub kind: String,
    pub week_start: String,
    pub week_end: String,
    pub prompt: String,
    pub materials: String,
    pub model: String,
    pub template_id: i64,
    pub template_version: i64,
    pub coverage: Vec<WeeklyCoverageDay>,
    pub source_signature: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderRule {
    pub kind: String,
    pub enabled: bool,
    pub weekdays: Vec<u8>,
    pub time_of_day: String,
    pub advance_minutes: i64,
    pub catch_up: bool,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderRuleInput {
    pub kind: String,
    pub enabled: bool,
    pub weekdays: Vec<u8>,
    pub time_of_day: String,
    pub advance_minutes: i64,
    pub catch_up: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderLog {
    pub id: i64,
    pub rule_kind: String,
    pub target_period: String,
    pub scheduled_at: String,
    pub actual_at: Option<String>,
    pub action: String,
    pub detail: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationResult {
    pub success: bool,
    pub message: String,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitStatus {
    pub available: bool,
    pub path: String,
    pub version: String,
    pub include_merges: bool,
    pub timeout_seconds: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitSettingsInput {
    pub git_path: String,
    pub include_merges: bool,
    pub timeout_seconds: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkdayOverride {
    pub id: i64,
    pub date: String,
    pub kind: String,
    pub reason: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkdayOverrideInput {
    pub date: String,
    pub kind: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkdaySettings {
    pub weekdays: Vec<u8>,
    pub overrides: Vec<WorkdayOverride>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkdayStatus {
    pub date: String,
    pub weekday: u8,
    pub base_workday: bool,
    pub is_workday: bool,
    pub override_kind: Option<String>,
    pub override_id: Option<i64>,
    pub reason: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UncommittedFile {
    pub id: i64,
    pub path: String,
    pub change_kind: String,
    pub staged_status: String,
    pub added_lines: i64,
    pub deleted_lines: i64,
    pub is_binary: bool,
    pub is_sensitive: bool,
    pub selected: bool,
    pub include_in_prompt: bool,
    pub snippet: Option<String>,
    pub snippet_hash: Option<String>,
    pub content_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UncommittedSnapshot {
    pub id: i64,
    pub repository_id: i64,
    pub repository_alias: String,
    pub repository_path: String,
    pub report_date: String,
    pub scanned_at: String,
    pub test_status: String,
    pub created_at: String,
    pub updated_at: String,
    pub files: Vec<UncommittedFile>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UncommittedRepositoryResult {
    pub repository_id: i64,
    pub repository_alias: String,
    pub snapshot: Option<UncommittedSnapshot>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UncommittedScanResult {
    pub report_date: String,
    pub scanned_at: String,
    pub repositories: Vec<UncommittedRepositoryResult>,
    pub total_files: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UncommittedSelectionInput {
    pub report_date: String,
    pub repository_id: i64,
    pub file_ids: Vec<i64>,
    pub snippet_file_ids: Vec<i64>,
    pub test_status: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UncommittedSnippet {
    pub file_id: i64,
    pub path: String,
    pub snippet: String,
    pub snippet_hash: String,
    pub size_bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UncommittedPolicy {
    pub max_files: usize,
    pub max_file_kib: usize,
    pub max_total_kib: usize,
}

impl UncommittedPolicy {
    pub fn max_file_bytes(&self) -> usize {
        self.max_file_kib.saturating_mul(1024)
    }

    pub fn max_total_bytes(&self) -> usize {
        self.max_total_kib.saturating_mul(1024)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentPolicy {
    pub max_documents: usize,
    pub max_file_kib: usize,
    pub max_document_chars: usize,
    pub max_total_chars: usize,
    pub sensitive_patterns: Vec<String>,
}

impl Default for DocumentPolicy {
    fn default() -> Self {
        Self {
            max_documents: 10,
            max_file_kib: 2048,
            max_document_chars: 50_000,
            max_total_chars: 100_000,
            sensitive_patterns: Vec::new(),
        }
    }
}

impl DocumentPolicy {
    pub fn max_file_bytes(&self) -> usize {
        self.max_file_kib.saturating_mul(1024)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSummary {
    pub id: i64,
    pub document_id: i64,
    pub snapshot_id: i64,
    pub version: i64,
    pub summary_text: String,
    pub model_raw_output: Option<String>,
    pub model_name: Option<String>,
    pub prompt_snapshot: Option<String>,
    pub input_materials: String,
    pub model_generated_at: Option<String>,
    pub work_status: String,
    pub note: String,
    pub status: String,
    pub is_current: bool,
    pub is_selected: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSnapshot {
    pub id: i64,
    pub document_id: i64,
    pub content_hash: String,
    pub extracted_text: Option<String>,
    pub char_count: usize,
    pub size_bytes: u64,
    pub parser_name: String,
    pub parser_version: String,
    pub parse_status: String,
    pub parse_error: Option<String>,
    pub scanned_at: String,
    pub is_current: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentItem {
    pub id: i64,
    pub path: String,
    pub file_name: String,
    pub extension: String,
    pub work_status: String,
    pub note: String,
    pub removed: bool,
    pub created_at: String,
    pub updated_at: String,
    pub snapshot: Option<DocumentSnapshot>,
    pub summary: Option<DocumentSummary>,
    pub daily_report_ids: Vec<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentDetail {
    pub document: DocumentItem,
    pub snapshots: Vec<DocumentSnapshot>,
    pub summaries: Vec<DocumentSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentImportItem {
    pub path: String,
    pub file_name: String,
    pub document: Option<DocumentItem>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentImportResult {
    pub items: Vec<DocumentImportItem>,
    pub imported_count: usize,
    pub failed_count: usize,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDocumentStatusInput {
    pub document_id: i64,
    pub work_status: String,
    pub note: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDocumentSummaryInput {
    pub summary_id: i64,
    pub summary_text: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmDocumentSummaryInput {
    pub summary_id: i64,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSource {
    pub summary_id: i64,
    pub document_id: i64,
    pub snapshot_id: i64,
    pub summary_version: i64,
    pub file_name: String,
    pub work_status: String,
    pub note: String,
    pub summary_text: String,
    pub content_hash: String,
    pub parser_name: String,
    pub parser_version: String,
    pub is_current: bool,
}
