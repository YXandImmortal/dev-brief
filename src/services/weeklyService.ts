import { command } from './command'
import type {
  GenerateWeeklyInput,
  SaveWeeklyReportInput,
  WeeklyCoverageDay,
  WeeklyGenerationPreview,
  WeeklyKind,
  WeeklyReport,
} from '../types/weekly'

export function getWeeklyReport(kind: WeeklyKind, weekStart: string): Promise<WeeklyReport> {
  return command('get_weekly_report', { kind, weekStart })
}

export function listWeeklyReports(kind?: WeeklyKind): Promise<WeeklyReport[]> {
  return command('list_weekly_reports', { kind })
}

export function getWeeklyCoverage(
  weekStart: string,
  selectedDates?: string[],
): Promise<WeeklyCoverageDay[]> {
  return command('get_weekly_coverage', { weekStart, selectedDates })
}

export function getWeeklySelectedDates(weeklyReportId: number): Promise<string[]> {
  return command('get_weekly_selected_dates', { weeklyReportId })
}

export function saveWeeklyReport(input: SaveWeeklyReportInput): Promise<WeeklyReport> {
  return command('save_weekly_report', { input })
}

export function archiveWeeklyReport(
  kind: WeeklyKind,
  weekStart: string,
): Promise<WeeklyReport> {
  return command('archive_weekly_report', { kind, weekStart })
}

export function previewWeeklyGeneration(
  input: GenerateWeeklyInput,
): Promise<WeeklyGenerationPreview> {
  return command('preview_weekly_generation', { input })
}

export function generateWeeklyReport(input: GenerateWeeklyInput): Promise<WeeklyReport> {
  return command('generate_weekly_report', { input })
}
