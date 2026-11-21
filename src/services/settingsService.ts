import { open } from '@tauri-apps/plugin-dialog'
import { command, isStylePreview, requireDesktopBackend, withPreviewOsFallback } from './command'
import type {
  AuthorIdentity,
  AuthorIdentityInput,
  GitSettingsInput,
  GitStatus,
  ModelSettings,
  ModelSettingsInput,
  PromptTemplate,
  PromptTemplateInput,
  ReminderLog,
  ReminderRule,
  ReminderRuleInput,
  Repository,
  RepositoryInput,
} from '../types/settings'

export async function selectDirectory(title: string): Promise<string | null> {
  if (isStylePreview()) return withPreviewOsFallback((module) => module.selectPreviewDirectory())
  requireDesktopBackend()
  return open({ title, directory: true, multiple: false })
}

export function listRepositories(): Promise<Repository[]> {
  return command('list_repositories')
}

export function saveRepository(id: number | null, input: RepositoryInput): Promise<Repository> {
  return command('save_repository', { id, input })
}

export function setRepositoryEnabled(id: number, enabled: boolean): Promise<void> {
  return command('set_repository_enabled', { id, enabled })
}

export function deleteRepository(id: number): Promise<void> {
  return command('delete_repository', { id })
}

export function listAuthorIdentities(): Promise<AuthorIdentity[]> {
  return command('list_author_identities')
}

export function saveAuthorIdentity(
  id: number | null,
  input: AuthorIdentityInput,
): Promise<AuthorIdentity> {
  return command('save_author_identity', { id, input })
}

export function deleteAuthorIdentity(id: number): Promise<void> {
  return command('delete_author_identity', { id })
}

export function getGitStatus(): Promise<GitStatus> {
  return command('get_git_status')
}

export function saveGitSettings(input: GitSettingsInput): Promise<GitStatus> {
  return command('save_git_settings', { input })
}

export function getModelSettings(): Promise<ModelSettings> {
  return command('get_model_settings')
}

export function saveModelSettings(input: ModelSettingsInput): Promise<ModelSettings> {
  return command('save_model_settings', { input })
}

export function saveApiKey(apiKey: string): Promise<ModelSettings> {
  return command('save_api_key', { apiKey })
}

export function deleteApiKey(): Promise<ModelSettings> {
  return command('delete_api_key')
}

export function listPromptTemplates(): Promise<PromptTemplate[]> {
  return command('list_prompt_templates')
}

export function savePromptTemplate(input: PromptTemplateInput): Promise<PromptTemplate> {
  return command('save_prompt_template', { input })
}

export function listReminderRules(): Promise<ReminderRule[]> {
  return command('list_reminder_rules')
}

export function saveReminderRule(input: ReminderRuleInput): Promise<void> {
  return command('save_reminder_rule', { input })
}

export function listReminderLogs(limit = 50): Promise<ReminderLog[]> {
  return command('list_reminder_logs', { limit })
}

export function sendTestNotification(): Promise<import('../types/settings').OperationResult> {
  return command('send_test_notification')
}

export function getAutostartEnabled(): Promise<boolean> {
  return command('get_autostart_enabled')
}

export function setAutostartEnabled(enabled: boolean): Promise<boolean> {
  return command('set_autostart_enabled', { enabled })
}

export function getDatabasePath(): Promise<string> {
  return command('get_database_path')
}
