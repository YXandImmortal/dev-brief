<script setup lang="ts">
import { onBeforeUnmount, onMounted } from 'vue'
import { useRouter } from 'vue-router'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

const router = useRouter()
const navigation = [
  { to: '/', label: '今日工作台', icon: '今' },
  { to: '/daily-history', label: '日报历史', icon: '历' },
  { to: '/weekly', label: '周报生成与历史', icon: '周' },
  { to: '/repositories', label: '仓库和作者', icon: '仓' },
  { to: '/model', label: '模型与提示词', icon: '模' },
  { to: '/reminders', label: '提醒设置', icon: '醒' },
  { to: '/data', label: '数据与通用设置', icon: '数' },
]
const unlisteners: UnlistenFn[] = []

interface ReminderOpenPayload {
  kind: 'daily' | 'company' | 'school'
  period: string
}

onMounted(async () => {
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
          DB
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
          >{{ item.icon }}</span>{{ item.label }}
        </RouterLink>
      </nav>
      <div class="sidebar-footer">
        <span>本地优先 · 人工审核</span><strong>v0.0.1</strong>
      </div>
    </aside>
    <main class="main-content">
      <RouterView />
    </main>
  </div>
</template>
