import { describe, expect, it } from 'vitest'
import { executePreviewCommand } from './previewService'
import { toLocalDateKey } from '../domain/date'
import { selectionInput } from '../domain/uncommitted'
import type { DocumentItem, DocumentSource } from '../types/document'
import type { GenerateDailyInput, GenerationPreview } from '../types/report'
import type { UncommittedSnapshot } from '../types/uncommitted'

describe('document preview workflow', () => {
  it('generates, edits and confirms summaries without sending raw text to daily reports', async () => {
    const reportDate = toLocalDateKey(new Date())
    const initial = await executePreviewCommand<DocumentItem[]>('list_documents')
    expect(initial).toHaveLength(1)
    const documentId = initial[0].id
    const sourcePreview = await executePreviewCommand<GenerationPreview>('preview_document_summary', { documentId })
    expect(sourcePreview.prompt).toContain('仅存在于原文的标记')

    const generated = await executePreviewCommand<DocumentItem>('generate_document_summary', {
      documentId,
      allowOverwrite: true,
    })
    expect(generated.summary?.status).toBe('draft')
    expect(generated.summary?.isSelected).toBe(false)
    const summaryId = generated.summary!.id
    const edited = await executePreviewCommand<DocumentItem>('save_document_summary', {
      input: { summaryId, summaryText: '文档摘要：整理虚构接口与待复核事项' },
    })
    expect(edited.summary?.status).toBe('draft')
    await executePreviewCommand<DocumentItem>('confirm_document_summary', {
      input: { summaryId, selected: true },
    })

    const snapshot = await executePreviewCommand<UncommittedSnapshot>('get_uncommitted_selection', {
      reportDate,
      repositoryId: 1,
    })
    const input: GenerateDailyInput = {
      reportDate,
      manualInput: '核对文档与代码材料',
      commitIds: [101],
      uncommitted: [selectionInput(snapshot)],
      documentSummaryIds: [summaryId],
      allowOverwrite: false,
    }
    const preview = await executePreviewCommand<GenerationPreview>('preview_daily_generation', { input })
    expect(preview.prompt).toContain('完善日报提交筛选')
    expect(preview.prompt).toContain('src/report/progress.ts')
    expect(preview.prompt).toContain('整理虚构接口与待复核事项')
    expect(preview.prompt).not.toContain('仅存在于原文的标记')
    expect(preview.materials).toContain('documentSummaries')

    await executePreviewCommand('save_daily_report', {
      input: { ...input, content: '三类事实日报' },
    })
    const linked = await executePreviewCommand<DocumentSource[]>('list_daily_documents', { reportDate })
    expect(linked.map((item) => item.summaryId)).toEqual([summaryId])
    const regenerated = await executePreviewCommand<DocumentItem>('generate_document_summary', {
      documentId,
      allowOverwrite: true,
    })
    expect(regenerated.summary?.id).not.toBe(summaryId)
    const historical = await executePreviewCommand<DocumentSource[]>('list_daily_documents', { reportDate })
    expect(historical[0].summaryId).toBe(summaryId)
    expect(historical[0].isCurrent).toBe(false)

    await executePreviewCommand('remove_document', { documentId })
    expect(await executePreviewCommand<DocumentItem[]>('list_documents')).toHaveLength(0)
    expect(await executePreviewCommand<DocumentSource[]>('list_daily_documents', { reportDate })).toHaveLength(1)
  })
})
