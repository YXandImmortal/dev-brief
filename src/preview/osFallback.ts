import type { OperationResult } from '../types/settings'
import { downloadText } from './download'

export function selectPreviewDirectory(): string {
  return 'D:/Preview/虚构项目'
}

export function choosePreviewBackup(): string {
  return 'D:/Preview/DevBrief-虚构备份.db'
}

export async function copyPreviewText(content: string): Promise<void> {
  await navigator.clipboard.writeText(content)
}

export function exportPreviewText(
  content: string,
  suggestedName: string,
  format: 'txt' | 'md',
): OperationResult {
  downloadText(content, `${suggestedName}.${format}`, format)
  return { success: true, message: '已通过浏览器下载生成预览文件。', path: null }
}

export function previewBackupResult(): OperationResult {
  return { success: true, message: '样式预览：数据库备份请在桌面端验证。', path: null }
}
