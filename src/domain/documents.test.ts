import { describe, expect, it } from 'vitest'
import { documentsForReport, replaceDocument, selectedDocumentSummaryIds } from './documents'
import type { DocumentItem, DocumentSource } from '../types/document'

function document(id: number, summaryId: number): DocumentItem {
  return {
    id,
    path: `D:/Preview/document-${id}.md`,
    fileName: `document-${id}.md`,
    extension: 'md',
    workStatus: 'editing',
    note: '',
    removed: false,
    createdAt: '2026-11-21T00:00:00Z',
    updatedAt: '2026-11-21T00:00:00Z',
    snapshot: null,
    summary: {
      id: summaryId,
      documentId: id,
      snapshotId: id * 10,
      version: 1,
      summaryText: '虚构摘要',
      modelRawOutput: null,
      modelName: null,
      promptSnapshot: null,
      inputMaterials: '{}',
      modelGeneratedAt: null,
      workStatus: 'editing',
      note: '',
      status: 'confirmed',
      isCurrent: true,
      isSelected: true,
      createdAt: '2026-11-21T00:00:00Z',
      updatedAt: '2026-11-21T00:00:00Z',
    },
    dailyReportIds: [],
  }
}

function source(summaryId: number, isCurrent = true): DocumentSource {
  return {
    summaryId,
    documentId: 1,
    snapshotId: 10,
    summaryVersion: 1,
    fileName: 'document-1.md',
    workStatus: 'editing',
    note: '',
    summaryText: '虚构摘要',
    contentHash: 'hash',
    parserName: 'markdown-text',
    parserVersion: '1',
    isCurrent,
  }
}

describe('document selections', () => {
  it('only includes confirmed current selections', () => {
    const items = [document(1, 101), document(2, 102)]
    items[1].summary!.status = 'draft'
    expect(selectedDocumentSummaryIds(items)).toEqual([101])
  })

  it('restores only current sources for the selected report date', () => {
    const items = [document(1, 101), document(2, 102)]
    const restored = documentsForReport(items, [source(102), source(103, false)])
    expect(restored[0].summary?.isSelected).toBe(false)
    expect(restored[1].summary?.isSelected).toBe(true)
  })

  it('replaces by id and removes softly deleted documents from the picker', () => {
    const items = [document(1, 101)]
    const replacement = { ...document(1, 103), removed: true }
    expect(replaceDocument(items, replacement)).toEqual([])
  })
})
