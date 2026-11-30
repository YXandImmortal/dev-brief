<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { isTauri } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { isStylePreview } from './services/command'
import { notify } from './services/noticeService'
import { consumeRestoreNotice, formatRestoreNotice, saveRestoreNotice } from './services/restoreNoticeService'
import type { OperationResult } from './types/settings'
import { getPreviewScenario, setPreviewScenario, type PreviewScenario } from './preview/mode'
import brandMarkUrl from './assets/sidebar/brand-mark.svg'

import AppLink from './components/AppLink.vue'
import SidebarIcon from './components/SidebarIcon.vue'
import AppSelect from './components/AppSelect.vue'
import zhCn from 'element-plus/es/locale/lang/zh-cn'

const router = useRouter()
const preview = ref(isStylePreview())
const scenario = ref<PreviewScenario>(getPreviewScenario())
const navigation = [
  { to: '/', label: '今日工作台', icon: 'today' },
  { to: '/daily-history', label: '日报历史', icon: 'dailyHistory' },
  { to: '/weekly', label: '周报生成与历史', icon: 'weekly' },
  { to: '/repositories', label: '仓库和作者', icon: 'repositories' },
  { to: '/model', label: '模型与提示词', icon: 'model' },
  { to: '/workdays', label: '工作日设置', icon: 'workdays' },
  { to: '/reminders', label: '提醒设置', icon: 'reminders' },
  { to: '/data', label: '数据与通用设置', icon: 'data' },
]
const unlisteners: UnlistenFn[] = []

interface ReminderOpenPayload {
  kind: 'daily' | 'company' | 'school'
  period: string
}

onMounted(async () => {
  const restoredMessage = consumeRestoreNotice()
  await router.isReady()
  if (restoredMessage) notify.success(restoredMessage, { persistent: true })
  if (!isTauri()) return
  unlisteners.push(
    await listen<ReminderOpenPayload>('reminder-open', (event) => {
      const { kind, period } = event.payload
      if (kind === 'daily') {
        void router.push({ path: '/', query: { date: period } })
      } else {
        void router.push({ path: '/weekly', query: { kind, week: period } })
      }
    }),
  )
  unlisteners.push(await listen<OperationResult>('database-restored', (event) => {
    if (!saveRestoreNotice(event.payload)) {
      notify.success(formatRestoreNotice(event.payload), { persistent: true })
    }
    window.location.reload()
  }))
})

onBeforeUnmount(() => unlisteners.forEach((unlisten) => unlisten()))
</script>

<template>
  <el-config-provider :locale="zhCn">
    <div class="app-layout">
      <aside class="sidebar">
        <div class="sidebar-brand">
          <div
            class="brand-mark"
            aria-hidden="true"
          >
            <img
              :src="brandMarkUrl"
              alt=""
            >
          </div>
          <div><h1>DevBrief</h1><p>工作报告助手</p></div>
        </div>
        <nav
          class="main-nav"
          aria-label="主导航"
        >
          <RouterLink
            v-for="item in navigation"
            :key="item.to"
            :to="item.to"
            class="nav-link"
          >
            <span
              class="nav-icon"
              aria-hidden="true"
            ><SidebarIcon :name="item.icon" /></span>{{ item.label }}
          </RouterLink>
        </nav>
        <div class="sidebar-footer">
          <AppLink href="https://github.com/YXandImmortal/">
            by YXandImmortal
          </AppLink><strong>v0.2.1</strong>
        </div>
      </aside>
      <main class="main-content">
        <div
          v-if="preview"
          class="preview-banner"
          role="status"
        >
          <div><strong>样式预览</strong><span>虚构数据 · 不写入本机 · 桌面专属能力请使用 Tauri 验证</span></div>
          <label>场景
            <AppSelect
              v-model="scenario"
              size="small"
              aria-label="预览场景"
              @change="setPreviewScenario(scenario)"
            >
              <el-option
                v-for="item in [
                  { value: 'default', label: '默认数据' },
                  { value: 'empty', label: '空白状态' },
                  { value: 'long', label: '长文本' },
                  { value: 'error', label: '错误场景' },
                  { value: 'rest', label: '休息日' },
                ]"
                :key="item.value"
                :value="item.value"
                :label="item.label"
              />
            </AppSelect>
          </label>
        </div>
        <RouterView />
      </main>
    </div>
  </el-config-provider>
</template>
