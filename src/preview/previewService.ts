import { addDays, parseLocalDate, toLocalDateKey } from '../domain/date'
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

function saveDaily(input: SaveDailyReportInput): DailyReport {
  const report = daily(input.reportDate)
  Object.assign(report, {
    manualInput: input.manualInput,
    content: input.content,
    updatedAt: new Date().toISOString(),
  })
  state.dailyCommitLinks[input.reportDate] = [...(input.commitIds || [])]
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
  const materials = JSON.stringify({ reportType: '公司日报', date: input.reportDate, manualInput: input.manualInput, commits, workdayStatus: workday, preview: true }, null, 2)
  const prompt = `报告日期：${input.reportDate}\n仅依据事实，不得虚构。\n\n${commitText}\n\n手工工作内容：\n${input.manualInput || '（未填写）'}\n\n日历状态：${workday.label}${workday.reason ? `（${workday.reason}）` : ''}`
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
      return clone(previous) as T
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
