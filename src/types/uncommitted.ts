export type TestStatus = 'untested' | 'pending' | 'passed'

export interface UncommittedFile {
  id: number
  path: string
  changeKind: 'added' | 'modified' | 'deleted' | 'renamed' | 'untracked' | 'conflicted'
  stagedStatus: 'staged' | 'unstaged' | 'untracked' | 'mixed' | 'conflicted'
  addedLines: number
  deletedLines: number
  isBinary: boolean
  isSensitive: boolean
  selected: boolean
  includeInPrompt: boolean
  snippet: string | null
  snippetHash: string | null
  contentHash: string | null
}

export interface UncommittedSnapshot {
  id: number
  repositoryId: number
  repositoryAlias: string
  repositoryPath: string
  reportDate: string
  scannedAt: string
  testStatus: TestStatus
  createdAt: string
  updatedAt: string
  files: UncommittedFile[]
}

export interface UncommittedRepositoryResult {
  repositoryId: number
  repositoryAlias: string
  snapshot: UncommittedSnapshot | null
  error: string | null
}

export interface UncommittedScanResult {
  reportDate: string
  scannedAt: string
  repositories: UncommittedRepositoryResult[]
  totalFiles: number
}

export interface UncommittedSelectionInput {
  reportDate: string
  repositoryId: number
  fileIds: number[]
  snippetFileIds: number[]
  testStatus: TestStatus
}

export interface UncommittedSnippet {
  fileId: number
  path: string
  snippet: string
  snippetHash: string
  sizeBytes: number
}

export interface UncommittedPolicy {
  maxFiles: number
  maxFileKib: number
  maxTotalKib: number
}

export const DEFAULT_UNCOMMITTED_POLICY: UncommittedPolicy = {
  maxFiles: 3,
  maxFileKib: 12,
  maxTotalKib: 24,
}
