import { describe, expect, it } from 'vitest'
import { hasArchivableContent } from './report'

describe('hasArchivableContent', () => {
  it('accepts non-empty report content', () => {
    expect(hasArchivableContent('完成本地草稿保存功能。')).toBe(true)
  })

  it('rejects empty and whitespace-only content', () => {
    expect(hasArchivableContent('')).toBe(false)
    expect(hasArchivableContent('  \n\t  ')).toBe(false)
  })
})
