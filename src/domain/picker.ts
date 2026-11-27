import { toLocalDateKey } from './date'

export function disableFutureLocalDate(date: Date): boolean {
  return toLocalDateKey(date) > toLocalDateKey(new Date())
}
