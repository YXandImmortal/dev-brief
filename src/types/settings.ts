export interface Repository {
  id: number
  path: string
  alias: string
  enabled: boolean
  createdAt: string
  updatedAt: string
}

export interface RepositoryInput {
  path: string
  alias: string
}

export interface AuthorIdentity {
  id: number
  email: string
  username: string
  aliases: string[]
  createdAt: string
  updatedAt: string
}

export interface AuthorIdentityInput {
  email: string
  username: string
  aliases: string[]
}

export interface GitStatus {
  available: boolean
  path: string
  version: string
  includeMerges: boolean
  timeoutSeconds: number
}

export interface GitSettingsInput {
  gitPath: string
  includeMerges: boolean
  timeoutSeconds: number
}

export interface ModelSettings {
  baseUrl: string
  model: string
  timeoutSeconds: number
  maxTokens: number
  hasApiKey: boolean
}

export interface ModelSettingsInput {
  baseUrl: string
  model: string
  timeoutSeconds: number
  maxTokens: number
}

export type PromptKind = 'daily' | 'company' | 'school' | 'document_summary'

export interface PromptTemplate {
  id: number
  kind: PromptKind
  name: string
  content: string
  version: number
  active: boolean
  createdAt: string
  updatedAt: string
}

export interface PromptTemplateInput {
  kind: PromptKind
  name: string
  content: string
}

export type ReminderKind = 'daily' | 'company' | 'school'

export interface ReminderRule {
  kind: ReminderKind
  enabled: boolean
  weekdays: number[]
  timeOfDay: string
  advanceMinutes: number
  catchUp: boolean
  updatedAt: string
}

export interface ReminderRuleInput {
  kind: ReminderKind
  enabled: boolean
  weekdays: number[]
  timeOfDay: string
  advanceMinutes: number
  catchUp: boolean
}

export interface OperationResult {
  success: boolean
  message: string
  path: string | null
}

export interface ReminderLog {
  id: number
  ruleKind: ReminderKind
  targetPeriod: string
  scheduledAt: string
  actualAt: string | null
  action: 'sent' | 'skipped' | 'catch_up' | 'failed'
  detail: string
  createdAt: string
}

export type WorkdayOverrideKind = 'holiday' | 'overtime'

export interface WorkdayOverride {
  id: number
  date: string
  kind: WorkdayOverrideKind
  reason: string
  createdAt: string
  updatedAt: string
}

export interface WorkdayOverrideInput {
  date: string
  kind: WorkdayOverrideKind
  reason: string
}

export interface WorkdaySettings {
  weekdays: number[]
  overrides: WorkdayOverride[]
}

export interface WorkdayStatus {
  date: string
  weekday: number
  baseWorkday: boolean
  isWorkday: boolean
  overrideKind: WorkdayOverrideKind | null
  overrideId: number | null
  reason: string
  label: string
}
