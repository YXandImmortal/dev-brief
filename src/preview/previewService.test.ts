import { describe, expect, it } from 'vitest'
import { mondayOfWeek, toLocalDateKey } from '../domain/date'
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

  it('links overtime status with weekly coverage and cancellation', async () => {
    const date = toLocalDateKey(new Date())
    const before = await executePreviewCommand<{ isWorkday: boolean }>('get_workday_status', { date })
    const overtime = await executePreviewCommand<{ id: number }>('upsert_workday_override', {
      input: { date, kind: 'overtime', reason: '预览加班' },
    })
    const status = await executePreviewCommand<{ isWorkday: boolean; label: string }>('get_workday_status', { date })
    expect(status.isWorkday).toBe(true)
    expect(status.label).toBe('临时加班')
    const coverage = await executePreviewCommand<Array<{ overrideKind: string | null }>>('get_weekly_coverage', {
      weekStart: mondayOfWeek(date),
    })
    expect(coverage.some((day) => day.overrideKind === 'overtime')).toBe(true)
    await executePreviewCommand('delete_workday_override', { id: overtime.id })
    const restored = await executePreviewCommand<{ isWorkday: boolean }>('get_workday_status', { date })
    expect(restored.isWorkday).toBe(before.isWorkday)
  })
})
