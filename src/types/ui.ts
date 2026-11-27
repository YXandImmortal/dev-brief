export interface AppTabItem<T extends string = string> {
  value: T
  label: string
  id?: string
  badge?: number
  panelId?: string
}
