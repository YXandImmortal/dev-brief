import { describe, expect, it } from 'vitest'
import { toLocalDateKey } from '../domain/date'
import type { GenerateDailyInput } from '../types/report'
import { executePreviewCommand } from './previewService'

describe('preview command adapter', () => {
  it('builds previews only from selected commit metadata', async () => {
    const input: GenerateDailyInput = {
      reportDate: toLocalDateKey(new Date()),
      manualInput: '预览手工事实',
      commitIds: [],
      allowOverwrite: false,
    }
    const preview = await executePreviewCommand<{ prompt: string }>('preview_daily_generation', { input })
    expect(preview.prompt).toContain('未选择 Git 提交')
    expect(preview.prompt).toContain('预览手工事实')
    expect(preview.prompt).not.toContain('完善日报提交筛选')
  })

  it('supports in-memory report editing and archived weekly coverage', async () => {
    const reportDate = toLocalDateKey(new Date())
    await executePreviewCommand('save_daily_report', {
      input: { reportDate, manualInput: '手工输入', content: '预览日报', commitIds: [] },
    })
    await executePreviewCommand('archive_daily_report', { reportDate })
    const report = await executePreviewCommand<{ status: string }>('get_daily_report', { reportDate })
    expect(report.status).toBe('archived')
  })
})
