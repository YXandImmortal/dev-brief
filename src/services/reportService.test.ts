import { describe, expect, it } from 'vitest'
import { getErrorMessage, getTodayDailyReport } from './reportService'

describe('getErrorMessage', () => {
  it('keeps readable backend errors', () => {
    expect(getErrorMessage({ code: 'invalid_input', message: '日报内容不能为空。' })).toBe(
      '日报内容不能为空。',
    )
  })

  it('handles string and unknown errors', () => {
    expect(getErrorMessage('数据库不可用。')).toBe('数据库不可用。')
    expect(getErrorMessage(null)).toBe('操作失败，请稍后重试。')
  })
})

describe('desktop backend guard', () => {
  it('explains that browser previews cannot use local persistence', async () => {
    await expect(getTodayDailyReport()).rejects.toMatchObject({
      code: 'desktop_required',
      message: '当前为浏览器预览，请通过 pnpm tauri dev 启动桌面应用后使用本地功能。',
    })
  })
})
