<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { onBeforeRouteLeave, useRoute } from 'vue-router'
import AppAlert from '../components/AppAlert.vue'
import AppBadge from '../components/AppBadge.vue'
import AppButton from '../components/AppButton.vue'
import AppCard from '../components/AppCard.vue'
import AppEmptyState from '../components/AppEmptyState.vue'
import AppField from '../components/AppField.vue'
import AppFormRow from '../components/AppFormRow.vue'
import AppDatePicker from '../components/AppDatePicker.vue'
import AppTextarea from '../components/AppTextarea.vue'
import AppCheckbox from '../components/AppCheckbox.vue'
import AppTabs from '../components/AppTabs.vue'
import AppModal from '../components/AppModal.vue'
import { formatDateTime, mondayOfWeek, toLocalDateKey } from '../domain/date'
import { getErrorMessage, isStylePreview } from '../services/command'
import { notify } from '../services/noticeService'
import { listReportVersions } from '../services/reportService'
import { copyText, exportText } from '../services/systemService'
import {
  archiveWeeklyReport,
  generateWeeklyReport,
  getWeeklyCoverage,
  getWeeklyReport,
  getWeeklySelectedDates,
  listWeeklyReports,
  previewWeeklyGeneration,
  saveWeeklyReport,
} from '../services/weeklyService'
import type { ReportVersion } from '../types/report'
import type {
  GenerateWeeklyInput,
  WeeklyCoverageDay,
  WeeklyGenerationPreview,
  WeeklyKind,
  WeeklyReport,
} from '../types/weekly'
import type { AppTabItem } from '../types/ui'

const route = useRoute()
const previewMode = isStylePreview()
const kind = ref<WeeklyKind>('company')
const weekStart = ref(mondayOfWeek(toLocalDateKey(new Date())))
const report = ref<WeeklyReport | null>(null)
const coverage = ref<WeeklyCoverageDay[]>([])
const selectedDates = ref<string[]>([])
const manualInput = ref('')
const nextWeekPlan = ref('')
const content = ref('')
const history = ref<WeeklyReport[]>([])
const loading = ref(true)
const saving = ref(false)
const generating = ref(false)
const archiving = ref(false)
const dirty = ref(false)
const saved = ref(false)
const previewOpen = ref(false)
const preview = ref<WeeklyGenerationPreview | null>(null)
const versionsOpen = ref(false)
const versions = ref<ReportVersion[]>([])
const errorMessage = ref('')
const successMessage = ref('')
let acceptsEdits = false
let editRevision = 0
let saveTimer: ReturnType<typeof setTimeout> | undefined
let generationNotice: ReturnType<typeof notify.success> = null

const weeklyTabs: AppTabItem[] = [
  { value: 'company', label: '公司周报' },
  { value: 'school', label: '学校周报' },
]
const kindLabel = computed(() => (kind.value === 'company' ? '公司周报' : '学校实习周报'))
const canArchive = computed(
  () =>
    report.value?.status === 'draft' &&
    content.value.trim().length > 0 &&
    !dirty.value &&
    !saving.value &&
    !generating.value,
)
const selectedCount = computed(() => selectedDates.value.length)

async function loadHistory() {
  history.value = await listWeeklyReports()
}

async function loadWeekly(announce = false) {
  clearGenerationNotice()
  loading.value = true
  acceptsEdits = false
  errorMessage.value = ''
  try {
    const weekly = await getWeeklyReport(kind.value, weekStart.value)
    const savedDates = weekly.selectionConfigured ? await getWeeklySelectedDates(weekly.id) : undefined
    const days = await getWeeklyCoverage(weekStart.value, savedDates)
    report.value = weekly
    coverage.value = days
    selectedDates.value = days.filter((day) => day.selected).map((day) => day.date)
    manualInput.value = weekly.manualInput
    nextWeekPlan.value = weekly.nextWeekPlan
    content.value = weekly.content
    dirty.value = false
    saved.value = false
    editRevision = 0
    acceptsEdits = true
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    if (announce) notify.error(errorMessage.value)
  } finally {
    loading.value = false
  }
}

async function loadAll() {
  await loadWeekly()
  try {
    await loadHistory()
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  }
}

async function changeKind(nextKind: WeeklyKind) {
  if (kind.value === nextKind) return
  if (dirty.value) await persistWeekly()
  kind.value = nextKind
  await loadWeekly(true)
}

async function changeWeek(value?: string) {
  if (value) weekStart.value = value
  weekStart.value = mondayOfWeek(weekStart.value)
  if (dirty.value) await persistWeekly()
  await loadWeekly(true)
}

function scheduleSave() {
  if (saveTimer) clearTimeout(saveTimer)
  saveTimer = setTimeout(() => void persistWeekly(), 700)
}

async function persistWeekly(announce = false) {
  if (!report.value || saving.value || generating.value || archiving.value) return
  if (saveTimer) clearTimeout(saveTimer)
  saving.value = true
  errorMessage.value = ''
  const revision = editRevision
  try {
    const updated = await saveWeeklyReport({
      kind: kind.value,
      weekStart: weekStart.value,
      manualInput: manualInput.value,
      nextWeekPlan: nextWeekPlan.value,
      content: content.value,
      selectedDates: selectedDates.value,
    })
    report.value = updated
    if (announce) notify.success('周报草稿已保存。')
    if (editRevision === revision) {
      dirty.value = false
      saved.value = true
    }
    await loadHistory()
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    if (announce) notify.error(message)
  } finally {
    saving.value = false
    if (editRevision !== revision && !errorMessage.value) scheduleSave()
  }
}

function toggleDay(day: WeeklyCoverageDay, checked: boolean) {
  if (day.status !== 'archived') return
  selectedDates.value = checked
    ? [...new Set([...selectedDates.value, day.date])]
    : selectedDates.value.filter((date) => date !== day.date)
  day.selected = checked
  day.excluded = !checked
}

function generationInput(allowOverwrite: boolean): GenerateWeeklyInput {
  return {
    kind: kind.value,
    weekStart: weekStart.value,
    selectedDates: selectedDates.value,
    manualInput: manualInput.value,
    nextWeekPlan: nextWeekPlan.value,
    allowOverwrite,
  }
}

async function openPreview() {
  errorMessage.value = ''
  try {
    preview.value = await previewWeeklyGeneration(generationInput(false))
    previewOpen.value = true
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    notify.error(message)
  }
}

function clearGenerationNotice() {
  generationNotice?.close()
  generationNotice = null
}

async function generate() {
  const overwrite = content.value.trim().length > 0
  if (overwrite && !window.confirm('重新生成会将当前周报保存为历史版本，并回到草稿状态。是否继续？')) {
    return
  }
  clearGenerationNotice()
  generating.value = true
  errorMessage.value = ''
  try {
    const generated = await generateWeeklyReport(generationInput(overwrite))
    report.value = generated
    manualInput.value = generated.manualInput
    nextWeekPlan.value = generated.nextWeekPlan
    content.value = generated.content
    dirty.value = false
    saved.value = true
    previewOpen.value = false
    successMessage.value = '周报草稿已生成，请核对并编辑后主动归档。'
    generationNotice = notify.success(`AI ${kindLabel.value}草稿已生成，待审核归档。`, { persistent: true })
    await loadHistory()
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    generationNotice = notify.error(message)
  } finally {
    generating.value = false
  }
}

async function archive() {
  if (!canArchive.value || !report.value) return
  if (!window.confirm('确认已审核周报内容吗？归档仅表示本地审核完成。')) return
  archiving.value = true
  try {
    report.value = await archiveWeeklyReport(kind.value, weekStart.value)
    successMessage.value = `${kindLabel.value}已归档。`
    notify.success(successMessage.value)
    await loadHistory()
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    notify.error(message)
  } finally {
    archiving.value = false
  }
}

async function copyWeekly() {
  try {
    await copyText(content.value)
    successMessage.value = '周报内容已复制到剪贴板。'
    notify.success(successMessage.value)
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    notify.error(message)
  }
}

async function exportWeekly(format: 'txt' | 'md') {
  try {
    const result = await exportText(content.value, `DevBrief-${kindLabel.value}-${weekStart.value}`, format)
    if (result) {
      successMessage.value = `${result.message}${result.path ? ` 文件：${result.path}` : ''}`
      notify.success(successMessage.value)
    }
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    notify.error(message)
  }
}

async function openVersions() {
  if (!report.value) return
  try {
    versions.value = await listReportVersions(kind.value, report.value.id)
    versionsOpen.value = true
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    notify.error(message)
  }
}

function restoreVersion(version: ReportVersion) {
  if (!window.confirm('将选中的历史版本恢复到编辑器吗？当前内容会先通过自动保存保留，但不会自动归档。')) return
  content.value = version.content
  versionsOpen.value = false
  notify.success('已恢复所选历史版本，当前内容仍未归档。')
}

async function openHistory(item: WeeklyReport) {
  kind.value = item.kind
  weekStart.value = item.weekStart
  await loadWeekly(true)
}

watch(
  [manualInput, nextWeekPlan, content, selectedDates],
  () => {
    if (!acceptsEdits) return
    editRevision += 1
    dirty.value = true
    saved.value = false
    successMessage.value = ''
    scheduleSave()
  },
  { flush: 'sync' },
)

watch(
  () => [route.query.kind, route.query.week],
  ([nextKind, nextWeek]) => {
    let changed = false
    if ((nextKind === 'company' || nextKind === 'school') && nextKind !== kind.value) {
      kind.value = nextKind
      changed = true
    }
    if (typeof nextWeek === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(nextWeek)) {
      const normalized = mondayOfWeek(nextWeek)
      if (normalized !== weekStart.value) {
        weekStart.value = normalized
        changed = true
      }
    }
    if (changed) void loadWeekly()
  },
)

onBeforeRouteLeave(async () => {
  if (saveTimer) clearTimeout(saveTimer)
  if (dirty.value) await persistWeekly()
  if (dirty.value) {
    return window.confirm('周报修改尚未成功保存，确定离开吗？未保存内容可能丢失。')
  }
  return true
})

onMounted(() => {
  if (route.query.kind === 'company' || route.query.kind === 'school') kind.value = route.query.kind
  if (typeof route.query.week === 'string') weekStart.value = mondayOfWeek(route.query.week)
  void loadAll()
})

onBeforeUnmount(clearGenerationNotice)
</script>

<template>
  <div class="settings-page weekly-page">
    <header class="page-header">
      <div>
        <p class="eyebrow">
          周报生成与历史
        </p>
        <h2>{{ kindLabel }}</h2>
        <p>仅使用选定且已归档的日报，公司周报和学校周报独立保存。</p>
      </div>
      <AppTabs
        :model-value="kind"
        :items="weeklyTabs"
        label="周报类型"
        :disabled="saving || generating"
        @update:model-value="changeKind($event as WeeklyKind)"
      />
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
      description="正在读取周报及来源覆盖情况…"
    />

    <template v-else>
      <AppCard>
        <div class="card-heading">
          <AppField
            for="week-start"
            label="选择报告周（自动对齐周一）"
            class="week-field"
          >
            <AppDatePicker
              id="week-start"
              v-model="weekStart"
              type="date"
              :disabled="saving || generating"
              @change="changeWeek"
            />
          </AppField>
          <div class="header-actions">
            <AppBadge
              v-if="report?.stale"
              tone="warning"
            >
              源日报已变化
            </AppBadge>
            <AppBadge :tone="report?.status === 'archived' ? 'success' : 'warning'">
              {{ report?.status === 'archived' ? '已归档' : '草稿' }}
            </AppBadge>
          </div>
        </div>
        <p class="muted-text">
          周期：{{ report?.weekStart }} 至 {{ report?.weekEnd }}，已选 {{ selectedCount }} 天归档日报。
        </p>
        <div class="coverage-grid">
          <AppCheckbox
            v-for="day in coverage"
            :key="day.date"
            class="coverage-day"
            :class="[day.status, { 'rest-day': !day.isWorkday, 'overtime-day': day.overrideKind === 'overtime' }]"
            size="small"
            :model-value="day.selected"
            :disabled="day.status !== 'archived' || generating"
            @update:model-value="toggleDay(day, $event)"
          >
            <span>{{ day.date.slice(5) }}</span>
            <strong>{{ day.status === 'archived' ? (day.selected ? '已选' : '已排除') : day.status === 'draft' ? '未归档' : '缺失' }}</strong>
            <small
              v-if="day.overrideKind === 'overtime'"
              class="overtime-label"
            >加班</small>
            <small
              v-else-if="!day.isWorkday"
              class="rest-label"
            >休息日</small>
          </AppCheckbox>
        </div>
      </AppCard>

      <AppCard>
        <div class="weekly-input-grid">
          <AppField
            for="weekly-manual-input"
            label="本周补充（会议、联调、学习、问题处理等）"
          >
            <AppTextarea
              id="weekly-manual-input"
              v-model="manualInput"
              rows="4"
              :disabled="generating"
              placeholder="补充日报未覆盖的事实。"
            />
          </AppField>
          <AppField
            for="next-week-plan"
            label="下周计划（仅采用手工输入）"
            class="weekly-plan"
          >
            <AppTextarea
              id="next-week-plan"
              v-model="nextWeekPlan"
              rows="4"
              :disabled="generating"
              placeholder="填写实际计划；留空时模型不得自行编造。"
            />
          </AppField>
        </div>
        <AppFormRow
          class="generation-bar"
          align="center"
        >
          <p>发送前可检查所选日报、补充内容、计划和模板。</p>
          <AppButton
            variant="primary"
            size="large"
            :disabled="generating || saving"
            @click="openPreview"
          >
            预览并生成{{ kindLabel }}
          </AppButton>
        </AppFormRow>
        <AppField
          for="weekly-content"
          label="周报草稿"
        >
          <AppTextarea
            id="weekly-content"
            v-model="content"
            class="report-editor"
            rows="14"
            :disabled="generating"
            placeholder="可手工填写或生成周报草稿。"
          />
        </AppField>
        <div class="editor-footer">
          <span class="save-state">{{ saving ? '正在保存…' : dirty ? '有未保存修改' : saved ? (previewMode ? '已更新内存预览' : '已保存到本地 SQLite') : '编辑后自动保存' }}</span>
          <div class="header-actions">
            <AppButton
              :disabled="!content.trim()"
              @click="copyWeekly"
            >
              复制
            </AppButton>
            <AppButton
              :disabled="!content.trim()"
              @click="exportWeekly('txt')"
            >
              导出 TXT
            </AppButton>
            <AppButton
              :disabled="!content.trim()"
              @click="exportWeekly('md')"
            >
              导出 MD
            </AppButton>
            <AppButton
              :disabled="!report"
              @click="openVersions"
            >
              历史版本
            </AppButton>
            <AppButton
              :disabled="!dirty"
              :loading="saving"
              @click="persistWeekly(true)"
            >
              立即保存
            </AppButton>
            <AppButton
              variant="primary"
              size="large"
              :disabled="!canArchive"
              :loading="archiving"
              @click="archive"
            >
              {{ archiving ? '归档中…' : report?.status === 'archived' ? '已归档' : '审核并归档' }}
            </AppButton>
          </div>
        </div>
      </AppCard>

      <AppCard
        v-if="report && (report.modelRawOutput || report.inputMaterials !== '{}')"
      >
        <details>
          <summary class="trace-summary">
            查看模型原始输出与本次发送材料
          </summary>
          <h4>模型原始输出</h4>
          <pre class="prompt-preview">{{ report.modelRawOutput || '无模型输出' }}</pre>
          <h4>发送材料</h4>
          <pre class="prompt-preview">{{ report.inputMaterials }}</pre>
        </details>
      </AppCard>

      <AppCard
        title="周报历史"
        description="点击记录可回到对应类型和报告周。"
      >
        <div
          v-if="history.length"
          class="record-list"
        >
          <button
            v-for="item in history"
            :key="item.id"
            class="history-row"
            type="button"
            @click="openHistory(item)"
          >
            <span class="history-title">{{ item.kind === 'company' ? '公司' : '学校' }} · {{ item.weekStart }} 至 {{ item.weekEnd }}</span>
            <span
              v-if="item.stale"
              class="stale-text"
            >源日报已变化</span>
            <span>{{ item.status === 'archived' ? '已归档' : '草稿' }}</span>
            <time>{{ formatDateTime(item.updatedAt) }}</time>
          </button>
        </div>
        <AppEmptyState
          v-else
          description="暂无周报记录。"
        />
      </AppCard>
    </template>

    <AppModal
      :open="previewOpen"
      :title="`发送${kindLabel}生成材料`"
      wide
      @close="previewOpen = false"
    >
      <template v-if="preview">
        <div class="preview-meta">
          <span>模型：<strong>{{ preview.model }}</strong></span><span>模板：<strong>v{{ preview.templateVersion }}</strong></span>
        </div>
        <pre class="prompt-preview">{{ preview.prompt }}</pre>
        <details class="materials-details">
          <summary>结构化材料</summary><pre class="prompt-preview">{{ preview.materials }}</pre>
        </details>
      </template>
      <template #actions>
        <AppButton
          :disabled="generating"
          @click="previewOpen = false"
        >
          取消
        </AppButton>
        <AppButton
          variant="primary"
          :loading="generating"
          @click="generate"
        >
          {{ generating ? '正在生成…' : '确认生成草稿' }}
        </AppButton>
      </template>
    </AppModal>

    <AppModal
      :open="versionsOpen"
      title="历史版本"
      wide
      @close="versionsOpen = false"
    >
      <div
        v-if="versions.length"
        class="version-list"
      >
        <article
          v-for="version in versions"
          :key="version.id"
          class="version-item"
        >
          <div>
            <time>{{ formatDateTime(version.createdAt) }}</time><AppButton
              variant="text"
              @click="restoreVersion(version)"
            >
              恢复到编辑器
            </AppButton>
          </div>
          <pre>{{ version.content }}</pre>
        </article>
      </div>
      <AppEmptyState
        v-else
        description="暂无重新生成前保存的旧稿。"
      />
    </AppModal>
  </div>
</template>
