import type { CommitSnapshot } from '../types/git'
import type { DocumentSource } from '../types/document'
import type {
  DailyReport,
  GenerateDailyInput,
  GenerationPreview,
  OperationResult,
  ReportKind,
  ReportVersion,
  SaveDailyReportInput,
} from '../types/report'
import { command } from './command'

export { getErrorMessage } from './command'

export function getTodayDailyReport(): Promise<DailyReport> {
  return command('get_today_daily_report')
}

export function getDailyReport(reportDate: string): Promise<DailyReport> {
  return command('get_daily_report', { reportDate })
}

export function listDailyReports(limit = 90): Promise<DailyReport[]> {
  return command('list_daily_reports', { limit })
}

export function listDailyCommits(reportDate: string): Promise<CommitSnapshot[]> {
  return command('list_daily_commits', { reportDate })
}

export function listDailyDocuments(reportDate: string): Promise<DocumentSource[]> {
  return command('list_daily_documents', { reportDate })
}

export function saveDailyReport(input: SaveDailyReportInput): Promise<DailyReport> {
  return command('save_daily_report', { input })
}

export function archiveDailyReport(reportDate: string): Promise<DailyReport> {
  return command('archive_daily_report', { reportDate })
}

export function listReportVersions(
  reportType: ReportKind,
  reportId: number,
): Promise<ReportVersion[]> {
  return command('list_report_versions', { reportType, reportId })
}

export function previewDailyGeneration(input: GenerateDailyInput): Promise<GenerationPreview> {
  return command('preview_daily_generation', { input })
}

export function generateDailyReport(input: GenerateDailyInput): Promise<DailyReport> {
  return command('generate_daily_report', { input })
}

export function testModelConnection(): Promise<OperationResult> {
  return command('test_model_connection')
}
