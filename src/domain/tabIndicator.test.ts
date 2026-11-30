import { describe, expect, it } from 'vitest'
import { getTabIndicatorStyle } from './tabIndicator'

describe('tab indicator geometry', () => {
  it('matches the selected tab width and horizontal position', () => {
    expect(getTabIndicatorStyle({
      offsetLeft: 120,
      offsetTop: 0,
      offsetWidth: 96,
      offsetHeight: 40,
    })).toEqual({
      width: '96px',
      transform: 'translate3d(120px, 38px, 0)',
      opacity: 1,
    })
  })

  it('tracks a wrapped tab row', () => {
    expect(getTabIndicatorStyle({
      offsetLeft: 16,
      offsetTop: 44,
      offsetWidth: 120,
      offsetHeight: 40,
    }).transform).toBe('translate3d(16px, 82px, 0)')
  })

  it('hides the indicator without a measurable selected tab', () => {
    expect(getTabIndicatorStyle(null).opacity).toBe(0)
    expect(getTabIndicatorStyle({
      offsetLeft: 0,
      offsetTop: 0,
      offsetWidth: 0,
      offsetHeight: 40,
    }).opacity).toBe(0)
  })
})
