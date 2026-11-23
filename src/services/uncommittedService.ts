import type {
  UncommittedPolicy,
  UncommittedScanResult,
  UncommittedSelectionInput,
  UncommittedSnapshot,
  UncommittedSnippet,
} from '../types/uncommitted'
import { command } from './command'

export function scanUncommittedChanges(reportDate: string, repositoryId?: number): Promise<UncommittedScanResult> {
  return command('scan_uncommitted_changes', { reportDate, repositoryId })
}

export function getUncommittedSelection(reportDate: string, repositoryId: number): Promise<UncommittedSnapshot | null> {
  return command('get_uncommitted_selection', { reportDate, repositoryId })
}

export function saveUncommittedSelection(input: UncommittedSelectionInput): Promise<UncommittedSnapshot> {
  return command('save_uncommitted_selection', { input })
}

export function getUncommittedSnippet(fileId: number): Promise<UncommittedSnippet> {
  return command('get_uncommitted_snippet', { fileId })
}

export function getUncommittedPolicy(): Promise<UncommittedPolicy> {
  return command('get_uncommitted_policy')
}

export function saveUncommittedPolicy(input: UncommittedPolicy): Promise<UncommittedPolicy> {
  return command('save_uncommitted_policy', { input })
}
