import { describe, expect, it, vi } from 'vitest'
import { selectionInput } from '../domain/uncommitted'
import { toLocalDateKey } from '../domain/date'
import type { DailyReport, GenerateDailyInput } from '../types/report'
import type { UncommittedScanResult, UncommittedSnapshot } from '../types/uncommitted'
import { executePreviewCommand } from './previewService'

vi.mock('./mode', () => ({ getPreviewScenario: () => 'error' }))

describe('preview failure recovery', () => {
  it('keeps the report and uncommitted selection after generation failure', async () => {
    const reportDate = toLocalDateKey(new Date())
    const before = await executePreviewCommand<DailyReport>('get_daily_report', { reportDate })
    const snapshot = await executePreviewCommand<UncommittedSnapshot>('get_uncommitted_selection', { reportDate, repositoryId: 1 })
    const input: GenerateDailyInput = {
      reportDate,
      manualInput: '失败时也不能丢失选择',
      commitIds: [],
      uncommitted: [selectionInput(snapshot)],
      allowOverwrite: true,
    }
    await expect(executePreviewCommand('generate_daily_report', { input })).rejects.toMatchObject({ code: 'api_error' })
    const after = await executePreviewCommand<DailyReport>('get_daily_report', { reportDate })
    expect(after.content).toBe(before.content)
    expect(after.manualInput).toBe(before.manualInput)
    const restored = await executePreviewCommand<UncommittedSnapshot>('get_uncommitted_selection', { reportDate, repositoryId: 1 })
    expect(restored.files.map((file) => file.selected)).toEqual(snapshot.files.map((file) => file.selected))
    const scanned = await executePreviewCommand<UncommittedScanResult>('scan_uncommitted_changes', { reportDate })
    expect(scanned.repositories[0].error).toContain('模拟仓库不可访问')
  })
})
