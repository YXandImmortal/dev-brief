import { describe, expect, it } from 'vitest'
import { createPreviewState } from '../preview/fixtures'
import type { UncommittedRepositoryResult } from '../types/uncommitted'
import { selectionInput, snippetSelectionError, snippetTotals, validateUncommittedSelection } from './uncommitted'

function fixture() {
  const state = createPreviewState('default')
  const snapshot = state.uncommittedSnapshots[0]
  const repositories: UncommittedRepositoryResult[] = [{ repositoryId: 1, repositoryAlias: 'DevBrief', snapshot, error: null }]
  return { snapshot, repositories, policy: state.uncommittedPolicy }
}

describe('uncommitted selection rules', () => {
  it('defaults to untested metadata without sending source snippets', () => {
    const { snapshot } = fixture()
    const selection = selectionInput(snapshot)
    expect(snapshot.testStatus).toBe('untested')
    expect(selection.fileIds).toContain(201)
    expect(selection.snippetFileIds).toHaveLength(0)
    expect(snapshot.files.every((file) => !file.includeInPrompt)).toBe(true)
  })

  it('requires a loaded snippet and enforces sensitive and size exclusions', () => {
    const { snapshot, repositories, policy } = fixture()
    const file = snapshot.files.find((candidate) => candidate.id === 201)!
    expect(snippetSelectionError(repositories, file, policy)).toContain('请先加载')
    file.snippet = "+const progress = 'pending';"
    expect(snippetSelectionError(repositories, file, policy)).toBeNull()
    expect(validateUncommittedSelection(snapshot, repositories, policy)).toBeNull()
    snapshot.files.find((candidate) => candidate.id === 203)!.selected = true
    expect(validateUncommittedSelection(snapshot, repositories, policy)).toContain('敏感文件')
    snapshot.files.find((candidate) => candidate.id === 203)!.selected = false
    snapshot.files.find((candidate) => candidate.id === 205)!.includeInPrompt = true
    expect(validateUncommittedSelection(snapshot, repositories, policy)).toContain('超过 12 KiB')
  })

  it('enforces the configured file count and totals only for selected snippets', () => {
    const { snapshot, repositories, policy } = fixture()
    snapshot.files = Array.from({ length: 4 }, (_, index) => ({
      ...snapshot.files[0],
      id: 300 + index,
      path: `src/example-${index}.ts`,
      snippet: '+const example = true;',
      includeInPrompt: true,
    }))
    expect(validateUncommittedSelection(snapshot, repositories, policy)).toContain('最多选择 3 个')
    snapshot.files[3].includeInPrompt = false
    expect(validateUncommittedSelection(snapshot, repositories, policy)).toBeNull()
    expect(snippetTotals(repositories).files).toBe(3)
    snapshot.files.forEach((file) => { file.snippet = 'x'.repeat(9000) })
    expect(validateUncommittedSelection(snapshot, repositories, policy)).toContain('合计不能超过 24 KiB')
  })
})
