import { open, save } from '@tauri-apps/plugin-dialog'
import { writeText } from '@tauri-apps/plugin-clipboard-manager'
import { command, isStylePreview, requireDesktopBackend, withPreviewOsFallback } from './command'
import type { OperationResult } from '../types/settings'
import { toLocalDateKey } from '../domain/date'

export async function copyText(content: string): Promise<void> {
  if (isStylePreview()) {
    await withPreviewOsFallback((module) => module.copyPreviewText(content))
    return
  }
  requireDesktopBackend()
  try {
    await writeText(content)
  } catch {
    const error = {
      code: 'clipboard_unavailable',
      message: '无法访问 Windows 剪贴板，可能正被其他程序占用，请稍后重试。',
    }
    throw error
  }
}

export async function exportText(
  content: string,
  suggestedName: string,
  format: 'txt' | 'md',
): Promise<OperationResult | null> {
  if (isStylePreview()) {
    return withPreviewOsFallback((module) => module.exportPreviewText(content, suggestedName, format))
  }
  requireDesktopBackend()
  const path = await save({
    defaultPath: `${suggestedName}.${format}`,
    filters: [{ name: format === 'md' ? 'Markdown' : 'UTF-8 文本', extensions: [format] }],
  })
  if (!path) return null
  return command<OperationResult>('export_text', { content, path, format })
}

export async function backupDatabase(): Promise<OperationResult | null> {
  if (isStylePreview()) {
    return withPreviewOsFallback((module) => module.previewBackupResult())
  }
  requireDesktopBackend()
  const path = await save({
    defaultPath: `DevBrief-backup-${toLocalDateKey(new Date())}.db`,
    filters: [{ name: 'DevBrief SQLite 备份', extensions: ['db'] }],
  })
  if (!path) return null
  return command<OperationResult>('backup_database', { path })
}

export async function chooseDatabaseBackup(): Promise<string | null> {
  if (isStylePreview()) return withPreviewOsFallback((module) => module.choosePreviewBackup())
  requireDesktopBackend()
  const path = await open({
    title: '选择 DevBrief 数据库备份',
    multiple: false,
    directory: false,
    filters: [{ name: 'DevBrief SQLite 备份', extensions: ['db'] }],
  })
  return path && !Array.isArray(path) ? path : null
}

export function restoreDatabase(path: string): Promise<OperationResult> {
  return command<OperationResult>('restore_database', { path })
}
