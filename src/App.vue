<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { isTauri } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { isStylePreview } from './services/command'
import { getPreviewScenario, setPreviewScenario, type PreviewScenario } from './preview/mode'
import brandMarkUrl from './assets/sidebar/brand-mark.svg'

const iconUrls: Record<string, string> = {
  today: new URL('./assets/sidebar/menu/today.svg', import.meta.url).href,
  dailyHistory: new URL('./assets/sidebar/menu/daily-history.svg', import.meta.url).href,
  weekly: new URL('./assets/sidebar/menu/weekly.svg', import.meta.url).href,
  repositories: new URL('./assets/sidebar/menu/repositories.svg', import.meta.url).href,
  model: new URL('./assets/sidebar/menu/model.svg', import.meta.url).href,
  workdays: new URL('./assets/sidebar/menu/workdays.svg', import.meta.url).href,
  reminders: new URL('./assets/sidebar/menu/reminders.svg', import.meta.url).href,
  data: new URL('./assets/sidebar/menu/data.svg', import.meta.url).href,
}

const router = useRouter()
const preview = isStylePreview()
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
  unlisteners.push(await listen('database-restored', () => window.location.reload()))
})

onBeforeUnmount(() => unlisteners.forEach((unlisten) => unlisten()))
</script>

<template>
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
          ><img
            :src="iconUrls[item.icon]"
            alt=""
          ></span>{{ item.label }}
        </RouterLink>
      </nav>
      <div class="sidebar-footer">
        <span>本地优先 · 人工审核</span><strong>v0.1.1</strong>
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
          <select
            v-model="scenario"
            aria-label="预览场景"
            @change="setPreviewScenario(scenario)"
          >
            <option value="default">默认数据</option>
            <option value="empty">空白状态</option>
            <option value="long">长文本</option>
            <option value="error">错误场景</option>
            <option value="rest">休息日</option>
          </select>
        </label>
      </div>
      <RouterView />
    </main>
  </div>
</template>
