export type PreviewScenario = 'default' | 'empty' | 'long' | 'error' | 'rest'

export function getPreviewScenario(): PreviewScenario {
  if (typeof window === 'undefined') return 'default'
  const value = new URLSearchParams(window.location.search).get('scenario')
  return value === 'empty' || value === 'long' || value === 'error' || value === 'rest' ? value : 'default'
}

export function setPreviewScenario(scenario: PreviewScenario) {
  const url = new URL(window.location.href)
  url.searchParams.set('scenario', scenario)
  window.location.assign(url)
}
