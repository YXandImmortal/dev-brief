import type {
  TestStatus,
  UncommittedFile,
  UncommittedPolicy,
  UncommittedRepositoryResult,
  UncommittedSnapshot,
} from '../types/uncommitted'

export const TEST_STATUS_LABELS: Record<TestStatus, string> = {
  untested: '未测试',
  pending: '待测试',
  passed: '已通过（用户确认）',
}

export const CHANGE_KIND_LABELS: Record<UncommittedFile['changeKind'], string> = {
  added: '新增',
  modified: '修改',
  deleted: '删除',
  renamed: '重命名',
  untracked: '未跟踪',
  conflicted: '冲突',
}

export const STAGED_STATUS_LABELS: Record<UncommittedFile['stagedStatus'], string> = {
  staged: '已暂存',
  unstaged: '未暂存',
  untracked: '未跟踪',
  mixed: '部分暂存',
  conflicted: '冲突异常',
}

export function selectionInput(snapshot: UncommittedSnapshot): {
  reportDate: string
  repositoryId: number
  fileIds: number[]
  snippetFileIds: number[]
  testStatus: TestStatus
} {
  return {
    reportDate: snapshot.reportDate,
    repositoryId: snapshot.repositoryId,
    fileIds: snapshot.files.filter((file) => file.selected).map((file) => file.id),
    snippetFileIds: snapshot.files.filter((file) => file.includeInPrompt).map((file) => file.id),
    testStatus: snapshot.testStatus,
  }
}

export function dailyUncommittedSelections(repositories: UncommittedRepositoryResult[]) {
  return repositories.flatMap((item) => item.snapshot ? [selectionInput(item.snapshot)] : [])
}

export function snippetSelectionError(
  repositories: UncommittedRepositoryResult[],
  file: UncommittedFile,
  policy: UncommittedPolicy,
): string | null {
  if (file.isSensitive) return '该文件命中敏感信息排除规则，不能发送代码片段。'
  if (file.isBinary) return '二进制文件只展示变更元数据，不能发送代码片段。'
  if (file.changeKind === 'conflicted') return '冲突异常文件需先解决冲突并重新扫描。'
  if (!file.snippet) return '请先加载并查看代码片段。'
  if (!file.contentHash) return '无法确认文件内容哈希，请重新扫描。'
  const size = new TextEncoder().encode(file.snippet).byteLength
  if (size > policy.maxFileKib * 1024) return `代码片段超过 ${policy.maxFileKib} KiB，不能发送。`
  const snippets = repositories.flatMap((item) => item.snapshot?.files || [])
    .filter((candidate) => candidate.includeInPrompt && candidate.id !== file.id)
  if (snippets.length >= policy.maxFiles) return `最多选择 ${policy.maxFiles} 个代码片段文件。`
  const total = snippets.reduce((sum, candidate) => sum + snippetSize(candidate), size)
  if (total > policy.maxTotalKib * 1024) return `代码片段合计不能超过 ${policy.maxTotalKib} KiB。`
  return null
}

export function snippetSize(file: UncommittedFile): number {
  return file.snippet ? new TextEncoder().encode(file.snippet).byteLength : 0
}

export function snippetTotals(repositories: UncommittedRepositoryResult[]): { files: number; bytes: number } {
  const files = repositories.flatMap((item) => item.snapshot?.files || [])
    .filter((file) => file.includeInPrompt)
  return { files: files.length, bytes: files.reduce((sum, file) => sum + snippetSize(file), 0) }
}

export function validateUncommittedSelection(
  snapshot: UncommittedSnapshot,
  repositories: UncommittedRepositoryResult[],
  policy: UncommittedPolicy,
): string | null {
  const input = selectionInput(snapshot)
  if (new Set(input.fileIds).size !== input.fileIds.length || new Set(input.snippetFileIds).size !== input.snippetFileIds.length) {
    return '未提交文件选择不能重复。'
  }
  if (input.snippetFileIds.some((id) => !input.fileIds.includes(id))) return '代码片段必须属于已勾选的文件。'
  if (input.fileIds.some((id) => !snapshot.files.some((file) => file.id === id))) return '部分文件已变化，请重新扫描。'
  if (snapshot.files.some((file) => file.selected && (file.isSensitive || file.isBinary))) {
    return '敏感文件和二进制文件不能加入发送材料。'
  }
  const updated = repositories.map((item) => item.repositoryId === snapshot.repositoryId
    ? { ...item, snapshot }
    : item)
  for (const file of snapshot.files.filter((candidate) => candidate.includeInPrompt)) {
    const error = snippetSelectionError(updated, file, policy)
    if (error) return error
  }
  return null
}

export function hasSelectedUncommitted(repositories: UncommittedRepositoryResult[]): boolean {
  return repositories.some((item) => item.snapshot?.files.some((file) => file.selected))
}
