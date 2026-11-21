import { describe, expect, it } from 'vitest'
import { isStylePreview } from './command'

describe('style preview isolation', () => {
  it('is disabled without the explicit Vite style mode', () => {
    expect(isStylePreview()).toBe(false)
  })
})
