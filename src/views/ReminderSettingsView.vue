<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { onBeforeRouteLeave } from 'vue-router'
import { formatDateTime } from '../domain/date'
import { getErrorMessage, isStylePreview } from '../services/command'
import {
  getAutostartEnabled,
  listReminderLogs,
  listReminderRules,
  saveReminderRule,
  sendTestNotification,
  setAutostartEnabled,
} from '../services/settingsService'
import type { ReminderKind, ReminderLog, ReminderRule } from '../types/settings'

const previewMode = isStylePreview()
const rules = ref<ReminderRule[]>([])
const logs = ref<ReminderLog[]>([])
const autostart = ref(false)
const loading = ref(true)
const savingKind = ref<ReminderKind | null>(null)
const testing = ref(false)
const errorMessage = ref('')
const successMessage = ref('')
const originalRules = ref('[]')
const hasUnsavedRuleChanges = computed(() => JSON.stringify(rules.value) !== originalRules.value)
const weekdayNames = ['周一', '周二', '周三', '周四', '周五', '周六', '周日']
const kindLabels: Record<ReminderKind, string> = {
  daily: '日报提醒',
  company: '公司周报提醒',
  school: '学校周报提醒',
}
const actionLabels = { sent: '按计划提醒', skipped: '已跳过', catch_up: '补提醒', failed: '失败' }

async function load() {
  loading.value = true
  try {
    const [ruleData, logData, autostartEnabled] = await Promise.all([
      listReminderRules(),
      listReminderLogs(),
      getAutostartEnabled(),
    ])
    rules.value = ruleData
    originalRules.value = JSON.stringify(ruleData)
    logs.value = logData
    autostart.value = autostartEnabled
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    loading.value = false
  }
}

async function save(rule: ReminderRule) {
  savingKind.value = rule.kind
  errorMessage.value = ''
  try {
    await saveReminderRule({
      kind: rule.kind,
      enabled: rule.enabled,
      weekdays: rule.weekdays,
      timeOfDay: rule.timeOfDay,
      advanceMinutes: rule.advanceMinutes,
      catchUp: rule.catchUp,
    })
    originalRules.value = JSON.stringify(rules.value)
    successMessage.value = `${kindLabels[rule.kind]}已保存，后续计划触发将使用新规则。`
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    savingKind.value = null
  }
}

function toggleWeekday(rule: ReminderRule, weekday: number, checked: boolean) {
  rule.weekdays = checked
    ? [...new Set([...rule.weekdays, weekday])].sort()
    : rule.weekdays.filter((item) => item !== weekday)
}

async function toggleAutostart(event: Event) {
  const enabled = (event.target as HTMLInputElement).checked
  try {
    autostart.value = await setAutostartEnabled(enabled)
    successMessage.value = previewMode
      ? '样式预览：仅切换开机启动外观，未修改系统启动项。'
      : enabled
        ? '已启用当前用户开机启动。'
        : '已关闭开机启动。'
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  }
}

async function testNotification() {
  testing.value = true
  errorMessage.value = ''
  try {
    const result = await sendTestNotification()
    successMessage.value = result.message
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    testing.value = false
  }
}

onBeforeRouteLeave(() => {
  return !hasUnsavedRuleChanges.value || window.confirm('提醒规则有未保存修改，确定离开吗？')
})

onMounted(load)
</script>

<template>
  <div class="settings-page">
    <header class="page-header">
      <div>
        <p class="eyebrow">
          截止提醒
        </p><h2>提醒与 Windows 行为</h2><p>三类规则独立计算和去重；完全退出后不再提供本地通知。</p>
      </div>
    </header>
    <div
      v-if="errorMessage"
      class="message error-message"
      role="alert"
    >
      {{ errorMessage }}
    </div>
    <div
      v-if="successMessage"
      class="message success-message"
      role="status"
    >
      {{ successMessage }}
    </div>
    <div
      v-if="loading"
      class="state-panel"
    >
      正在读取提醒规则…
    </div>

    <template v-else>
      <section class="settings-card">
        <div class="card-heading">
          <div><h3>常驻与启动</h3><p>关闭主窗口会最小化到托盘，托盘菜单提供“退出 DevBrief”。</p></div>
        </div>
        <label class="checkbox-field"><input
          type="checkbox"
          :checked="autostart"
          @change="toggleAutostart"
        >开机时以当前用户启动 DevBrief</label>
        <div class="form-actions">
          <button
            class="secondary-button"
            type="button"
            :disabled="testing"
            @click="testNotification"
          >
            {{ testing ? '正在发送…' : '发送测试通知' }}
          </button>
        </div>
        <p class="muted-text">
          休眠、睡眠或应用未运行造成的当天/当周错过提醒，将在下次检查时按补提醒规则处理。
        </p>
      </section>

      <section
        v-for="rule in rules"
        :key="rule.kind"
        class="settings-card"
      >
        <div class="card-heading">
          <div><h3>{{ kindLabels[rule.kind] }}</h3><p>{{ rule.kind === 'daily' ? '按工作日和下班时间提前提醒。' : '按独立每周截止日和提前量提醒。' }}</p></div>
          <label class="switch-label"><input
            v-model="rule.enabled"
            type="checkbox"
          >{{ rule.enabled ? '启用' : '停用' }}</label>
        </div>
        <div class="reminder-form">
          <div
            v-if="rule.kind === 'daily'"
            class="weekday-selector"
          >
            <span>工作日</span>
            <label
              v-for="(_, index) in weekdayNames"
              :key="index"
              class="checkbox-field"
            >
              <input
                type="checkbox"
                :checked="rule.weekdays.includes(index + 1)"
                @change="toggleWeekday(rule, index + 1, ($event.target as HTMLInputElement).checked)"
              >{{ weekdayNames[index] }}
            </label>
          </div>
          <label
            v-else
            class="form-field"
          >
            <span>每周截止日</span>
            <select v-model.number="rule.weekdays[0]">
              <option
                v-for="(_, index) in weekdayNames"
                :key="index"
                :value="index + 1"
              >{{ weekdayNames[index] }}</option>
            </select>
          </label>
          <label class="form-field"><span>{{ rule.kind === 'daily' ? '下班时间' : '截止时间' }}</span><input
            v-model="rule.timeOfDay"
            type="time"
            required
          ></label>
          <label class="form-field"><span>提前量（分钟）</span><input
            v-model.number="rule.advanceMinutes"
            type="number"
            min="0"
            max="1440"
            required
          ></label>
          <label class="checkbox-field"><input
            v-model="rule.catchUp"
            type="checkbox"
          >允许启动或唤醒后的补提醒</label>
        </div>
        <div class="form-actions">
          <button
            class="primary-button"
            type="button"
            :disabled="savingKind !== null"
            @click="save(rule)"
          >
            {{ savingKind === rule.kind ? '保存中…' : `保存${kindLabels[rule.kind]}` }}
          </button>
        </div>
      </section>

      <section class="settings-card">
        <div class="card-heading">
          <div><h3>最近提醒记录</h3><p>计划触发时间去重；已归档、关闭补提醒等情况也会留下跳过记录。</p></div>
        </div>
        <div
          v-if="logs.length"
          class="record-list"
        >
          <div
            v-for="log in logs"
            :key="log.id"
            class="record-row"
          >
            <div class="record-main">
              <strong>{{ kindLabels[log.ruleKind] }} · {{ actionLabels[log.action] }}</strong><span>{{ log.targetPeriod }} · {{ log.detail }}</span>
            </div>
            <time class="muted-text">{{ formatDateTime(log.createdAt) }}</time>
          </div>
        </div>
        <p
          v-else
          class="empty-text"
        >
          暂无提醒记录。
        </p>
      </section>
    </template>
  </div>
</template>
