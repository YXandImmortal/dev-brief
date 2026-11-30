import { ElMessage, type MessageHandler } from 'element-plus'

export type NoticeTone = 'success' | 'info' | 'warning' | 'error'

export interface NoticeOptions {
  duration?: number
  persistent?: boolean
}

const defaultDurations: Record<NoticeTone, number> = {
  success: 4000,
  info: 4000,
  warning: 6000,
  error: 0,
}

function show(tone: NoticeTone, text: string, options: NoticeOptions = {}): MessageHandler | null {
  const message = text.trim()
  if (!message) return null
  return ElMessage({
    type: tone,
    message,
    customClass: `devbrief-message devbrief-message--${tone}`,
    placement: 'top-right',
    offset: 20,
    duration: options.persistent ? 0 : options.duration ?? defaultDurations[tone],
    showClose: true,
    grouping: true,
    dangerouslyUseHTMLString: false,
  })
}

export const notify = {
  success: (message: string, options?: NoticeOptions) => show('success', message, options),
  info: (message: string, options?: NoticeOptions) => show('info', message, options),
  warning: (message: string, options?: NoticeOptions) => show('warning', message, options),
  error: (message: string, options?: NoticeOptions) => show('error', message, options),
  closeAll: () => ElMessage.closeAll(),
}
