import { describe, expect, it } from 'vitest'
import { nextTabIndex } from './tabs'

describe('tab keyboard navigation', () => {
  it('cycles forward and backward at the boundaries', () => {
    expect(nextTabIndex(2, 3, 'ArrowRight')).toBe(0)
    expect(nextTabIndex(0, 3, 'ArrowLeft')).toBe(2)
    expect(nextTabIndex(1, 3, 'ArrowRight')).toBe(2)
    expect(nextTabIndex(1, 3, 'ArrowLeft')).toBe(0)
  })

  it('supports Home, End, empty lists and unrelated keys', () => {
    expect(nextTabIndex(1, 3, 'Home')).toBe(0)
    expect(nextTabIndex(1, 3, 'End')).toBe(2)
    expect(nextTabIndex(0, 0, 'ArrowRight')).toBeNull()
    expect(nextTabIndex(1, 3, 'Enter')).toBeNull()
  })
})
