import { save } from '@tauri-apps/plugin-dialog'
import { toLocalDateKey } from '../domain/date'
import type { DiagnosticLogOverview } from '../types/log'
import type { OperationResult } from '../types/settings'
import { command, isStylePreview, requireDesktopBackend, withPreviewOsFallback } from './command'

export function getDiagnosticLogs(limit = 50): Promise<DiagnosticLogOverview> {
  return command('list_diagnostic_logs', { limit })
}

export function clearDiagnosticLogs(): Promise<OperationResult> {
  return command('clear_diagnostic_logs')
}

export async function exportDiagnosticLogs(): Promise<OperationResult | null> {
  const overview = await getDiagnosticLogs(200)
  if (!overview.entries.length) {
    const error = { code: 'empty_logs', message: '当前没有可导出的诊断日志。' }
    throw error
  }
  if (isStylePreview()) {
    const content = [...overview.entries].reverse().map((entry) => JSON.stringify(entry)).join('\n')
    return withPreviewOsFallback((module) => module.exportPreviewText(
      content,
      `DevBrief-diagnostics-${toLocalDateKey(new Date())}`,
      'txt',
    ))
  }
  requireDesktopBackend()
  const path = await save({
    defaultPath: `DevBrief-diagnostics-${toLocalDateKey(new Date())}.txt`,
    filters: [{ name: '诊断日志', extensions: ['txt', 'jsonl'] }],
  })
  if (!path) return null
  return command('export_diagnostic_logs', { path })
}
