import { describe, expect, it } from 'vitest'
import { disableFutureLocalDate } from './picker'

describe('date picker boundaries', () => {
  it('only disables dates after the local today', () => {
    const today = new Date()
    const yesterday = new Date(today)
    yesterday.setDate(yesterday.getDate() - 1)
    const tomorrow = new Date(today)
    tomorrow.setDate(tomorrow.getDate() + 1)
    expect(disableFutureLocalDate(today)).toBe(false)
    expect(disableFutureLocalDate(yesterday)).toBe(false)
    expect(disableFutureLocalDate(tomorrow)).toBe(true)
  })
})
