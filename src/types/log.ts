export interface DiagnosticLogEntry {
  timestamp: string
  level: 'info' | 'warn' | 'error' | string
  event: string
  message: string
  details: Record<string, unknown> | null
}

export interface DiagnosticLogOverview {
  path: string
  entries: DiagnosticLogEntry[]
}
