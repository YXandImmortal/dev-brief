import type { CommitSnapshot } from './git'
import type { OperationResult } from './settings'
import type { UncommittedSelectionInput } from './uncommitted'

export type ReportStatus = 'draft' | 'archived'
export type ReportKind = 'daily' | 'company' | 'school'

export interface DailyReport {
  id: number
  reportDate: string
  manualInput: string
  content: string
  modelRawOutput: string | null
  modelName: string | null
  promptSnapshot: string | null
  inputMaterials: string
  modelGeneratedAt: string | null
  status: ReportStatus
  createdAt: string
  updatedAt: string
  archivedAt: string | null
}

export interface SaveDailyReportInput {
  reportDate: string
  manualInput: string
  content: string
  commitIds?: number[]
  uncommitted?: UncommittedSelectionInput[]
  documentSummaryIds?: number[]
}

export interface GenerateDailyInput {
  reportDate: string
  manualInput: string
  commitIds: number[]
  uncommitted?: UncommittedSelectionInput[]
  documentSummaryIds?: number[]
  allowOverwrite: boolean
}

export interface GenerationPreview {
  prompt: string
  materials: string
  model: string
  templateId: number
  templateVersion: number
}

export interface ReportVersion {
  id: number
  reportType: ReportKind
  reportId: number
  content: string
  modelRawOutput: string | null
  createdAt: string
}

export interface DailyReportDetails {
  report: DailyReport
  commits: CommitSnapshot[]
}

export type { OperationResult }

export interface CommandError {
  code: string
  message: string
}
