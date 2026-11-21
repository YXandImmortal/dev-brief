import type { ReportStatus } from './report'
import type { WorkdayOverrideKind } from './settings'

export type WeeklyKind = 'company' | 'school'

export interface WeeklyReport {
  id: number
  kind: WeeklyKind
  weekStart: string
  weekEnd: string
  manualInput: string
  nextWeekPlan: string
  content: string
  modelRawOutput: string | null
  modelName: string | null
  promptSnapshot: string | null
  inputMaterials: string
  modelGeneratedAt: string | null
  status: ReportStatus
  sourceSignature: string
  stale: boolean
  selectionConfigured: boolean
  createdAt: string
  updatedAt: string
  archivedAt: string | null
}

export interface WeeklyCoverageDay {
  date: string
  dailyReportId: number | null
  status: 'archived' | 'draft' | 'missing'
  selected: boolean
  excluded: boolean
  isWorkday: boolean
  overrideKind: WorkdayOverrideKind | null
}

export interface SaveWeeklyReportInput {
  kind: WeeklyKind
  weekStart: string
  manualInput: string
  nextWeekPlan: string
  content: string
  selectedDates: string[]
}

export interface GenerateWeeklyInput {
  kind: WeeklyKind
  weekStart: string
  selectedDates: string[]
  manualInput: string
  nextWeekPlan: string
  allowOverwrite: boolean
}

export interface WeeklyGenerationPreview {
  kind: WeeklyKind
  weekStart: string
  weekEnd: string
  prompt: string
  materials: string
  model: string
  templateId: number
  templateVersion: number
  coverage: WeeklyCoverageDay[]
  sourceSignature: string
}
