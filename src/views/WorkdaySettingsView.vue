<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { onBeforeRouteLeave } from 'vue-router'
import AppAlert from '../components/AppAlert.vue'
import AppBadge from '../components/AppBadge.vue'
import AppButton from '../components/AppButton.vue'
import AppCard from '../components/AppCard.vue'
import AppEmptyState from '../components/AppEmptyState.vue'
import AppField from '../components/AppField.vue'
import AppInput from '../components/AppInput.vue'
import AppDatePicker from '../components/AppDatePicker.vue'
import AppSelect from '../components/AppSelect.vue'
import AppCheckbox from '../components/AppCheckbox.vue'
import { getErrorMessage } from '../services/command'
import { notify } from '../services/noticeService'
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
    notify.success(successMessage.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
  } finally {
    saving.value = false
  }
}

async function submitOverride() {
  if (!form.value.date) {
    errorMessage.value = '请选择例外日期。'
    notify.error(errorMessage.value)
    return
  }
  saving.value = true
  errorMessage.value = ''
  successMessage.value = ''
  try {
    await upsertWorkdayOverride(form.value)
    successMessage.value = form.value.kind === 'overtime' ? '临时加班已保存。' : '节假日/调休已保存。'
    notify.success(successMessage.value)
    form.value = { date: '', kind: form.value.kind, reason: '' }
    await load()
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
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
    notify.success(successMessage.value)
    await load()
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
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
      description="正在读取工作日设置…"
    />

    <template v-else-if="settings">
      <AppCard
        title="常规工作日"
        description="默认按周一至周五处理；修改后只影响日期判断，不自动生成工作内容。"
      >
        <template #actions>
          <AppButton
            variant="primary"
            :loading="saving"
            :disabled="!settings.weekdays.length"
            @click="saveWeekdays"
          >
            保存常规工作日
          </AppButton>
        </template>
        <div class="weekday-settings">
          <AppCheckbox
            v-for="(_, index) in weekdayNames"
            :key="index"
            class="checkbox-field"
            size="small"
            :model-value="settings.weekdays.includes(index + 1)"
            @update:model-value="toggleWeekday(index + 1, $event)"
          >
            {{ weekdayNames[index] }}
          </AppCheckbox>
        </div>
      </AppCard>

      <AppCard
        title="添加日期例外"
        description="节假日/调休优先于常规工作日；临时加班只作用于所选日期。"
      >
        <form
          class="form-grid three-columns workday-override-form"
          @submit.prevent="submitOverride"
        >
          <AppField
            for="override-date"
            label="日期"
          >
            <AppDatePicker
              id="override-date"
              v-model="form.date"
              type="date"
              required
            />
          </AppField>
          <AppField
            for="override-kind"
            label="例外类型"
          >
            <AppSelect
              id="override-kind"
              v-model="form.kind"
            >
              <el-option
                value="overtime"
                label="临时加班"
              />
              <el-option
                value="holiday"
                label="节假日/调休"
              />
            </AppSelect>
          </AppField>
          <AppField
            for="override-reason"
            label="原因（可选）"
          >
            <AppInput
              id="override-reason"
              v-model="form.reason"
              type="text"
              maxlength="200"
              placeholder="例如 项目验证、法定节假日"
            />
          </AppField>
          <div class="form-actions full-width">
            <AppButton
              variant="primary"
              type="submit"
              :loading="saving"
            >
              保存日期例外
            </AppButton>
          </div>
        </form>
      </AppCard>

      <AppCard
        title="日期例外记录"
        description="删除只移除对应日期的标记，不影响其他日期和报告内容。"
      >
        <template #actions>
          <AppBadge
            tone="brand"
            size="sm"
          >
            {{ settings.overrides.length }} 条
          </AppBadge>
        </template>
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
            <AppBadge :tone="item.kind === 'overtime' ? 'success' : 'warning'">
              {{ item.kind === 'overtime' ? '按工作日' : '按休息日' }}
            </AppBadge>
            <AppButton
              variant="text"
              class="danger-text"
              :disabled="saving"
              @click="removeOverride(item)"
            >
              删除
            </AppButton>
          </article>
        </div>
        <AppEmptyState
          v-else
          description="暂无日期例外。需要调休或临时加班时，可在上方添加。"
        />
      </AppCard>
    </template>
  </div>
</template>
