import { describe, expect, it } from 'vitest'
import { createPreviewState } from './fixtures'

describe('preview fixtures', () => {
  it('provides empty and rich scenarios', () => {
    const empty = createPreviewState('empty')
    const populated = createPreviewState('default')
    expect(empty.repositories).toHaveLength(0)
    expect(empty.dailyReports).toHaveLength(0)
    expect(populated.repositories.length).toBeGreaterThan(1)
    expect(populated.commits.length).toBeGreaterThan(1)
    expect(populated.weeklyReports.map((report) => report.kind)).toEqual(['company', 'school'])
  })

  it('provides deterministic rest-day and overtime states', () => {
    const rest = createPreviewState('rest')
    const overtime = createPreviewState('long')
    expect(rest.workdaySettings.weekdays).toHaveLength(0)
    expect(overtime.workdaySettings.overrides[0].kind).toBe('overtime')
  })

  it('covers long text and error scenarios without real credentials', () => {
    const long = createPreviewState('long')
    const error = createPreviewState('error')
    expect(long.dailyReports[0].content.length).toBeGreaterThan(500)
    expect(long.weeklyReports[0].stale).toBe(true)
    expect(error.scenario).toBe('error')
    expect(JSON.stringify(long)).not.toContain('devbrief-synthetic-invalid-key')
  })
})
