import { describe, expect, it } from 'vitest'
import { controlSizeClass } from './controlSize'

describe('control size classes', () => {
  it('uses the shared size names', () => {
    expect(controlSizeClass('small')).toBe('app-control--small')
    expect(controlSizeClass('default')).toBe('app-control--default')
    expect(controlSizeClass('large')).toBe('app-control--large')
  })

  it('inherits the default size when no explicit size is supplied', () => {
    expect(controlSizeClass()).toBeUndefined()
  })
})
