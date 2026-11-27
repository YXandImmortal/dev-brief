import type { ControlSize } from '../types/ui'

export function controlSizeClass(size?: ControlSize): string | undefined {
  return size ? `app-control--${size}` : undefined
}
