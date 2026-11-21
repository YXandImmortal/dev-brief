export interface CommitSnapshot {
  id: number
  repositoryId: number
  repositoryAlias: string
  repositoryPath: string
  commitHash: string
  shortHash: string
  authorName: string
  authorEmail: string
  committerName: string
  committerEmail: string
  committedAt: string
  reportDate: string
  subject: string
  body: string
  isMerge: boolean
  branches: string[]
  selected: boolean
}

export interface RepositoryScanResult {
  repositoryId: number
  repositoryAlias: string
  commits: CommitSnapshot[]
  error: string | null
}

export interface ScanResult {
  reportDate: string
  scannedAt: string
  repositories: RepositoryScanResult[]
  totalCount: number
}
