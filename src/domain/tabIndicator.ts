export interface TabBounds {
  offsetLeft: number
  offsetTop: number
  offsetWidth: number
  offsetHeight: number
}

export interface TabIndicatorStyle {
  width: string
  transform: string
  opacity: number
}

export function getTabIndicatorStyle(tab?: TabBounds | null): TabIndicatorStyle {
  if (!tab || tab.offsetWidth <= 0) {
    return { width: '0px', transform: 'translate3d(0, 0, 0)', opacity: 0 }
  }
  return {
    width: `${tab.offsetWidth}px`,
    transform: `translate3d(${tab.offsetLeft}px, ${tab.offsetTop + tab.offsetHeight - 2}px, 0)`,
    opacity: 1,
  }
}
