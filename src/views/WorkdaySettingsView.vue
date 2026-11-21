<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { onBeforeRouteLeave } from 'vue-router'
import { getErrorMessage } from '../services/command'
import {
  deleteWorkdayOverride,
  getWorkdaySettings,
  saveWorkdayWeekdays,
  upsertWorkdayOverride,
} from '../services/workdayService'
import type { WorkdayOverride, WorkdaySettings } from '../types/settings'

const settings = ref<WorkdaySettings | null>(null)
const originalWeekdays = ref('[]')
const loading = ref(true)
const saving = ref(false)
const errorMessage = ref('')
const successMessage = ref('')
const form = ref({ date: '', kind: 'overtime' as 'holiday' | 'overtime', reason: '' })
const weekdayNames = ['周一', '周二', '周三', '周四', '周五', '周六', '周日']
const hasUnsavedChanges = computed(
  () =>
    JSON.stringify(settings.value?.weekdays || []) !== originalWeekdays.value ||
    !!form.value.date ||
    !!form.value.reason.trim(),
)

async function load() {
  loading.value = true
  errorMessage.value = ''
  try {
    settings.value = await getWorkdaySettings()
    originalWeekdays.value = JSON.stringify(settings.value.weekdays)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    loading.value = false
  }
}

function toggleWeekday(weekday: number, checked: boolean) {
  if (!settings.value) return
  settings.value.weekdays = checked
    ? [...new Set([...settings.value.weekdays, weekday])].sort()
    : settings.value.weekdays.filter((item) => item !== weekday)
}

async function saveWeekdays() {
  if (!settings.value) return
  saving.value = true
  errorMessage.value = ''
  try {
    await saveWorkdayWeekdays(settings.value.weekdays)
    originalWeekdays.value = JSON.stringify(settings.value.weekdays)
    successMessage.value = '常规工作日已保存，工作台、周报和提醒将同步使用。'
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    saving.value = false
  }
}

async function submitOverride() {
  if (!form.value.date) {
    errorMessage.value = '请选择例外日期。'
    return
  }
  saving.value = true
  errorMessage.value = ''
  successMessage.value = ''
  try {
    await upsertWorkdayOverride(form.value)
    successMessage.value = form.value.kind === 'overtime' ? '临时加班已保存。' : '节假日/调休已保存。'
    form.value = { date: '', kind: form.value.kind, reason: '' }
    await load()
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    saving.value = false
  }
}

async function removeOverride(item: WorkdayOverride) {
  const label = item.kind === 'overtime' ? '临时加班' : '节假日/调休'
  if (!window.confirm(`确定删除 ${item.date} 的${label}标记吗？`)) return
  saving.value = true
  errorMessage.value = ''
  try {
    await deleteWorkdayOverride(item.id)
    successMessage.value = '日期例外已删除。'
    await load()
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    saving.value = false
  }
}

onBeforeRouteLeave(() => {
  return !hasUnsavedChanges.value || window.confirm('工作日设置有未保存修改，确定离开吗？')
})

onMounted(load)
</script>

<template>
  <div class="settings-page">
    <header class="page-header">
      <div>
        <p class="eyebrow">
          统一工作日设置
        </p>
        <h2>工作日与日期例外</h2>
        <p>常规工作日、节假日和临时加班由同一服务提供给工作台、周报与提醒。</p>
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
      正在读取工作日设置…
    </div>

    <template v-else-if="settings">
      <section class="settings-card">
        <div class="card-heading">
          <div><h3>常规工作日</h3><p>默认按周一至周五处理；修改后只影响日期判断，不自动生成工作内容。</p></div>
          <button
            class="primary-button"
            type="button"
            :disabled="saving || !settings.weekdays.length"
            @click="saveWeekdays"
          >
            保存常规工作日
          </button>
        </div>
        <div class="weekday-settings">
          <label
            v-for="(_, index) in weekdayNames"
            :key="index"
            class="checkbox-field"
          >
            <input
              type="checkbox"
              :checked="settings.weekdays.includes(index + 1)"
              @change="toggleWeekday(index + 1, ($event.target as HTMLInputElement).checked)"
            >{{ weekdayNames[index] }}
          </label>
        </div>
      </section>

      <section class="settings-card">
        <div class="card-heading">
          <div><h3>添加日期例外</h3><p>节假日/调休优先于常规工作日；临时加班只作用于所选日期。</p></div>
        </div>
        <form
          class="form-grid three-columns"
          @submit.prevent="submitOverride"
        >
          <label class="form-field"><span>日期</span><input
            v-model="form.date"
            type="date"
            required
          ></label>
          <label class="form-field">
            <span>例外类型</span>
            <select v-model="form.kind">
              <option value="overtime">临时加班</option>
              <option value="holiday">节假日/调休</option>
            </select>
          </label>
          <label class="form-field"><span>原因（可选）</span><input
            v-model="form.reason"
            type="text"
            maxlength="200"
            placeholder="例如 项目验证、法定节假日"
          ></label>
          <div class="form-actions full-width">
            <button
              class="primary-button"
              type="submit"
              :disabled="saving"
            >
              保存日期例外
            </button>
          </div>
        </form>
      </section>

      <section class="settings-card">
        <div class="card-heading">
          <div><h3>日期例外记录</h3><p>删除只移除对应日期的标记，不影响其他日期和报告内容。</p></div><span class="count-badge">{{ settings.overrides.length }} 条</span>
        </div>
        <div
          v-if="settings.overrides.length"
          class="record-list"
        >
          <article
            v-for="item in settings.overrides"
            :key="item.id"
            class="record-row"
          >
            <div class="record-main">
              <strong>{{ item.date }} · {{ item.kind === 'overtime' ? '临时加班' : '节假日/调休' }}</strong>
              <span>{{ item.reason || '未填写原因' }}</span>
            </div>
            <span
              class="status-tag"
              :class="item.kind === 'overtime' ? 'archived' : 'draft'"
            >{{ item.kind === 'overtime' ? '按工作日' : '按休息日' }}</span>
            <button
              class="text-button danger-text"
              type="button"
              :disabled="saving"
              @click="removeOverride(item)"
            >
              删除
            </button>
          </article>
        </div>
        <p
          v-else
          class="empty-text"
        >
          暂无日期例外。需要调休或临时加班时，可在上方添加。
        </p>
      </section>
    </template>
  </div>
</template>
