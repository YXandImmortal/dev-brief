import { open } from '@tauri-apps/plugin-dialog'
import { command, isStylePreview, requireDesktopBackend } from './command'
import type { GenerationPreview } from '../types/report'
import type {
  ConfirmDocumentSummaryInput,
  DocumentDetail,
  DocumentImportResult,
  DocumentItem,
  DocumentPolicy,
  DocumentTextEncoding,
  SaveDocumentSummaryInput,
  UpdateDocumentStatusInput,
} from '../types/document'

export async function selectDocuments(): Promise<string[]> {
  if (isStylePreview()) return ['D:/Preview/虚构接口说明.md']
  requireDesktopBackend()
  const paths = await open({
    title: '选择要解析的工作文档',
    multiple: true,
    directory: false,
    filters: [{ name: '支持的工作文档', extensions: ['docx', 'md', 'txt'] }],
  })
  return Array.isArray(paths) ? paths : paths ? [paths] : []
}

export function importDocuments(
  paths: string[],
  textEncoding: DocumentTextEncoding,
): Promise<DocumentImportResult> {
  return command('import_documents', { paths, textEncoding })
}

export function listDocuments(): Promise<DocumentItem[]> {
  return command('list_documents')
}

export function getDocument(documentId: number): Promise<DocumentDetail> {
  return command('get_document', { documentId })
}

export function removeDocument(documentId: number): Promise<DocumentItem> {
  return command('remove_document', { documentId })
}

export function updateDocumentStatus(input: UpdateDocumentStatusInput): Promise<DocumentItem> {
  return command('update_document_status', { input })
}

export function previewDocumentSummary(documentId: number): Promise<GenerationPreview> {
  return command('preview_document_summary', { documentId })
}

export function generateDocumentSummary(
  documentId: number,
  allowOverwrite: boolean,
): Promise<DocumentItem> {
  return command('generate_document_summary', { documentId, allowOverwrite })
}

export function saveDocumentSummary(input: SaveDocumentSummaryInput): Promise<DocumentItem> {
  return command('save_document_summary', { input })
}

export function confirmDocumentSummary(input: ConfirmDocumentSummaryInput): Promise<DocumentItem> {
  return command('confirm_document_summary', { input })
}

export function getDocumentPolicy(): Promise<DocumentPolicy> {
  return command('get_document_policy')
}

export function saveDocumentPolicy(input: DocumentPolicy): Promise<DocumentPolicy> {
  return command('save_document_policy', { input })
}
