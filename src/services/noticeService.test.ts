import { beforeEach, describe, expect, it, vi } from 'vitest'
import { ElMessage } from 'element-plus'
import { notify } from './noticeService'

vi.mock('element-plus', () => ({
  ElMessage: Object.assign(vi.fn(() => ({ close: vi.fn() })), { closeAll: vi.fn() }),
}))

const messageMock = vi.mocked(ElMessage)

beforeEach(() => {
  messageMock.mockClear()
  messageMock.closeAll.mockClear()
})

describe('notice service', () => {
  it('shows a trimmed, grouped success message with safe defaults', () => {
    notify.success('  已保存  ')
    expect(messageMock).toHaveBeenCalledWith(expect.objectContaining({
      type: 'success',
      message: '已保存',
      customClass: 'devbrief-message devbrief-message--success',
      placement: 'top-right',
      offset: 20,
      duration: 4000,
      showClose: true,
      grouping: true,
      dangerouslyUseHTMLString: false,
    }))
  })

  it('uses tone-specific durations', () => {
    notify.info('信息')
    notify.warning('警告')
    expect(messageMock).toHaveBeenNthCalledWith(1, expect.objectContaining({ duration: 4000 }))
    expect(messageMock).toHaveBeenNthCalledWith(2, expect.objectContaining({ duration: 6000 }))
  })

  it('keeps errors and persistent results open', () => {
    notify.error('失败')
    notify.success('AI 草稿已生成', { persistent: true, duration: 1000 })
    expect(messageMock).toHaveBeenNthCalledWith(1, expect.objectContaining({ duration: 0 }))
    expect(messageMock).toHaveBeenNthCalledWith(2, expect.objectContaining({ duration: 0 }))
  })

  it('does not create empty messages', () => {
    expect(notify.info('   ')).toBeNull()
    expect(messageMock).not.toHaveBeenCalled()
  })

  it('closes all messages through the shared entry point', () => {
    notify.closeAll()
    expect(messageMock.closeAll).toHaveBeenCalledOnce()
  })
})
