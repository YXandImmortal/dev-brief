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
import AppInput from '../components/AppInput.vue'
import AppDatePicker from '../components/AppDatePicker.vue'
import AppTextarea from '../components/AppTextarea.vue'
import AppTabs from '../components/AppTabs.vue'
import AppModal from '../components/AppModal.vue'
import CommitPicker from '../components/CommitPicker.vue'
import DocumentPicker from '../components/DocumentPicker.vue'
import UncommittedPicker from '../components/UncommittedPicker.vue'
import { formatDateTime, toLocalDateKey } from '../domain/date'
import { documentsForReport, selectedDocumentSummaryIds } from '../domain/documents'
import { dailyUncommittedSelections, hasSelectedUncommitted, snippetTotals } from '../domain/uncommitted'
import { hasArchivableContent } from '../domain/report'
import { disableFutureLocalDate } from '../domain/picker'
import { getErrorMessage, isStylePreview } from '../services/command'
import { notify } from '../services/noticeService'
import { scanGitCommits } from '../services/gitService'
import {
  archiveDailyReport,
  generateDailyReport,
  getDailyReport,
  listDailyCommits,
  listDailyDocuments,
  previewDailyGeneration,
  saveDailyReport,
} from '../services/reportService'
import type { CommitSnapshot, RepositoryScanResult } from '../types/git'
import type { WorkdayStatus } from '../types/settings'
import { deleteWorkdayOverride, getWorkdayStatus, upsertWorkdayOverride } from '../services/workdayService'
import { listRepositories } from '../services/settingsService'
import { listDocuments } from '../services/documentService'
import { getUncommittedPolicy, getUncommittedSelection, scanUncommittedChanges } from '../services/uncommittedService'
import type { DailyReport, GenerateDailyInput, GenerationPreview } from '../types/report'
import { DEFAULT_UNCOMMITTED_POLICY } from '../types/uncommitted'
import type { UncommittedRepositoryResult } from '../types/uncommitted'
import type { AppTabItem } from '../types/ui'
import type { DocumentItem } from '../types/document'

const route = useRoute()
const previewMode = isStylePreview()

type LoadState = 'loading' | 'ready' | 'error'
type SaveState = 'idle' | 'saving' | 'saved' | 'error'

const reportDate = ref(toLocalDateKey(new Date()))
const workdayStatus = ref<WorkdayStatus | null>(null)
const overtimeReason = ref('')
const workdayBusy = ref(false)
const report = ref<DailyReport | null>(null)
const manualInput = ref('')
const content = ref('')
const commits = ref<CommitSnapshot[]>([])
const repositories = ref<RepositoryScanResult[]>([])
const selectedCommitIds = ref<number[]>([])
type FactTab = 'commits' | 'uncommitted' | 'documents'
const factTab = ref<FactTab>('commits')
const factTabs: AppTabItem[] = [
  { value: 'commits', label: '提交记录', id: 'commits-tab', panelId: 'commits-panel' },
  { value: 'uncommitted', label: '未提交修改', id: 'uncommitted-tab', panelId: 'uncommitted-panel' },
  { value: 'documents', label: '文档材料', id: 'documents-tab', panelId: 'documents-panel' },
]
const documentPickerRef = ref<InstanceType<typeof DocumentPicker> | null>(null)
const documents = ref<DocumentItem[]>([])
const documentBusy = ref(false)
const uncommittedRepositories = ref<UncommittedRepositoryResult[]>([])
const uncommittedPolicy = ref({ ...DEFAULT_UNCOMMITTED_POLICY })
const uncommittedScanning = ref(false)
const uncommittedSelectionBusy = ref(false)
const loadState = ref<LoadState>('loading')
const saveState = ref<SaveState>('idle')
const isDirty = ref(false)
const isSaving = ref(false)
const isArchiving = ref(false)
const scanning = ref(false)
const loadingPreview = ref(false)
const isGenerating = ref(false)
const preview = ref<GenerationPreview | null>(null)
const previewOpen = ref(false)
const errorMessage = ref('')
const successMessage = ref('')

let saveAfterCurrent = false
let editRevision = 0
let acceptsEdits = false
let saveTimer: ReturnType<typeof setTimeout> | undefined
let generationNotice: ReturnType<typeof notify.success> = null

const reportDateText = computed(() =>
  new Intl.DateTimeFormat('zh-CN', {
    year: 'numeric',
    month: 'long',
    day: 'numeric',
    weekday: 'long',
  }).format(new Date(`${reportDate.value}T00:00:00`)),
)
const updatedAtText = computed(() => (report.value ? formatDateTime(report.value.updatedAt) : '—'))
const busy = computed(() =>
  isGenerating.value || isArchiving.value || uncommittedSelectionBusy.value || documentBusy.value,
)
const selectedDocumentCount = computed(() => selectedDocumentSummaryIds(documents.value).length)
const uncommittedSnippetTotals = computed(() => snippetTotals(uncommittedRepositories.value))
const canSave = computed(
  () => loadState.value === 'ready' && isDirty.value && !isSaving.value && !busy.value,
)
const canArchive = computed(
  () =>
    loadState.value === 'ready' &&
    report.value?.status === 'draft' &&
    hasArchivableContent(content.value) &&
    !isDirty.value &&
    !isSaving.value &&
    !busy.value,
)
const saveStateText = computed(() => {
  if (saveState.value === 'saving') return '正在保存到本地…'
  if (saveState.value === 'error') return '保存失败，编辑内容仍保留在当前页面'
  if (isDirty.value) return '有未保存修改'
  if (saveState.value === 'saved') return previewMode ? '已更新内存预览' : '已保存到本地 SQLite'
  return '编辑、勾选变化后将自动保存'
})

function clearSaveTimer() {
  if (saveTimer !== undefined) {
    clearTimeout(saveTimer)
    saveTimer = undefined
  }
}

function applyReport(value: DailyReport) {
  acceptsEdits = false
  report.value = value
  reportDate.value = value.reportDate
  manualInput.value = value.manualInput
  content.value = value.content
  acceptsEdits = true
  isDirty.value = false
  editRevision = 0
}

async function loadReport(announce = false) {
  clearGenerationNotice()
  clearSaveTimer()
  acceptsEdits = false
  loadState.value = 'loading'
  errorMessage.value = ''
  successMessage.value = ''
  workdayStatus.value = null
  try {
    const [daily, dailyCommits, dailyDocuments, status, repositoryData, policy, documentData] = await Promise.all([
      getDailyReport(reportDate.value),
      listDailyCommits(reportDate.value),
      listDailyDocuments(reportDate.value),
      getWorkdayStatus(reportDate.value),
      listRepositories(),
      getUncommittedPolicy(),
      listDocuments(),
    ])
    uncommittedRepositories.value = await Promise.all(
      repositoryData.filter((repository) => repository.enabled).map(async (repository) => ({
        repositoryId: repository.id,
        repositoryAlias: repository.alias,
        snapshot: await getUncommittedSelection(reportDate.value, repository.id),
        error: null,
      })),
    )
    uncommittedPolicy.value = policy
    workdayStatus.value = status
    applyReport(daily)
    commits.value = dailyCommits
    selectedCommitIds.value = dailyCommits.map((commit) => commit.id)
    documents.value = documentsForReport(documentData, dailyDocuments)
    repositories.value = []
    saveState.value = 'idle'
    loadState.value = 'ready'
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    if (announce) notify.error(errorMessage.value)
    loadState.value = 'error'
  }
}

async function changeDate(value?: string) {
  if (value) reportDate.value = value
  if ((await documentPickerRef.value?.flushPending()) === false) return
  if (isDirty.value && loadState.value === 'ready') {
    await persistDraft()
  }
  await loadReport(true)
}

function scheduleSave(delay = 600) {
  clearSaveTimer()
  saveTimer = setTimeout(() => void persistDraft(), delay)
}

async function persistDraft(announce = false) {
  if (!report.value || loadState.value !== 'ready' || busy.value) return
  if (isSaving.value) {
    saveAfterCurrent = true
    return
  }
  clearSaveTimer()
  isSaving.value = true
  saveState.value = 'saving'
  errorMessage.value = ''
  const revision = editRevision
  const input = {
    reportDate: report.value.reportDate,
    manualInput: manualInput.value,
    content: content.value,
    commitIds: selectedCommitIds.value,
    uncommitted: dailyUncommittedSelections(uncommittedRepositories.value),
    documentSummaryIds: selectedDocumentSummaryIds(documents.value),
  }
  let succeeded = false
  try {
    const saved = await saveDailyReport(input)
    succeeded = true
    if (announce) notify.success('日报草稿已保存。')
    report.value = { ...saved, manualInput: manualInput.value, content: content.value }
    if (editRevision === revision) {
      isDirty.value = false
      saveState.value = 'saved'
    }
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    if (announce) notify.error(message)
    saveState.value = 'error'
  } finally {
    isSaving.value = false
    if (succeeded && (saveAfterCurrent || editRevision !== revision)) {
      saveAfterCurrent = false
      saveState.value = 'idle'
      scheduleSave(0)
    }
  }
}

async function scan() {
  scanning.value = true
  errorMessage.value = ''
  successMessage.value = ''
  try {
    const result = await scanGitCommits(reportDate.value)
    repositories.value = result.repositories
    commits.value = result.repositories.flatMap((item) => item.commits)
    selectedCommitIds.value = commits.value.filter((commit) => commit.selected).map((commit) => commit.id)
    successMessage.value = `扫描完成，共找到 ${result.totalCount} 条符合条件的提交。`
    notify.success(successMessage.value)
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    notify.error(message)
  } finally {
    scanning.value = false
  }
}

async function scanUncommitted() {
  uncommittedScanning.value = true
  errorMessage.value = ''
  successMessage.value = ''
  try {
    const result = await scanUncommittedChanges(reportDate.value)
    uncommittedRepositories.value = result.repositories
    successMessage.value = `扫描完成，共找到 ${result.totalFiles} 个未提交文件；代码片段仍默认为不发送。`
    notify.success(successMessage.value)
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    notify.error(message)
  } finally {
    uncommittedScanning.value = false
  }
}

function markFactsSaved() {
  if (!acceptsEdits) return
  editRevision += 1
  isDirty.value = true
  saveState.value = 'idle'
  scheduleSave()
}

function generationInput(allowOverwrite: boolean): GenerateDailyInput {
  return {
    reportDate: reportDate.value,
    manualInput: manualInput.value,
    commitIds: selectedCommitIds.value,
    uncommitted: dailyUncommittedSelections(uncommittedRepositories.value),
    documentSummaryIds: selectedDocumentSummaryIds(documents.value),
    allowOverwrite,
  }
}

async function openPreview() {
  loadingPreview.value = true
  errorMessage.value = ''
  if ((await documentPickerRef.value?.flushPending()) === false) {
    loadingPreview.value = false
    errorMessage.value = '文档摘要尚未保存成功，请处理错误后再预览日报。'
    notify.error(errorMessage.value)
    return
  }
  if (isDirty.value) await persistDraft()
  if (isDirty.value) {
    loadingPreview.value = false
    notify.error('日报草稿尚未保存成功，请处理后再预览。')
    return
  }
  try {
    preview.value = await previewDailyGeneration(generationInput(false))
    previewOpen.value = true
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    notify.error(message)
  } finally {
    loadingPreview.value = false
  }
}

function clearGenerationNotice() {
  generationNotice?.close()
  generationNotice = null
}

async function generate() {
  const hasExistingDraft = !content.value.trim().length ? false : true
  if (
    hasExistingDraft &&
    !window.confirm('重新生成会将当前稿件保存为历史版本，并回到待审核草稿状态。是否继续？')
  ) {
    return
  }
  clearGenerationNotice()
  isGenerating.value = true
  errorMessage.value = ''
  successMessage.value = ''
  try {
    const generated = await generateDailyReport(generationInput(hasExistingDraft))
    applyReport(generated)
    saveState.value = 'saved'
    previewOpen.value = false
    successMessage.value = '草稿已生成并保存，请核对事实、编辑后主动归档。'
    generationNotice = notify.success('AI 日报草稿已生成，待审核归档。', { persistent: true })
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    generationNotice = notify.error(message)
  } finally {
    isGenerating.value = false
  }
}

async function toggleOvertime() {
  if (!workdayStatus.value || workdayBusy.value) return
  workdayBusy.value = true
  errorMessage.value = ''
  try {
    if (workdayStatus.value.overrideKind === 'overtime' && workdayStatus.value.overrideId !== null) {
      await deleteWorkdayOverride(workdayStatus.value.overrideId)
      successMessage.value = '已取消该日期的临时加班标记。'
    } else {
      await upsertWorkdayOverride({
        date: reportDate.value,
        kind: 'overtime',
        reason: overtimeReason.value.trim(),
      })
      overtimeReason.value = ''
      successMessage.value = '已标记该日期为临时加班，周报和提醒将同步使用。'
    }
    notify.success(successMessage.value)
    workdayStatus.value = await getWorkdayStatus(reportDate.value)
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    notify.error(message)
  } finally {
    workdayBusy.value = false
  }
}

async function archiveReport() {
  if (!report.value || !canArchive.value) return
  if (!window.confirm('请确认已核对日报内容。归档仅表示本地审核完成，是否继续？')) return
  isArchiving.value = true
  errorMessage.value = ''
  successMessage.value = ''
  try {
    applyReport(await archiveDailyReport(report.value.reportDate))
    saveState.value = 'saved'
    successMessage.value = '日报已归档，可用于生成公司周报或学校周报。'
    notify.success(successMessage.value)
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    notify.error(message)
  } finally {
    isArchiving.value = false
  }
}

watch(
  [manualInput, content, selectedCommitIds],
  () => {
    if (!acceptsEdits) return
    editRevision += 1
    isDirty.value = true
    saveState.value = 'idle'
    successMessage.value = ''
    scheduleSave()
  },
  { flush: 'sync' },
)

watch(
  () => route.query.date,
  (date) => {
    if (typeof date === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(date) && date !== reportDate.value) {
      void (async () => {
        if ((await documentPickerRef.value?.flushPending()) === false) return
        reportDate.value = date
        await loadReport()
      })()
    }
  },
)

onBeforeRouteLeave(async () => {
  if ((await documentPickerRef.value?.flushPending()) === false) {
    return window.confirm('文档摘要尚未成功保存，确定离开当前日报吗？未保存内容可能丢失。')
  }
  if (uncommittedSelectionBusy.value && !window.confirm('未提交修改的选择仍在保存，确定离开当前日报吗？')) {
    return false
  }
  clearSaveTimer()
  if (isDirty.value) await persistDraft()
  if (isDirty.value) {
    return window.confirm('修改尚未成功保存，确定离开当前日报吗？未保存内容可能丢失。')
  }
  return true
})

onMounted(() => {
  if (typeof route.query.date === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(route.query.date)) {
    reportDate.value = route.query.date
  }
  void loadReport()
})
onBeforeUnmount(() => {
  clearSaveTimer()
  clearGenerationNotice()
})
</script>

<template>
  <div class="today-page">
    <header class="page-header">
      <div>
        <p class="eyebrow">
          今日工作台
        </p>
        <h2>{{ reportDateText }}</h2>
        <p>提交、未提交修改和已确认文档摘要都是事实来源；其他工作可手工补充。</p>
      </div>
      <div class="header-actions">
        <AppDatePicker
          v-model="reportDate"
          class="date-input"
          type="date"
          :disabled-date="disableFutureLocalDate"
          @change="changeDate"
        />
        <AppBadge
          v-if="report"
          :tone="report.status === 'archived' ? 'success' : 'warning'"
        >
          {{ report.status === 'archived' ? '已归档' : '草稿' }}
        </AppBadge>
      </div>
    </header>

    <AppEmptyState
      v-if="loadState === 'loading'"
      description="正在读取日报与已选材料…"
    />
    <AppCard
      v-else-if="loadState === 'error'"
      title="日报读取失败"
    >
      <AppAlert
        tone="error"
        :message="errorMessage"
      />
      <AppButton @click="loadReport(true)">
        重新加载
      </AppButton>
    </AppCard>

    <template v-else>
      <section
        v-if="workdayStatus && !workdayStatus.isWorkday"
        class="day-status-banner rest-day"
      >
        <div>
          <strong>{{ workdayStatus.label }}，注意休息。</strong>
          <p>如果今天确实工作，可以标记临时加班后再整理日报；该标记只作用于当前报告日期。</p>
        </div>
        <div class="overtime-actions">
          <AppInput
            v-model="overtimeReason"
            type="text"
            maxlength="200"
            placeholder="加班说明（可选）"
            :disabled="workdayBusy"
          />
          <AppButton
            :loading="workdayBusy"
            @click="toggleOvertime"
          >
            标记临时加班
          </AppButton>
        </div>
      </section>
      <section
        v-else-if="workdayStatus?.overrideKind === 'overtime'"
        class="day-status-banner overtime-day"
      >
        <div>
          <strong>已标记临时加班</strong>
          <p>{{ workdayStatus.reason || '该日期按工作日处理，周报和提醒会同步使用此状态。' }}</p>
        </div>
        <AppButton
          :loading="workdayBusy"
          @click="toggleOvertime"
        >
          取消加班标记
        </AppButton>
      </section>
      <ol
        class="workflow-steps"
        aria-label="日报处理流程"
      >
        <li :class="{ complete: selectedCommitIds.length > 0 || hasSelectedUncommitted(uncommittedRepositories) || selectedDocumentCount > 0 || manualInput.trim() }">
          <span>1</span>
          <div><strong>采集事实</strong><small>提交、未提交修改、文档摘要与手工补充</small></div>
        </li>
        <li :class="{ complete: content.trim() }">
          <span>2</span>
          <div><strong>生成与编辑</strong><small>核对提示词和草稿</small></div>
        </li>
        <li :class="{ complete: report?.status === 'archived' }">
          <span>3</span>
          <div><strong>审核归档</strong><small>确认后供周报使用</small></div>
        </li>
      </ol>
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

      <section class="today-work-grid">
        <div class="facts-column">
          <AppTabs
            :model-value="factTab"
            :items="factTabs"
            label="日报事实来源"
            class="fact-tabs"
            @update:model-value="factTab = $event as FactTab"
          />
          <AppFormRow
            class="scan-toolbar"
            align="center"
          >
            <p>{{ factTab === 'commits' ? '只读扫描本地分支，不修改仓库、索引或提交历史。' : factTab === 'uncommitted' ? '读取当前工作区快照；未跟踪文件单独处理，不上传完整 diff。' : '只读取主动选择的文档；先审核摘要，再纳入当前日报。' }}</p>
            <AppButton
              v-if="factTab !== 'documents'"
              :loading="scanning || uncommittedScanning"
              :disabled="busy"
              @click="factTab === 'commits' ? scan() : scanUncommitted()"
            >
              {{ factTab === 'commits' ? (scanning ? '正在扫描…' : '扫描当天提交') : (uncommittedScanning ? '正在扫描…' : '扫描未提交修改') }}
            </AppButton>
          </AppFormRow>
          <div
            v-if="factTab === 'commits'"
            id="commits-panel"
            role="tabpanel"
            aria-labelledby="commits-tab"
          >
            <CommitPicker
              v-model="selectedCommitIds"
              :commits="commits"
              :repositories="repositories"
              :scanning="scanning"
              :disabled="busy"
            />
          </div>
          <div
            v-else-if="factTab === 'uncommitted'"
            id="uncommitted-panel"
            role="tabpanel"
            aria-labelledby="uncommitted-tab"
          >
            <UncommittedPicker
              v-model="uncommittedRepositories"
              :items="uncommittedRepositories"
              :policy="uncommittedPolicy"
              :disabled="busy || uncommittedScanning"
              @busy="uncommittedSelectionBusy = $event"
              @saved="markFactsSaved"
            />
          </div>
          <div
            v-show="factTab === 'documents'"
            id="documents-panel"
            role="tabpanel"
            aria-labelledby="documents-tab"
          >
            <DocumentPicker
              ref="documentPickerRef"
              v-model="documents"
              :disabled="busy"
              @busy="documentBusy = $event"
              @saved="markFactsSaved"
            />
          </div>
        </div>

        <div class="draft-column">
          <AppCard class="draft-editor-card">
            <AppField
              for="manual-input"
              label="手工工作内容"
              help="记录 Git 无法体现的会议、联调、学习、调试和问题处理等事实。"
              class="field-group"
            >
              <template #default="{ describedBy }">
                <AppTextarea
                  id="manual-input"
                  v-model="manualInput"
                  rows="5"
                  maxlength="20000"
                  :disabled="busy"
                  :aria-describedby="describedBy"
                  placeholder="例如：与前端联调日报接口，处理空提交日的展示问题。"
                />
              </template>
            </AppField>
            <AppFormRow
              class="generation-bar"
              align="center"
            >
              <p>已纳入 {{ selectedDocumentCount }} 份文档摘要；{{ uncommittedSnippetTotals.files ? `将发送 ${uncommittedSnippetTotals.files} 个已选代码片段` : '不发送代码片段' }}。日报不重复发送文档原文。</p>
              <AppButton
                variant="primary"
                size="large"
                :loading="loadingPreview"
                :disabled="busy || isSaving || scanning || uncommittedScanning"
                @click="openPreview"
              >
                {{ loadingPreview ? '正在组装…' : '预览并生成日报' }}
              </AppButton>
            </AppFormRow>
            <AppField
              for="report-content"
              label="日报草稿"
              help="模型只生成草稿；你可以直接编辑，归档始终需要主动确认。"
              class="field-group"
            >
              <template #default="{ describedBy }">
                <AppTextarea
                  id="report-content"
                  v-model="content"
                  class="report-editor"
                  rows="12"
                  maxlength="100000"
                  :disabled="busy"
                  :aria-describedby="describedBy"
                  placeholder="可手工填写，或通过上方按钮生成草稿。"
                />
              </template>
            </AppField>
            <div class="editor-footer">
              <span
                class="save-state"
                :class="{ error: saveState === 'error' }"
                role="status"
              >{{ saveStateText }}</span>
              <AppButton
                :disabled="!canSave"
                :loading="isSaving"
                @click="persistDraft(true)"
              >
                {{ isSaving ? '保存中…' : '立即保存' }}
              </AppButton>
            </div>
            <div class="workbench-meta">
              <span>最近更新：{{ updatedAtText }}</span>
              <span>{{ previewMode ? '内存预览' : '本机 SQLite' }}</span>
            </div>
          </AppCard>

          <AppCard
            title="审核与归档"
            :description="report?.status === 'archived' ? '已在本地归档；再次修改会记录新的更新时间，并将相关周报标记为源日报已变化。' : '请等待保存完成并核对事实后归档；归档不代表已提交到公司。'"
            class="archive-card"
          >
            <template #actions>
              <AppButton
                variant="primary"
                size="large"
                :disabled="!canArchive"
                :loading="isArchiving"
                @click="archiveReport"
              >
                {{ isArchiving ? '归档中…' : report?.status === 'archived' ? '已归档' : '审核并归档' }}
              </AppButton>
            </template>
          </AppCard>
        </div>
      </section>
    </template>

    <AppModal
      :open="previewOpen"
      title="确认发送给 DeepSeek 的内容"
      wide
      @close="previewOpen = false"
    >
      <template v-if="preview">
        <div class="preview-meta">
          <span>模型：<strong>{{ preview.model }}</strong></span>
          <span>提示词版本：<strong>v{{ preview.templateVersion }}</strong></span>
          <span>报告日期：<strong>{{ reportDate }}</strong></span>
        </div>
        <h4>完整提示词</h4>
        <pre class="prompt-preview">{{ preview.prompt }}</pre>
        <details class="materials-details">
          <summary>查看结构化发送材料</summary>
          <pre class="prompt-preview">{{ preview.materials }}</pre>
        </details>
        <p class="field-help">
          请核对提交、未提交修改、文档摘要和实际代码片段。日报只包含确认后的摘要，不重复发送文档原文；网络失败不会改变当前内容或选择。
        </p>
      </template>
      <template #actions>
        <AppButton
          :disabled="isGenerating"
          @click="previewOpen = false"
        >
          取消
        </AppButton>
        <AppButton
          variant="primary"
          :loading="isGenerating"
          @click="generate"
        >
          {{ isGenerating ? '正在生成，请稍候…' : '确认生成草稿' }}
        </AppButton>
      </template>
    </AppModal>
  </div>
</template>
