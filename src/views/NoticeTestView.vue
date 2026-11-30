<script setup lang="ts">
import { nextTick, ref } from 'vue'
import AppAlert from '../components/AppAlert.vue'
import AppBadge from '../components/AppBadge.vue'
import AppButton from '../components/AppButton.vue'
import AppCard from '../components/AppCard.vue'
import AppEmptyState from '../components/AppEmptyState.vue'
import AppField from '../components/AppField.vue'
import AppModal from '../components/AppModal.vue'
import AppTextarea from '../components/AppTextarea.vue'
import { notify } from '../services/noticeService'

const topNotice = ref('')
const topTone = ref<'success' | 'error'>('success')
const inlineNotice = ref('')
const modalNotice = ref('')
const modalOpen = ref(false)
const sampleDraft = ref('这里是用于布局测试的虚构日报内容，不会保存到数据库。')
const eventLog = ref<{ id: number; text: string }[]>([])
let eventId = 0
const topAlertAnchor = ref<HTMLElement | null>(null)
const topActionRef = ref<HTMLElement | null>(null)
const inlineResultRef = ref<HTMLElement | null>(null)

function record(message: string) {
  const time = new Date().toLocaleTimeString('zh-CN', { hour12: false })
  eventLog.value = [{ id: ++eventId, text: `${time} · ${message}` }, ...eventLog.value].slice(0, 8)
}

function showTopNotice() {
  topTone.value = 'success'
  topNotice.value = '草稿已生成并保存，请核对事实、编辑后主动归档。'
  record('已写入页面顶部成功提示，未自动滚动页面')
}

function scrollToTopAction() {
  topActionRef.value?.scrollIntoView({ behavior: 'smooth', block: 'center' })
}

function revealTopNotice() {
  topAlertAnchor.value?.scrollIntoView({ behavior: 'smooth', block: 'start' })
}

function showInlineNotice() {
  inlineNotice.value = '摘要草稿已生成并保存，请编辑核对后主动确认纳入日报。'
  record('已在操作按钮下方显示成功提示')
}

async function showInlineNoticeAndFocus() {
  showInlineNotice()
  await nextTick()
  inlineResultRef.value?.focus()
}

function openModal() {
  modalNotice.value = ''
  modalOpen.value = true
  record('已打开模拟 AI 调用弹窗')
}

function showModalErrorAtTop() {
  topTone.value = 'error'
  topNotice.value = '模拟 DeepSeek 调用失败：请检查网络连接后重试。'
  modalNotice.value = ''
  record('仅写入页面顶部错误提示，弹窗保持打开')
}

function showModalErrorInside() {
  modalNotice.value = '模拟 DeepSeek 调用失败：当前输入和草稿已保留，可以重试。'
  record('已在弹窗内部显示错误提示')
}

function showModalSuccessInline() {
  modalOpen.value = false
  inlineNotice.value = '摘要草稿已生成并保存，请编辑核对后主动确认纳入日报。'
  record('已关闭弹窗，并在操作区显示成功提示')
}

function showFloatingSuccess() {
  notify.success('普通操作已成功完成。')
  record('已触发 4000ms 普通成功浮层')
}

function showFloatingPersistent() {
  notify.success('AI 草稿已生成，请审核后归档。', { persistent: true })
  record('已触发持续 AI 成功浮层')
}

function showFloatingError() {
  notify.error('模拟 DeepSeek 调用失败：当前输入和草稿已保留。')
  record('已触发持续错误浮层')
}

function showRepeatedFloating() {
  for (let index = 0; index < 3; index += 1) notify.success('重复提示合并测试。', { persistent: true })
  record('连续触发三次相同浮层，应合并并显示次数')
}

function showFloatingStack() {
  notify.success('堆叠中的成功提示。', { persistent: true })
  notify.warning('堆叠中的警告提示。', { persistent: true })
  notify.error('堆叠中的持续错误提示。')
  record('已触发成功、警告和错误堆叠')
}

function closeFloating() {
  notify.closeAll()
  record('已关闭全部浮层')
}

function clearNotices() {
  topNotice.value = ''
  inlineNotice.value = ''
  modalNotice.value = ''
  notify.closeAll()
  record('已清空所有提示，保留操作日志')
}
</script>

<template>
  <div class="settings-page notice-test-page">
    <header class="page-header">
      <div>
        <p class="eyebrow">
          开发诊断
        </p>
        <h2>提示显示测试</h2>
        <p>仅修改当前页面内存，不调用 DeepSeek，不读取或修改报告、文档及数据库。</p>
      </div>
      <AppBadge tone="brand">
        本地 UI 测试
      </AppBadge>
    </header>

    <div ref="topAlertAnchor">
      <AppAlert
        v-if="topNotice"
        :tone="topTone"
        :message="topNotice"
      />
    </div>

    <AppCard
      title="场景 A：提示位于页面顶部"
      description="复现现有生成逻辑：结果写入页面上方，用户仍停留在下方编辑区。"
    >
      <ol class="notice-test-steps">
        <li>先点击“定位到操作区”，让顶部离开当前视野。</li>
        <li>点击“触发顶部成功提示”，观察当前位置是否能看到反馈。</li>
        <li>点击“返回提示位置”，确认 AppAlert 是否实际渲染。</li>
      </ol>
      <AppField
        for="notice-test-draft"
        label="模拟日报草稿"
        help="虚构内容，仅用于形成编辑器与页面顶部之间的滚动距离。"
      >
        <AppTextarea
          id="notice-test-draft"
          v-model="sampleDraft"
          rows="8"
        />
      </AppField>
      <div
        ref="topActionRef"
        class="notice-test-actions"
      >
        <AppButton @click="scrollToTopAction">
          1. 定位到操作区
        </AppButton>
        <AppButton
          variant="primary"
          @click="showTopNotice"
        >
          2. 触发顶部成功提示
        </AppButton>
        <AppButton @click="revealTopNotice">
          3. 返回提示位置
        </AppButton>
      </div>
      <p class="notice-test-state">
        顶部提示状态：<strong>{{ topNotice ? '已赋值，未自动清除' : '未赋值' }}</strong>
      </p>
    </AppCard>

    <AppCard
      title="场景 B：提示位于操作区"
      description="使用同一个 AppAlert 和摘要成功文案，但将提示放到操作按钮附近。"
    >
      <div class="notice-test-actions">
        <AppButton
          variant="primary"
          @click="showInlineNotice"
        >
          仅在按钮下方提示
        </AppButton>
        <AppButton @click="showInlineNoticeAndFocus">
          提示并聚焦结果区域
        </AppButton>
      </div>
      <div
        v-if="inlineNotice"
        ref="inlineResultRef"
        class="notice-test-inline-result"
        tabindex="-1"
      >
        <AppAlert
          tone="success"
          :message="inlineNotice"
        />
      </div>
      <p class="notice-test-state">
        就近提示状态：<strong>{{ inlineNotice ? '已赋值，未自动清除' : '未赋值' }}</strong>
      </p>
    </AppCard>

    <AppCard
      title="场景 C：弹窗内外的失败与成功反馈"
      description="分别验证顶部错误是否被弹窗遮挡、弹窗内错误是否可见，以及关闭弹窗后的成功提示。"
    >
      <AppButton
        variant="primary"
        @click="openModal"
      >
        打开模拟 AI 调用弹窗
      </AppButton>
    </AppCard>

    <AppCard
      title="场景 D：Element Plus Message 全局浮层"
      description="验证普通与持续提示、重复合并、多类型堆叠和统一关闭。原 AppAlert 测试保持不变。"
    >
      <div class="notice-test-actions">
        <AppButton
          variant="primary"
          @click="showFloatingSuccess"
        >
          普通成功浮层
        </AppButton>
        <AppButton @click="showFloatingPersistent">
          持续 AI 成功浮层
        </AppButton>
        <AppButton
          variant="danger"
          @click="showFloatingError"
        >
          持续错误浮层
        </AppButton>
        <AppButton @click="showRepeatedFloating">
          连续重复提示 ×3
        </AppButton>
        <AppButton @click="showFloatingStack">
          多类型堆叠
        </AppButton>
        <AppButton @click="closeFloating">
          关闭全部浮层
        </AppButton>
      </div>
    </AppCard>

    <AppCard title="操作日志与判断方法">
      <template #actions>
        <AppButton @click="clearNotices">
          清空全部提示
        </AppButton>
        <AppButton @click="eventLog = []">
          清空日志
        </AppButton>
      </template>
      <AppEmptyState
        v-if="!eventLog.length"
        description="尚无操作。触发上方场景后，这里会记录实际执行的事件。"
      />
      <ol
        v-else
        class="notice-test-log"
      >
        <li
          v-for="entry in eventLog"
          :key="entry.id"
        >
          {{ entry.text }}
        </li>
      </ol>
      <ul class="notice-test-guide">
        <li>场景 A 返回顶部后可见：说明组件能渲染，问题主要是提示不在视野内。</li>
        <li>场景 B 仍不可见：再检查 AppAlert 样式或组件渲染。</li>
        <li>弹窗内错误不可见：检查弹窗内容、层级或错误赋值流程。</li>
        <li>本页全部正常但实际生成无提示：重点检查实际生成流程是否清空了提示或提前返回。</li>
      </ul>
    </AppCard>

    <AppModal
      :open="modalOpen"
      title="AI 调用结果测试"
      @close="modalOpen = false"
    >
      <p class="notice-test-modal-note">
        以下按钮只改变提示状态，不发送网络请求。可分别观察顶部与弹窗内的反馈。
      </p>
      <AppAlert
        v-if="modalNotice"
        tone="error"
        :message="modalNotice"
      />
      <div class="notice-test-modal-actions">
        <AppButton
          variant="danger"
          @click="showModalErrorAtTop"
        >
          失败：仅写入页面顶部提示
        </AppButton>
        <AppButton
          variant="danger"
          @click="showModalErrorInside"
        >
          失败：在弹窗内显示提示
        </AppButton>
        <AppButton
          variant="danger"
          @click="showFloatingError"
        >
          失败：显示全局浮层
        </AppButton>
        <AppButton
          variant="primary"
          @click="showModalSuccessInline"
        >
          成功：关闭弹窗并就近提示
        </AppButton>
      </div>
      <template #actions>
        <AppButton @click="modalOpen = false">
          关闭弹窗
        </AppButton>
      </template>
    </AppModal>
  </div>
</template>
