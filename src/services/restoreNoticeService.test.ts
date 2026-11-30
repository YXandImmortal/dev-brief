import { afterEach, describe, expect, it, vi } from 'vitest'
import { consumeRestoreNotice, formatRestoreNotice, saveRestoreNotice } from './restoreNoticeService'

const values = new Map<string, string>()
const storage = {
  getItem: (key: string) => values.get(key) ?? null,
  setItem: (key: string, value: string) => values.set(key, value),
  removeItem: (key: string) => values.delete(key),
}

afterEach(() => {
  values.clear()
  vi.unstubAllGlobals()
})

describe('restore notice service', () => {
  it('formats the restore result and backup path', () => {
    expect(formatRestoreNotice({
      success: true,
      message: '数据库恢复完成。',
      path: 'D:\\backups\\before-restore.db',
    })).toBe('数据库恢复完成。 安全备份：D:\\backups\\before-restore.db。')
  })

  it('consumes a saved notice only once', () => {
    vi.stubGlobal('sessionStorage', storage)
    const result = { success: true, message: '数据库恢复完成。', path: 'D:\\backups\\before-restore.db' }
    expect(saveRestoreNotice(result)).toBe(true)
    expect(consumeRestoreNotice()).toBe(formatRestoreNotice(result))
    expect(consumeRestoreNotice()).toBeNull()
  })

  it('does not fail when storage is unavailable', () => {
    vi.stubGlobal('sessionStorage', {
      getItem: () => { throw new Error('unavailable') },
      setItem: () => { throw new Error('unavailable') },
      removeItem: () => { throw new Error('unavailable') },
    })
    expect(saveRestoreNotice({ success: true, message: '数据库恢复完成。', path: null })).toBe(false)
    expect(consumeRestoreNotice()).toBeNull()
  })
})
