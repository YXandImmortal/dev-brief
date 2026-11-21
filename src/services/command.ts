import { invoke, isTauri } from '@tauri-apps/api/core'
import type { CommandError } from '../types/report'

export function isStylePreview(): boolean {
  return import.meta.env.DEV && import.meta.env.VITE_STYLE_PREVIEW === 'true' && !isTauri()
}

export function requireDesktopBackend() {
  if (!isTauri()) {
    const error: CommandError = {
      code: 'desktop_required',
      message: '当前为浏览器预览，请通过 pnpm tauri dev 启动桌面应用后使用本地功能。',
    }
    throw error
  }
}

export async function command<T>(name: string, args?: Record<string, unknown>): Promise<T> {
  if (isStylePreview()) {
    const previewModulePath = '../preview/previewService'
    const { executePreviewCommand } = (await import(/* @vite-ignore */ previewModulePath)) as typeof import('../preview/previewService')
    return executePreviewCommand<T>(name, args)
  }
  requireDesktopBackend()
  return invoke<T>(name, args)
}

export async function withPreviewOsFallback<T>(
  run: (module: typeof import('../preview/osFallback')) => T | Promise<T>,
): Promise<T> {
  const modulePath = '../preview/osFallback'
  const module = (await import(/* @vite-ignore */ modulePath)) as typeof import('../preview/osFallback')
  return run(module)
}

export function getErrorMessage(error: unknown): string {
  if (typeof error === 'string') {
    return error
  }
  if (typeof error === 'object' && error !== null && 'message' in error) {
    const message = (error as CommandError).message
    if (typeof message === 'string') {
      return message
    }
  }
  return '操作失败，请稍后重试。'
}
