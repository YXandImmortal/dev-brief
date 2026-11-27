import { addDays, parseLocalDate, toLocalDateKey } from '../domain/date'
import { TEST_STATUS_LABELS, validateUncommittedSelection } from '../domain/uncommitted'
import type { UncommittedPolicy, UncommittedRepositoryResult, UncommittedSelectionInput } from '../types/uncommitted'
import type { CommandError, DailyReport, GenerateDailyInput, GenerationPreview, SaveDailyReportInput } from '../types/report'
import type {
  AuthorIdentityInput,
  GitSettingsInput,
  ModelSettingsInput,
  OperationResult,
  PromptTemplateInput,
  ReminderRuleInput,
  RepositoryInput,
  WorkdayOverrideInput,
} from '../types/settings'
import type { GenerateWeeklyInput, SaveWeeklyReportInput, WeeklyCoverageDay, WeeklyReport } from '../types/weekly'
import { createPreviewState } from './fixtures'
import type { DocumentItem, DocumentPolicy, DocumentSource, DocumentSummary, SaveDocumentSummaryInput, UpdateDocumentStatusInput } from '../types/document'
import { getPreviewScenario } from './mode'

const state = createPreviewState(getPreviewScenario())

function clone<T>(value: T): T {
  return structuredClone(value)
}

function fail(code: string, message: string): never {
  const error: CommandError = { code, message }
  throw error
}

function result(message: string): OperationResult {
  return { success: true, message, path: null }
}

function nextId(items: Array<{ id: number }>): number {
  return Math.max(0, ...items.map((item) => item.id)) + 1
}

function input<T>(args?: Record<string, unknown>): T {
  return args?.input as T
}

function daily(reportDate: string): DailyReport {
  let report = state.dailyReports.find((item) => item.reportDate === reportDate)
  if (!report) {
    report = {
      id: nextId(state.dailyReports),
      reportDate,
      manualInput: '',
      content: '',
      modelRawOutput: null,
      modelName: null,
      promptSnapshot: null,
      inputMaterials: '{}',
      modelGeneratedAt: null,
      status: 'draft',
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString(),
      archivedAt: null,
    }
    state.dailyReports.push(report)
  }
  return report
}

function weekly(kind: 'company' | 'school', weekStart: string): WeeklyReport {
  let report = state.weeklyReports.find((item) => item.kind === kind && item.weekStart === weekStart)
  if (!report) {
    report = {
      id: nextId(state.weeklyReports),
      kind,
      weekStart,
      weekEnd: addDays(weekStart, 6),
      manualInput: '',
      nextWeekPlan: '',
      content: '',
      modelRawOutput: null,
      modelName: null,
      promptSnapshot: null,
      inputMaterials: '{}',
      modelGeneratedAt: null,
      status: 'draft',
      sourceSignature: '',
      stale: false,
      selectionConfigured: false,
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString(),
      archivedAt: null,
    }
    state.weeklyReports.push(report)
  }
  return report
}

function selectedCommits(reportDate: string) {
  const ids = state.dailyCommitLinks[reportDate] || []
  return state.commits.filter((commit) => ids.includes(commit.id))
}

function workdayStatus(date: string) {
  const weekday = parseLocalDate(date).getDay() || 7
  const baseWorkday = state.workdaySettings.weekdays.includes(weekday)
  const overrides = state.workdaySettings.overrides.filter((item) => item.date === date)
  const overtime = overrides.find((item) => item.kind === 'overtime')
  const holiday = overrides.find((item) => item.kind === 'holiday')
  if (overtime) {
    return { date, weekday, baseWorkday, isWorkday: true, overrideKind: 'overtime' as const, overrideId: overtime.id, reason: overtime.reason, label: '临时加班' }
  }
  if (holiday) {
    return { date, weekday, baseWorkday, isWorkday: false, overrideKind: 'holiday' as const, overrideId: holiday.id, reason: holiday.reason, label: '节假日/调休' }
  }
  return { date, weekday, baseWorkday, isWorkday: baseWorkday, overrideKind: null, overrideId: null, reason: '', label: baseWorkday ? '工作日' : '休息日' }
}

function weeklyCoverage(weekStart: string, selectedDates?: string[]): WeeklyCoverageDay[] {
  return Array.from({ length: 7 }, (_, index) => {
    const date = addDays(weekStart, index)
    const report = state.dailyReports.find((item) => item.reportDate === date)
    const archived = report?.status === 'archived'
    const selected = archived && (!selectedDates || selectedDates.includes(date))
    const workday = workdayStatus(date)
    return {
      date,
      dailyReportId: report?.id || null,
      status: archived ? 'archived' : report ? 'draft' : 'missing',
      selected,
      excluded: !!report && !selected,
      isWorkday: workday.isWorkday,
      overrideKind: workday.overrideKind,
    }
  })
}

function uncommittedResults(reportDate: string): UncommittedRepositoryResult[] {
  return state.repositories.filter((repository) => repository.enabled).map((repository) => ({
    repositoryId: repository.id,
    repositoryAlias: repository.alias,
    snapshot: state.uncommittedSnapshots.find((snapshot) => snapshot.reportDate === reportDate && snapshot.repositoryId === repository.id) || null,
    error: null,
  }))
}

function selectedUncommitted(input: Pick<GenerateDailyInput, 'reportDate' | 'uncommitted'>) {
  return (input.uncommitted || []).map((selection) => {
    const snapshot = state.uncommittedSnapshots.find((item) => item.reportDate === input.reportDate && item.repositoryId === selection.repositoryId)
    if (!snapshot || snapshot.testStatus !== selection.testStatus) fail('invalid_input', '未提交修改或测试状态尚未保存，请先保存选择。')
    const error = validateUncommittedSelection(snapshot, uncommittedResults(input.reportDate), state.uncommittedPolicy)
    if (error) fail('invalid_input', error)
    const fileIds = snapshot.files.filter((file) => file.selected).map((file) => file.id)
    const snippetIds = snapshot.files.filter((file) => file.includeInPrompt).map((file) => file.id)
    if (JSON.stringify(fileIds) !== JSON.stringify(selection.fileIds) || JSON.stringify(snippetIds) !== JSON.stringify(selection.snippetFileIds)) {
      fail('invalid_input', '未提交文件选择已变化，请先保存选择。')
    }
    return {
      repository: snapshot.repositoryAlias,
      workInProgress: true,
      testStatus: snapshot.testStatus,
      files: snapshot.files.filter((file) => file.selected).map((file) => ({
        ...clone(file),
        snippet: file.includeInPrompt ? file.snippet : null,
      })),
    }
  }).filter((repository) => repository.files.length)
}

function documentSource(summary: DocumentSummary): DocumentSource {
  const document = state.documents.find((item) => item.id === summary.documentId)
  const snapshot = state.documentSnapshots.find((item) => item.id === summary.snapshotId)
  if (!document || !snapshot) fail('not_found', '预览文档来源不存在。')
  return {
    summaryId: summary.id,
    documentId: summary.documentId,
    snapshotId: summary.snapshotId,
    summaryVersion: summary.version,
    fileName: document.fileName,
    workStatus: summary.workStatus,
    note: summary.note,
    summaryText: summary.summaryText,
    contentHash: snapshot.contentHash,
    parserName: snapshot.parserName,
    parserVersion: snapshot.parserVersion,
    isCurrent: document.summary?.id === summary.id && document.snapshot?.id === snapshot.id,
  }
}

function selectedDocuments(ids: number[] = []): DocumentSource[] {
  return ids.map((id) => {
    const summary = state.documentSummaries.find((item) => item.id === id)
    const document = state.documents.find((item) => item.id === summary?.documentId)
    if (!summary || !document || document.removed || document.summary?.id !== id || summary.status !== 'confirmed') {
      fail('invalid_input', '文档摘要未确认、已过期或已移除，请重新选择。')
    }
    return documentSource(summary)
  })
}

function syncDocument(document: DocumentItem): DocumentItem {
  const index = state.documents.findIndex((item) => item.id === document.id)
  if (index >= 0) state.documents[index] = document
  if (document.snapshot) {
    const snapshotIndex = state.documentSnapshots.findIndex((item) => item.id === document.snapshot!.id)
    if (snapshotIndex >= 0) state.documentSnapshots[snapshotIndex] = document.snapshot
    else state.documentSnapshots.push(document.snapshot)
  }
  if (document.summary) {
    const summaryIndex = state.documentSummaries.findIndex((item) => item.id === document.summary!.id)
    if (summaryIndex >= 0) state.documentSummaries[summaryIndex] = document.summary
    else state.documentSummaries.push(document.summary)
  }
  return document
}

function newSummaryVersion(document: DocumentItem, text: string): DocumentItem {
  const snapshot = document.snapshot
  if (!snapshot) fail('invalid_input', '请先解析文档。')
  state.documentSummaries.filter((item) => item.documentId === document.id).forEach((item) => {
    item.isCurrent = false
    item.isSelected = false
  })
  const previous = document.summary
  const version = Math.max(0, ...state.documentSummaries.filter((item) => item.snapshotId === snapshot.id).map((item) => item.version)) + 1
  const summary: DocumentSummary = {
    id: nextId(state.documentSummaries),
    documentId: document.id,
    snapshotId: snapshot.id,
    version,
    summaryText: text,
    modelRawOutput: previous?.modelRawOutput || null,
    modelName: previous?.modelName || state.model.model,
    promptSnapshot: previous?.promptSnapshot || null,
    inputMaterials: previous?.inputMaterials || '{}',
    modelGeneratedAt: previous?.modelGeneratedAt || null,
    workStatus: document.workStatus,
    note: document.note,
    status: 'draft',
    isCurrent: true,
    isSelected: false,
    createdAt: new Date().toISOString(),
    updatedAt: new Date().toISOString(),
  }
  state.documentSummaries.push(summary)
  document.summary = summary
  return syncDocument(document)
}

function saveSummary(input: SaveDocumentSummaryInput): DocumentItem {
  const document = state.documents.find((item) => item.summary?.id === input.summaryId)
  if (!document?.summary) fail('invalid_input', '该摘要已不是当前版本，请刷新后编辑。')
  const linked = Object.values(state.dailyDocumentLinks).some((ids) => ids.includes(input.summaryId))
  if (linked) return clone(newSummaryVersion(document, input.summaryText))
  document.summary.summaryText = input.summaryText
  document.summary.status = 'draft'
  document.summary.isSelected = false
  document.summary.updatedAt = new Date().toISOString()
  return clone(syncDocument(document))
}

function updateStatus(input: UpdateDocumentStatusInput): DocumentItem {
  const document = state.documents.find((item) => item.id === input.documentId)
  if (!document) fail('not_found', '未找到预览文档。')
  document.workStatus = input.workStatus
  document.note = input.note
  document.updatedAt = new Date().toISOString()
  if (document.summary) {
    const linked = Object.values(state.dailyDocumentLinks).some((ids) => ids.includes(document.summary!.id))
    if (linked) return clone(newSummaryVersion(document, document.summary.summaryText))
    document.summary.workStatus = input.workStatus
    document.summary.note = input.note
    document.summary.status = 'draft'
    document.summary.isSelected = false
    document.summary.updatedAt = document.updatedAt
  }
  return clone(syncDocument(document))
}

function documentPreview(documentId: number): GenerationPreview {
  const document = state.documents.find((item) => item.id === documentId)
  if (!document?.snapshot?.extractedText) fail('invalid_input', '文档尚未成功解析。')
  const template = state.prompts.find((item) => item.kind === 'document_summary')!
  const replacements: Record<string, string> = {
    fileName: document.fileName,
    workStatus: document.workStatus,
    note: document.note || '无',
    documentText: document.snapshot.extractedText,
  }
  const prompt = Object.entries(replacements).reduce(
    (text, [key, value]) => text.replaceAll(`{{${key}}}`, value),
    template.content,
  )
  const materials = JSON.stringify({ operation: 'document_summary', documentId, snapshotId: document.snapshot.id, fileName: document.fileName, workStatus: document.workStatus, note: document.note, documentText: document.snapshot.extractedText, preview: true }, null, 2)
  return { prompt, materials, model: state.model.model, templateId: template.id, templateVersion: template.version }
}

function saveDaily(input: SaveDailyReportInput): DailyReport {
  const report = daily(input.reportDate)
  Object.assign(report, {
    manualInput: input.manualInput,
    content: input.content,
    updatedAt: new Date().toISOString(),
  })
  state.dailyCommitLinks[input.reportDate] = [...(input.commitIds || [])]
  state.dailyUncommittedLinks[input.reportDate] = selectedUncommitted(input)
    .flatMap((repository) => repository.files.map((file) => file.id))
  state.dailyDocumentLinks[input.reportDate] = [...(input.documentSummaryIds || [])]
  state.weeklyReports.forEach((weeklyReport) => {
    const dates = state.weeklySelected[`${weeklyReport.kind}:${weeklyReport.weekStart}`] || []
    if (dates.includes(input.reportDate)) weeklyReport.stale = true
  })
  return clone(report)
}

function saveWeekly(input: SaveWeeklyReportInput): WeeklyReport {
  const report = weekly(input.kind, input.weekStart)
  Object.assign(report, {
    manualInput: input.manualInput,
    nextWeekPlan: input.nextWeekPlan,
    content: input.content,
    stale: false,
    selectionConfigured: true,
    updatedAt: new Date().toISOString(),
  })
  state.weeklySelected[`${input.kind}:${input.weekStart}`] = [...input.selectedDates]
  return clone(report)
}

function dailyPreview(input: GenerateDailyInput): GenerationPreview {
  const template = state.prompts.find((item) => item.kind === 'daily')!
  const commits = state.commits.filter((commit) => input.commitIds.includes(commit.id))
  const commitText = commits.length
    ? commits.map((commit) => `${commit.repositoryAlias} / ${commit.shortHash}\n${commit.body}`).join('\n\n')
    : '（未选择 Git 提交）'
  const workday = workdayStatus(input.reportDate)
  const uncommitted = selectedUncommitted(input)
  const documents = selectedDocuments(input.documentSummaryIds)
  const materials = JSON.stringify({ reportType: '公司日报', date: input.reportDate, manualInput: input.manualInput, commits, uncommittedChanges: uncommitted, documentSummaries: documents, workdayStatus: workday, preview: true }, null, 2)
  const uncommittedText = uncommitted.length
    ? uncommitted.map((repository) => `仓库：${repository.repository}\n测试状态：${TEST_STATUS_LABELS[repository.testStatus]}（用户标记，工具未执行测试）\n${repository.files.map((file) => `文件：${file.path}\n变更：${file.changeKind} / ${file.stagedStatus}，+${file.addedLines} −${file.deletedLines}${file.snippet ? `\n用户主动选择的 diff 片段：\n${file.snippet}` : ''}`).join('\n\n')}`).join('\n\n')
    : '（未选择未提交修改）'
  const documentText = documents.length
    ? documents.map((document) => `文档：${document.fileName}\n编写状态：${document.workStatus}（用户标记）\n已确认摘要：\n${document.summaryText}`).join('\n\n')
    : '（未选择文档摘要）'
  const prompt = `报告日期：${input.reportDate}\n仅依据事实，不得虚构。未提交修改仅表示进行中的工作或待验证工作，不得推断完成度或测试结论。\n\n${commitText}\n\n未提交修改：\n${uncommittedText}\n\n文档摘要（不含原文）：\n${documentText}\n\n手工工作内容：\n${input.manualInput || '（未填写）'}\n\n日历状态：${workday.label}${workday.reason ? `（${workday.reason}）` : ''}`
  return { prompt, materials, model: state.model.model, templateId: template.id, templateVersion: template.version }
}

function weeklyPreview(input: GenerateWeeklyInput) {
  const template = state.prompts.find((item) => item.kind === input.kind)!
  const reports = input.selectedDates
    .map((date) => state.dailyReports.find((report) => report.reportDate === date && report.status === 'archived'))
    .filter((report): report is DailyReport => !!report)
  const workdayStatuses = Array.from({ length: 7 }, (_, index) => workdayStatus(addDays(input.weekStart, index)))
  const materials = JSON.stringify({ kind: input.kind, weekStart: input.weekStart, reports, manualInput: input.manualInput, nextWeekPlan: input.nextWeekPlan, workdayStatuses, preview: true }, null, 2)
  const prompt = `报告周：${input.weekStart}\n${reports.map((report) => `${report.reportDate}\n${report.content}`).join('\n\n') || '（无已选归档日报）'}\n补充：${input.manualInput}\n下周计划：${input.nextWeekPlan || '（未填写，不得生成计划）'}\n每日日历状态：\n${workdayStatuses.map((status) => `${status.date}：${status.label}`).join('\n')}`
  return {
    kind: input.kind,
    weekStart: input.weekStart,
    weekEnd: addDays(input.weekStart, 6),
    prompt,
    materials,
    model: state.model.model,
    templateId: template.id,
    templateVersion: template.version,
    coverage: weeklyCoverage(input.weekStart, input.selectedDates),
    sourceSignature: reports.map((report) => `${report.id}:${report.updatedAt}`).join('|'),
  }
}

export async function executePreviewCommand<T>(name: string, args?: Record<string, unknown>): Promise<T> {
  await new Promise((resolve) => setTimeout(resolve, 80))
  switch (name) {
    case 'get_today_daily_report':
      return clone(daily(toLocalDateKey(new Date()))) as T
    case 'get_daily_report':
      return clone(daily(args?.reportDate as string)) as T
    case 'list_daily_reports':
      return clone(state.dailyReports.sort((a, b) => b.reportDate.localeCompare(a.reportDate))) as T
    case 'list_daily_commits':
      return clone(selectedCommits(args?.reportDate as string)) as T
    case 'save_daily_report':
      return saveDaily(input(args)) as T
    case 'archive_daily_report': {
      const report = daily(args?.reportDate as string)
      report.status = 'archived'
      report.archivedAt = new Date().toISOString()
      report.updatedAt = report.archivedAt
      return clone(report) as T
    }
    case 'list_report_versions':
      return clone(state.versions.filter((version) => version.reportType === args?.reportType && version.reportId === args?.reportId)) as T
    case 'preview_daily_generation':
      return dailyPreview(input(args)) as T
    case 'generate_daily_report': {
      if (state.scenario === 'error') return fail('api_error', '预览场景：模拟 DeepSeek 请求失败，当前内容未丢失。')
      const inputValue = input<GenerateDailyInput>(args)
      const previous = daily(inputValue.reportDate)
      if (previous.content) {
        state.versions.unshift({ id: nextId(state.versions), reportType: 'daily', reportId: previous.id, content: previous.content, modelRawOutput: previous.modelRawOutput, createdAt: new Date().toISOString() })
      }
      const preview = dailyPreview(inputValue)
      const content = `今日工作\n1. ${inputValue.manualInput || '根据已选提交整理本地开发工作。'}\n\n问题与处理\n信息不足处请继续手工补充。\n\n后续安排\n继续核对事实并完善记录。`
      Object.assign(previous, {
        manualInput: inputValue.manualInput,
        content,
        modelRawOutput: content,
        modelName: state.model.model,
        promptSnapshot: preview.prompt,
        inputMaterials: preview.materials,
        modelGeneratedAt: new Date().toISOString(),
        status: 'draft',
        archivedAt: null,
        updatedAt: new Date().toISOString(),
      })
      state.dailyCommitLinks[inputValue.reportDate] = [...inputValue.commitIds]
      state.dailyUncommittedLinks[inputValue.reportDate] = selectedUncommitted(inputValue)
        .flatMap((repository) => repository.files.map((file) => file.id))
      state.dailyDocumentLinks[inputValue.reportDate] = [...(inputValue.documentSummaryIds || [])]
      return clone(previous) as T
    }
    case 'list_daily_documents': {
      const ids = state.dailyDocumentLinks[args?.reportDate as string] || []
      return clone(ids.flatMap((id) => {
        const summary = state.documentSummaries.find((item) => item.id === id)
        return summary ? [documentSource(summary)] : []
      })) as T
    }
    case 'import_documents': {
      const paths = args?.paths as string[]
      const items = paths.map((path) => {
        const fileName = path.split(/[\\/]/).filter(Boolean).pop() || '虚构文档.md'
        let document = state.documents.find((item) => item.path === path)
        if (document) document.removed = false
        if (!document) {
          const id = nextId(state.documents)
          const snapshot = {
            id: nextId(state.documentSnapshots), documentId: id,
            contentHash: `preview-hash-${id}`.padEnd(64, '0'), extractedText: '# 新增虚构工作文档\n\n记录文档整理和待复核事项。',
            charCount: 32, sizeBytes: 512, parserName: 'markdown-text', parserVersion: '1',
            parseStatus: 'parsed' as const, parseError: null, scannedAt: new Date().toISOString(), isCurrent: true,
          }
          document = {
            id, path, fileName, extension: 'md', workStatus: 'editing', note: '', removed: false,
            createdAt: new Date().toISOString(), updatedAt: new Date().toISOString(),
            snapshot, summary: null, dailyReportIds: [],
          }
          state.documents.push(document)
          state.documentSnapshots.push(snapshot)
        }
        if (state.scenario === 'error') {
          return { path, fileName, document: clone(document), error: '预览场景：模拟解析失败，已有内容未改变。' }
        }
        return { path, fileName, document: clone(document), error: null }
      })
      return {
        items,
        importedCount: state.scenario === 'error' ? 0 : items.length,
        failedCount: state.scenario === 'error' ? items.length : 0,
      } as T
    }
    case 'list_documents':
      return clone(state.documents.filter((document) => !document.removed)) as T
    case 'get_document': {
      const document = state.documents.find((item) => item.id === args?.documentId)
      if (!document) return fail('not_found', '未找到预览文档。')
      return clone({
        document,
        snapshots: state.documentSnapshots.filter((item) => item.documentId === document.id).sort((a, b) => b.id - a.id),
        summaries: state.documentSummaries.filter((item) => item.documentId === document.id).sort((a, b) => b.id - a.id),
      }) as T
    }
    case 'remove_document': {
      const document = state.documents.find((item) => item.id === args?.documentId)
      if (!document) return fail('not_found', '未找到预览文档。')
      document.removed = true
      if (document.summary) document.summary.isSelected = false
      return clone(document) as T
    }
    case 'update_document_status':
      return updateStatus(input(args)) as T
    case 'preview_document_summary':
      return documentPreview(args?.documentId as number) as T
    case 'generate_document_summary': {
      if (state.scenario === 'error') return fail('api_error', '预览场景：模拟摘要请求失败，原文与日报未改变。')
      const documentId = args?.documentId as number
      const document = state.documents.find((item) => item.id === documentId)
      if (!document) return fail('not_found', '未找到预览文档。')
      const generatedPreview = documentPreview(documentId)
      const text = '文档主题\n虚构工作文档。\n\n工作内容\n整理文档结构、工作记录和待复核事项。\n\n问题与待办\n部分内容仍需用户确认。'
      newSummaryVersion(document, text)
      document.summary!.modelRawOutput = text
      document.summary!.modelName = state.model.model
      document.summary!.promptSnapshot = generatedPreview.prompt
      document.summary!.inputMaterials = generatedPreview.materials
      document.summary!.modelGeneratedAt = new Date().toISOString()
      return clone(syncDocument(document)) as T
    }
    case 'save_document_summary':
      return saveSummary(input(args)) as T
    case 'confirm_document_summary': {
      const value = input<{ summaryId: number; selected: boolean }>(args)
      const document = state.documents.find((item) => item.summary?.id === value.summaryId)
      if (!document?.summary) return fail('invalid_input', '只有当前摘要可以确认纳入。')
      if (value.selected && !document.summary.summaryText.trim()) return fail('invalid_input', '空摘要不能纳入日报。')
      state.documentSummaries.filter((item) => item.documentId === document.id).forEach((item) => { item.isSelected = false })
      document.summary.isSelected = value.selected
      if (value.selected) document.summary.status = 'confirmed'
      document.summary.updatedAt = new Date().toISOString()
      return clone(syncDocument(document)) as T
    }
    case 'get_document_policy':
      return clone(state.documentPolicy) as T
    case 'save_document_policy': {
      const value = input<DocumentPolicy>(args)
      if (value.maxDocuments < 1 || value.maxDocuments > 50 || value.maxTotalChars < value.maxDocumentChars) {
        return fail('invalid_input', '文档解析限制不正确。')
      }
      state.documentPolicy = clone(value)
      return clone(state.documentPolicy) as T
    }
    case 'get_weekly_report':
      return clone(weekly(args?.kind as 'company' | 'school', args?.weekStart as string)) as T
    case 'list_weekly_reports':
      return clone(state.weeklyReports) as T
    case 'get_weekly_coverage':
      return clone(weeklyCoverage(args?.weekStart as string, args?.selectedDates as string[] | undefined)) as T
    case 'get_weekly_selected_dates': {
      const report = state.weeklyReports.find((item) => item.id === args?.weeklyReportId)
      return clone(report ? state.weeklySelected[`${report.kind}:${report.weekStart}`] || [] : []) as T
    }
    case 'save_weekly_report':
      return saveWeekly(input(args)) as T
    case 'archive_weekly_report': {
      const report = weekly(args?.kind as 'company' | 'school', args?.weekStart as string)
      report.status = 'archived'
      report.archivedAt = new Date().toISOString()
      report.updatedAt = report.archivedAt
      return clone(report) as T
    }
    case 'preview_weekly_generation':
      return weeklyPreview(input(args)) as T
    case 'generate_weekly_report': {
      if (state.scenario === 'error') return fail('api_error', '预览场景：模拟周报生成失败。')
      const inputValue = input<GenerateWeeklyInput>(args)
      const report = saveWeekly({ ...inputValue, content: '' })
      const content = inputValue.kind === 'company'
        ? `本周工作\n${inputValue.manualInput || '归并本周已选归档工作。'}\n\n下周计划\n${inputValue.nextWeekPlan || '暂无补充'}`
        : `实习工作内容\n${inputValue.manualInput || '整理本周实践内容。'}\n\n学习收获\n理解事实依据和人工审核的重要性。\n\n下周计划\n${inputValue.nextWeekPlan || '暂无补充'}`
      Object.assign(report, { content, modelRawOutput: content, modelName: state.model.model, promptSnapshot: weeklyPreview(inputValue).prompt, inputMaterials: weeklyPreview(inputValue).materials, status: 'draft', archivedAt: null })
      return clone(report) as T
    }
    case 'list_repositories':
      return clone(state.repositories) as T
    case 'save_repository': {
      const value = input<RepositoryInput>(args)
      const existing = state.repositories.find((repository) => repository.id === args?.id)
      if (existing) Object.assign(existing, value)
      else state.repositories.push({ id: nextId(state.repositories), ...value, enabled: true, createdAt: new Date().toISOString(), updatedAt: new Date().toISOString() })
      return clone(existing || state.repositories.at(-1)) as T
    }
    case 'set_repository_enabled': {
      const repository = state.repositories.find((item) => item.id === args?.id)
      if (repository) repository.enabled = !!args?.enabled
      return undefined as T
    }
    case 'delete_repository':
      state.repositories = state.repositories.filter((item) => item.id !== args?.id)
      return undefined as T
    case 'list_author_identities':
      return clone(state.authors) as T
    case 'save_author_identity': {
      const value = input<AuthorIdentityInput>(args)
      const existing = state.authors.find((author) => author.id === args?.id)
      if (existing) Object.assign(existing, value)
      else state.authors.push({ id: nextId(state.authors), ...value, createdAt: new Date().toISOString(), updatedAt: new Date().toISOString() })
      return clone(existing || state.authors.at(-1)) as T
    }
    case 'delete_author_identity':
      state.authors = state.authors.filter((item) => item.id !== args?.id)
      return undefined as T
    case 'get_git_status':
      return clone(state.gitStatus) as T
    case 'save_git_settings': {
      const value = input<GitSettingsInput>(args)
      Object.assign(state.gitStatus, { path: value.gitPath || 'git', includeMerges: value.includeMerges, timeoutSeconds: value.timeoutSeconds, available: true })
      return clone(state.gitStatus) as T
    }
    case 'scan_git_commits': {
      const reportDate = args?.reportDate as string
      return {
        reportDate,
        scannedAt: new Date().toISOString(),
        repositories: state.repositories.map((repository, index) => ({
          repositoryId: repository.id,
          repositoryAlias: repository.alias,
          commits: state.commits.filter((commit) => commit.reportDate === reportDate && commit.repositoryId === repository.id),
          error: state.scenario === 'error' && index === 0 ? '预览场景：模拟仓库不可访问。' : null,
        })),
        totalCount: state.commits.filter((commit) => commit.reportDate === reportDate).length,
      } as T
    }
    case 'list_daily_uncommitted_files': {
      const ids = state.dailyUncommittedLinks[args?.reportDate as string] || []
      return clone(state.uncommittedSnapshots.flatMap((snapshot) => snapshot.files).filter((file) => ids.includes(file.id))) as T
    }
    case 'scan_uncommitted_changes': {
      const reportDate = args?.reportDate as string
      const repositories = uncommittedResults(reportDate)
      if (state.scenario === 'error' && repositories[0]) {
        repositories[0].snapshot = null
        repositories[0].error = '预览场景：模拟仓库不可访问，其他仓库结果不受影响。'
      }
      return {
        reportDate,
        scannedAt: new Date().toISOString(),
        repositories,
        totalFiles: repositories.reduce((count, repository) => count + (repository.snapshot?.files.length || 0), 0),
      } as T
    }
    case 'get_uncommitted_selection':
      return clone(state.uncommittedSnapshots.find((snapshot) => snapshot.reportDate === args?.reportDate && snapshot.repositoryId === args?.repositoryId) || null) as T
    case 'save_uncommitted_selection': {
      const value = input<UncommittedSelectionInput>(args)
      const index = state.uncommittedSnapshots.findIndex((snapshot) => snapshot.reportDate === value.reportDate && snapshot.repositoryId === value.repositoryId)
      if (index < 0) return fail('invalid_input', '未提交修改快照不存在，请先扫描。')
      const snapshot = clone(state.uncommittedSnapshots[index])
      snapshot.files.forEach((file) => {
        file.selected = value.fileIds.includes(file.id)
        file.includeInPrompt = file.selected && value.snippetFileIds.includes(file.id)
      })
      snapshot.testStatus = value.testStatus
      const error = validateUncommittedSelection(snapshot, uncommittedResults(value.reportDate), state.uncommittedPolicy)
      if (error) return fail('invalid_input', error)
      state.uncommittedSnapshots[index] = snapshot
      return clone(snapshot) as T
    }
    case 'get_uncommitted_snippet': {
      const file = state.uncommittedSnapshots.flatMap((snapshot) => snapshot.files).find((candidate) => candidate.id === args?.fileId)
      if (!file) return fail('not_found', '未找到要读取的未提交文件。')
      if (file.isSensitive) return fail('sensitive_content', '敏感文件不能发送代码片段。')
      if (file.isBinary || file.changeKind === 'conflicted') return fail('invalid_input', '二进制或冲突异常文件不能发送代码片段。')
      const snippet = file.snippet || (file.changeKind === 'untracked'
        ? '@@ -0,0 +1,2 @@\n+export const taskStatus = \'pending\';'
        : '@@ -1,2 +1,3 @@\n const draft = true;\n+const progress = \'pending\';')
      const sizeBytes = new TextEncoder().encode(snippet).byteLength
      if (sizeBytes > state.uncommittedPolicy.maxFileKib * 1024) return fail('snippet_too_large', `代码片段超过 ${state.uncommittedPolicy.maxFileKib} KiB，请缩小范围。`)
      file.snippet = snippet
      file.snippetHash = `preview-snippet-${file.id}`
      return clone({ fileId: file.id, path: file.path, snippet, snippetHash: file.snippetHash, sizeBytes }) as T
    }
    case 'get_uncommitted_policy':
      return clone(state.uncommittedPolicy) as T
    case 'save_uncommitted_policy': {
      const value = input<UncommittedPolicy>(args)
      if (value.maxFiles < 1 || value.maxFiles > 10 || value.maxFileKib < 1 || value.maxFileKib > 1024 || value.maxTotalKib < 1 || value.maxTotalKib > 2048) {
        return fail('invalid_input', '代码片段限制超出可配置范围。')
      }
      state.uncommittedPolicy = clone(value)
      return clone(state.uncommittedPolicy) as T
    }
    case 'get_model_settings':
      return clone(state.model) as T
    case 'save_model_settings':
      Object.assign(state.model, input<ModelSettingsInput>(args))
      return clone(state.model) as T
    case 'save_api_key':
      state.model.hasApiKey = true
      return clone(state.model) as T
    case 'delete_api_key':
      state.model.hasApiKey = false
      return clone(state.model) as T
    case 'test_model_connection':
      if (state.scenario === 'error') return fail('api_error', '预览场景：未发起真实网络请求。')
      return result('样式预览：未发起真实网络请求，请在桌面端测试连接。') as T
    case 'list_prompt_templates':
      return clone(state.prompts) as T
    case 'save_prompt_template': {
      const value = input<PromptTemplateInput>(args)
      state.prompts.filter((item) => item.kind === value.kind).forEach((item) => { item.active = false })
      const version = Math.max(0, ...state.prompts.filter((item) => item.kind === value.kind).map((item) => item.version)) + 1
      state.prompts.push({ id: nextId(state.prompts), ...value, version, active: true, createdAt: new Date().toISOString(), updatedAt: new Date().toISOString() })
      return clone(state.prompts.at(-1)) as T
    }
    case 'get_workday_settings':
      return clone(state.workdaySettings) as T
    case 'save_workday_weekdays':
      state.workdaySettings.weekdays = [...(args?.weekdays as number[])]
      return undefined as T
    case 'upsert_workday_override': {
      const value = input<WorkdayOverrideInput>(args)
      const existing = state.workdaySettings.overrides.find((item) => item.date === value.date && item.kind === value.kind)
      if (existing) {
        existing.reason = value.reason
        existing.updatedAt = new Date().toISOString()
      } else {
        state.workdaySettings.overrides.push({ id: nextId(state.workdaySettings.overrides), ...value, createdAt: new Date().toISOString(), updatedAt: new Date().toISOString() })
      }
      return clone(existing || state.workdaySettings.overrides.at(-1)) as T
    }
    case 'delete_workday_override':
      state.workdaySettings.overrides = state.workdaySettings.overrides.filter((item) => item.id !== args?.id)
      return undefined as T
    case 'get_workday_status':
      return workdayStatus(args?.date as string) as T
    case 'list_reminder_rules':
      return clone(state.reminderRules) as T
    case 'save_reminder_rule': {
      const value = input<ReminderRuleInput>(args)
      const rule = state.reminderRules.find((item) => item.kind === value.kind)
      if (rule) Object.assign(rule, value)
      return undefined as T
    }
    case 'list_reminder_logs':
      return clone(state.reminderLogs) as T
    case 'send_test_notification':
      return result('样式预览：Windows 通知请在安装后的桌面应用中验证。') as T
    case 'get_autostart_enabled':
      return state.autostart as T
    case 'set_autostart_enabled':
      state.autostart = !!args?.enabled
      return state.autostart as T
    case 'get_database_path':
      return 'D:/Preview/DevBrief-虚构数据.db' as T
    case 'list_diagnostic_logs':
      return clone({ path: 'D:/Preview/logs/devbrief.jsonl', entries: state.diagnosticLogs.slice(0, (args?.limit as number | undefined) || 50) }) as T
    case 'clear_diagnostic_logs':
      state.diagnosticLogs = [{ timestamp: new Date().toISOString(), level: 'info', event: 'logs.cleared', message: '诊断日志已清空（虚构预览）', details: null }]
      return result('诊断日志已清空（虚构预览）。') as T
    case 'export_diagnostic_logs':
      return result('样式预览：日志导出由浏览器下载能力完成。') as T
    case 'backup_database':
      return result('样式预览：数据库备份请在桌面端验证。') as T
    case 'restore_database':
      return result('样式预览：未修改任何数据，恢复功能请在桌面端验证。') as T
    case 'export_text':
      return result('样式预览：导出由浏览器下载能力完成。') as T
    default:
      return fail('preview_unsupported', `预览模式不支持的命令：${name}`)
  }
}
