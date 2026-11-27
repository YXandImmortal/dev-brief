export type DocumentWorkStatus = 'editing' | 'review' | 'completed'
export type DocumentTextEncoding = 'utf-8' | 'gb18030'

export interface DocumentPolicy {
  maxDocuments: number
  maxFileKib: number
  maxDocumentChars: number
  maxTotalChars: number
  sensitivePatterns: string[]
}

export const DEFAULT_DOCUMENT_POLICY: DocumentPolicy = {
  maxDocuments: 10,
  maxFileKib: 2048,
  maxDocumentChars: 50_000,
  maxTotalChars: 100_000,
  sensitivePatterns: [],
}

export interface DocumentSummary {
  id: number
  documentId: number
  snapshotId: number
  version: number
  summaryText: string
  modelRawOutput: string | null
  modelName: string | null
  promptSnapshot: string | null
  inputMaterials: string
  modelGeneratedAt: string | null
  workStatus: DocumentWorkStatus
  note: string
  status: 'draft' | 'confirmed'
  isCurrent: boolean
  isSelected: boolean
  createdAt: string
  updatedAt: string
}

export interface DocumentSnapshot {
  id: number
  documentId: number
  contentHash: string
  extractedText: string | null
  charCount: number
  sizeBytes: number
  parserName: string
  parserVersion: string
  parseStatus: 'parsed' | 'failed'
  parseError: string | null
  scannedAt: string
  isCurrent: boolean
}

export interface DocumentItem {
  id: number
  path: string
  fileName: string
  extension: 'docx' | 'md' | 'txt'
  workStatus: DocumentWorkStatus
  note: string
  removed: boolean
  createdAt: string
  updatedAt: string
  snapshot: DocumentSnapshot | null
  summary: DocumentSummary | null
  dailyReportIds: number[]
}

export interface DocumentDetail {
  document: DocumentItem
  snapshots: DocumentSnapshot[]
  summaries: DocumentSummary[]
}

export interface DocumentImportItem {
  path: string
  fileName: string
  document: DocumentItem | null
  error: string | null
}

export interface DocumentImportResult {
  items: DocumentImportItem[]
  importedCount: number
  failedCount: number
}

export interface UpdateDocumentStatusInput {
  documentId: number
  workStatus: DocumentWorkStatus
  note: string
}

export interface SaveDocumentSummaryInput {
  summaryId: number
  summaryText: string
}

export interface ConfirmDocumentSummaryInput {
  summaryId: number
  selected: boolean
}

export interface DocumentSource {
  summaryId: number
  documentId: number
  snapshotId: number
  summaryVersion: number
  fileName: string
  workStatus: DocumentWorkStatus
  note: string
  summaryText: string
  contentHash: string
  parserName: string
  parserVersion: string
  isCurrent: boolean
}

export const DOCUMENT_WORK_STATUS_LABELS: Record<DocumentWorkStatus, string> = {
  editing: '编写中',
  review: '待审核',
  completed: '已完成',
}
