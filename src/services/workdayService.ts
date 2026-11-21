import { command } from './command'
import type { WorkdayOverride, WorkdayOverrideInput, WorkdaySettings, WorkdayStatus } from '../types/settings'

export function getWorkdaySettings(): Promise<WorkdaySettings> {
  return command('get_workday_settings')
}

export function saveWorkdayWeekdays(weekdays: number[]): Promise<void> {
  return command('save_workday_weekdays', { weekdays })
}

export function upsertWorkdayOverride(input: WorkdayOverrideInput): Promise<WorkdayOverride> {
  return command('upsert_workday_override', { input })
}

export function deleteWorkdayOverride(id: number): Promise<void> {
  return command('delete_workday_override', { id })
}

export function getWorkdayStatus(date: string): Promise<WorkdayStatus> {
  return command('get_workday_status', { date })
}
