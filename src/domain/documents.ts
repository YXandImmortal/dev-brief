import type { DocumentItem, DocumentSource } from '../types/document'

export function selectedDocumentSummaryIds(documents: DocumentItem[]): number[] {
  return documents.flatMap((document) => {
    const summary = document.summary
    return summary?.isSelected && summary.status === 'confirmed' && summary.isCurrent
      ? [summary.id]
      : []
  })
}

export function documentsForReport(
  documents: DocumentItem[],
  sources: DocumentSource[],
): DocumentItem[] {
  const currentIds = new Set(
    sources.filter((source) => source.isCurrent).map((source) => source.summaryId),
  )
  return documents.map((document) => ({
    ...document,
    summary: document.summary
      ? { ...document.summary, isSelected: currentIds.has(document.summary.id) }
      : null,
  }))
}

export function replaceDocument(
  documents: DocumentItem[],
  replacement: DocumentItem,
): DocumentItem[] {
  const exists = documents.some((document) => document.id === replacement.id)
  const next = exists
    ? documents.map((document) => document.id === replacement.id ? replacement : document)
    : [...documents, replacement]
  return next.filter((document) => !document.removed)
}
