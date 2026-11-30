import type { OperationResult } from '../types/settings'

const RESTORE_NOTICE_KEY = 'devbrief.database-restored'

export function formatRestoreNotice(result: OperationResult): string {
  return `${result.message} 安全备份：${result.path || '未记录'}。`
}

export function saveRestoreNotice(result: OperationResult): boolean {
  try {
    sessionStorage.setItem(RESTORE_NOTICE_KEY, formatRestoreNotice(result))
    return true
  } catch {
    return false
  }
}

export function consumeRestoreNotice(): string | null {
  try {
    const message = sessionStorage.getItem(RESTORE_NOTICE_KEY)
    sessionStorage.removeItem(RESTORE_NOTICE_KEY)
    return message
  } catch {
    return null
  }
}
