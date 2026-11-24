import { describe, expect, it } from 'vitest'
import { mondayOfWeek, toLocalDateKey } from '../domain/date'
import type { DiagnosticLogOverview } from '../types/log'
import { selectionInput } from '../domain/uncommitted'
import type { UncommittedSelectionInput, UncommittedSnapshot } from '../types/uncommitted'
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

  it('only includes explicitly selected uncommitted snippets and preserves their selection', async () => {
    const reportDate = toLocalDateKey(new Date())
    const snapshot = await executePreviewCommand<UncommittedSnapshot>('get_uncommitted_selection', { reportDate, repositoryId: 1 })
    const selection = selectionInput(snapshot)
    const input: GenerateDailyInput = {
      reportDate,
      manualInput: '验证未提交工作',
      commitIds: [],
      uncommitted: [selection],
      allowOverwrite: false,
    }
    const metadataOnly = await executePreviewCommand<{ prompt: string; materials: string }>('preview_daily_generation', { input })
    expect(metadataOnly.prompt).toContain('src/report/progress.ts')
    expect(metadataOnly.prompt).toContain('未测试')
    expect(metadataOnly.prompt).not.toContain('const progress')
    expect(metadataOnly.materials).not.toContain('.env')
    const snippet = await executePreviewCommand<{ snippet: string }>('get_uncommitted_snippet', { fileId: 201 })
    expect(snippet.snippet).toContain('const progress')
    await executePreviewCommand('save_uncommitted_selection', {
      input: { ...selection, snippetFileIds: [201], testStatus: 'pending' } satisfies UncommittedSelectionInput,
    })
    const saved = await executePreviewCommand<UncommittedSnapshot>('get_uncommitted_selection', { reportDate, repositoryId: 1 })
    expect(saved.testStatus).toBe('pending')
    input.uncommitted = [selectionInput(saved)]
    const withSnippet = await executePreviewCommand<{ prompt: string }>('preview_daily_generation', { input })
    expect(withSnippet.prompt).toContain('const progress')
    expect(withSnippet.prompt).not.toContain('taskStatus')
    expect(withSnippet.prompt).not.toContain('虚构的大文件片段。')
    await expect(executePreviewCommand('get_uncommitted_snippet', { fileId: 203 })).rejects.toMatchObject({ code: 'sensitive_content' })
    await expect(executePreviewCommand('get_uncommitted_snippet', { fileId: 205 })).rejects.toMatchObject({ code: 'snippet_too_large' })
  })

  it('shows sanitized diagnostic logs and supports clearing them', async () => {
    const overview = await executePreviewCommand<DiagnosticLogOverview>('list_diagnostic_logs', { limit: 50 })
    expect(overview.entries.length).toBeGreaterThan(0)
    expect(overview.entries[0].details?.finishReason).toBe('stop')
    expect(JSON.stringify(overview)).not.toContain('sk-')
    await executePreviewCommand('clear_diagnostic_logs')
    const cleared = await executePreviewCommand<DiagnosticLogOverview>('list_diagnostic_logs', { limit: 50 })
    expect(cleared.entries).toHaveLength(1)
    expect(cleared.entries[0].event).toBe('logs.cleared')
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
