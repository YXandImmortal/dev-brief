<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { onBeforeRouteLeave } from 'vue-router'
import AppAlert from '../components/AppAlert.vue'
import AppButton from '../components/AppButton.vue'
import AppCard from '../components/AppCard.vue'
import AppEmptyState from '../components/AppEmptyState.vue'
import AppField from '../components/AppField.vue'
import AppInput from '../components/AppInput.vue'
import AppTimePicker from '../components/AppTimePicker.vue'
import AppSelect from '../components/AppSelect.vue'
import AppCheckbox from '../components/AppCheckbox.vue'
import AppSwitch from '../components/AppSwitch.vue'
import { formatDateTime } from '../domain/date'
import { getErrorMessage, isStylePreview } from '../services/command'
import { notify } from '../services/noticeService'
import {
  getAutostartEnabled,
  listReminderLogs,
  listReminderRules,
  saveReminderRule,
  sendTestNotification,
  setAutostartEnabled,
} from '../services/settingsService'
import type { ReminderKind, ReminderLog, ReminderRule, WorkdaySettings } from '../types/settings'
import { getWorkdaySettings } from '../services/workdayService'

const previewMode = isStylePreview()
const rules = ref<ReminderRule[]>([])
const workdaySettings = ref<WorkdaySettings | null>(null)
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
const workdaySummary = computed(() => {
  if (!workdaySettings.value) return '正在读取统一工作日设置…'
  const days = workdaySettings.value.weekdays.map((day) => weekdayNames[day - 1]).join('、')
  return `常规工作日：${days || '未设置'}；节假日与加班按日期例外处理。`
})

async function load() {
  loading.value = true
  try {
    const [ruleData, logData, autostartEnabled, workdayData] = await Promise.all([
      listReminderRules(),
      listReminderLogs(),
      getAutostartEnabled(),
      getWorkdaySettings(),
    ])
    workdaySettings.value = workdayData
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
    notify.success(successMessage.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
  } finally {
    savingKind.value = null
  }
}

async function toggleAutostart(enabled: boolean) {
  try {
    autostart.value = await setAutostartEnabled(enabled)
    successMessage.value = previewMode
      ? '样式预览：仅切换开机启动外观，未修改系统启动项。'
      : enabled
        ? '已启用当前用户开机启动。'
        : '已关闭开机启动。'
    notify.success(successMessage.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
  }
}

async function testNotification() {
  testing.value = true
  errorMessage.value = ''
  try {
    const result = await sendTestNotification()
    successMessage.value = result.message
    notify.success(successMessage.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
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
    <AppAlert
      v-if="errorMessage"
      tone="error"
      :message="errorMessage"
    />
    <AppAlert
      v-if="successMessage"
      tone="success"
      :message="successMessage"
    />
    <AppEmptyState
      v-if="loading"
      description="正在读取提醒规则…"
    />

    <template v-else>
      <AppCard
        title="常驻与启动"
        description="关闭主窗口会最小化到托盘，托盘菜单提供“退出 DevBrief”。"
      >
        <AppSwitch
          :model-value="autostart"
          class="checkbox-field"
          @update:model-value="toggleAutostart"
        >
          开机时以当前用户启动 DevBrief
        </AppSwitch>
        <div class="form-actions">
          <AppButton
            :loading="testing"
            @click="testNotification"
          >
            {{ testing ? '正在发送…' : '发送测试通知' }}
          </AppButton>
        </div>
        <p class="muted-text">
          休眠、睡眠或应用未运行造成的当天/当周错过提醒，将在下次检查时按补提醒规则处理。
        </p>
      </AppCard>

      <AppCard
        v-for="rule in rules"
        :key="rule.kind"
        :title="kindLabels[rule.kind]"
        :description="rule.kind === 'daily' ? '按工作日和下班时间提前提醒。' : '按独立每周截止日和提前量提醒。'"
      >
        <template #actions>
          <AppSwitch
            v-model="rule.enabled"
            class="switch-label"
            size="small"
          >
            {{ rule.enabled ? '启用' : '停用' }}
          </AppSwitch>
        </template>
        <div class="reminder-form">
          <div
            v-if="rule.kind === 'daily'"
            class="workday-summary"
          >
            <span>{{ workdaySummary }}</span>
            <RouterLink
              class="text-button"
              to="/workdays"
            >管理统一工作日</RouterLink>
          </div>
          <AppField
            v-else
            :for="`${rule.kind}-weekday`"
            label="每周截止日"
          >
            <AppSelect
              :id="`${rule.kind}-weekday`"
              v-model.number="rule.weekdays[0]"
            >
              <el-option
                v-for="(_, index) in weekdayNames"
                :key="index"
                :value="index + 1"
                :label="weekdayNames[index]"
              >
                {{ weekdayNames[index] }}
              </el-option>
            </AppSelect>
          </AppField>
          <AppField
            :for="`${rule.kind}-time`"
            :label="rule.kind === 'daily' ? '下班时间' : '截止时间'"
          >
            <AppTimePicker
              :id="`${rule.kind}-time`"
              v-model="rule.timeOfDay"
              required
            />
          </AppField>
          <AppField
            :for="`${rule.kind}-advance`"
            label="提前量（分钟）"
          >
            <AppInput
              :id="`${rule.kind}-advance`"
              v-model.number="rule.advanceMinutes"
              type="number"
              min="0"
              max="1440"
              required
            />
          </AppField>
          <AppCheckbox
            v-model="rule.catchUp"
            class="checkbox-field"
          >
            允许启动或唤醒后的补提醒
          </AppCheckbox>
        </div>
        <div class="form-actions">
          <AppButton
            variant="primary"
            :loading="savingKind === rule.kind"
            :disabled="savingKind !== null && savingKind !== rule.kind"
            @click="save(rule)"
          >
            {{ savingKind === rule.kind ? '保存中…' : `保存${kindLabels[rule.kind]}` }}
          </AppButton>
        </div>
      </AppCard>

      <AppCard
        title="最近提醒记录"
        description="计划触发时间去重；已归档、关闭补提醒等情况也会留下跳过记录。"
      >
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
        <AppEmptyState
          v-else
          description="暂无提醒记录。"
        />
      </AppCard>
    </template>
  </div>
</template>
