import { describe, expect, it } from 'vitest'
import { addDays, mondayOfWeek, toLocalDateKey } from './date'

describe('local report dates', () => {
  it('uses local calendar fields instead of UTC conversion', () => {
    const localAfterMidnight = new Date(2026, 10, 21, 0, 30)
    expect(toLocalDateKey(localAfterMidnight)).toBe('2026-11-21')
  })

  it('handles cross-week and cross-year periods', () => {
    expect(mondayOfWeek('2026-01-01')).toBe('2025-12-29')
    expect(mondayOfWeek('2026-11-21')).toBe('2026-11-16')
    expect(addDays('2025-12-29', 6)).toBe('2026-01-04')
    expect(addDays('2026-02-28', 1)).toBe('2026-03-01')
  })
})
