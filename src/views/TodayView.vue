<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { onBeforeRouteLeave, useRoute } from 'vue-router'
import AppModal from '../components/AppModal.vue'
import CommitPicker from '../components/CommitPicker.vue'
import UncommittedPicker from '../components/UncommittedPicker.vue'
import { formatDateTime, toLocalDateKey } from '../domain/date'
import { dailyUncommittedSelections, hasSelectedUncommitted, snippetTotals } from '../domain/uncommitted'
import { hasArchivableContent } from '../domain/report'
import { getErrorMessage, isStylePreview } from '../services/command'
import { scanGitCommits } from '../services/gitService'
import {
  archiveDailyReport,
  generateDailyReport,
  getDailyReport,
  listDailyCommits,
  previewDailyGeneration,
  saveDailyReport,
} from '../services/reportService'
import type { CommitSnapshot, RepositoryScanResult } from '../types/git'
import type { WorkdayStatus } from '../types/settings'
import { deleteWorkdayOverride, getWorkdayStatus, upsertWorkdayOverride } from '../services/workdayService'
import { listRepositories } from '../services/settingsService'
import { getUncommittedPolicy, getUncommittedSelection, scanUncommittedChanges } from '../services/uncommittedService'
import type { DailyReport, GenerateDailyInput, GenerationPreview } from '../types/report'
import { DEFAULT_UNCOMMITTED_POLICY } from '../types/uncommitted'
import type { UncommittedRepositoryResult } from '../types/uncommitted'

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
const factTab = ref<'commits' | 'uncommitted'>('commits')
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

const reportDateText = computed(() =>
  new Intl.DateTimeFormat('zh-CN', {
    year: 'numeric',
    month: 'long',
    day: 'numeric',
    weekday: 'long',
  }).format(new Date(`${reportDate.value}T00:00:00`)),
)
const updatedAtText = computed(() => (report.value ? formatDateTime(report.value.updatedAt) : '—'))
const busy = computed(() => isGenerating.value || isArchiving.value || uncommittedSelectionBusy.value)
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

async function loadReport() {
  clearSaveTimer()
  acceptsEdits = false
  loadState.value = 'loading'
  errorMessage.value = ''
  successMessage.value = ''
  workdayStatus.value = null
  try {
    const [daily, dailyCommits, status, repositoryData, policy] = await Promise.all([
      getDailyReport(reportDate.value),
      listDailyCommits(reportDate.value),
      getWorkdayStatus(reportDate.value),
      listRepositories(),
      getUncommittedPolicy(),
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
    repositories.value = []
    saveState.value = 'idle'
    loadState.value = 'ready'
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    loadState.value = 'error'
  }
}

async function changeDate() {
  if (isDirty.value && loadState.value === 'ready') {
    await persistDraft()
  }
  await loadReport()
}

function scheduleSave(delay = 600) {
  clearSaveTimer()
  saveTimer = setTimeout(() => void persistDraft(), delay)
}

async function persistDraft() {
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
  }
  let succeeded = false
  try {
    const saved = await saveDailyReport(input)
    succeeded = true
    report.value = { ...saved, manualInput: manualInput.value, content: content.value }
    if (editRevision === revision) {
      isDirty.value = false
      saveState.value = 'saved'
    }
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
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
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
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
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    uncommittedScanning.value = false
  }
}

function markUncommittedSaved() {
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
    allowOverwrite,
  }
}

async function openPreview() {
  loadingPreview.value = true
  errorMessage.value = ''
  if (isDirty.value) await persistDraft()
  if (isDirty.value) {
    loadingPreview.value = false
    return
  }
  try {
    preview.value = await previewDailyGeneration(generationInput(false))
    previewOpen.value = true
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    loadingPreview.value = false
  }
}

async function generate() {
  const hasExistingDraft = !content.value.trim().length ? false : true
  if (
    hasExistingDraft &&
    !window.confirm('重新生成会将当前稿件保存为历史版本，并回到待审核草稿状态。是否继续？')
  ) {
    return
  }
  isGenerating.value = true
  errorMessage.value = ''
  successMessage.value = ''
  try {
    const generated = await generateDailyReport(generationInput(hasExistingDraft))
    applyReport(generated)
    saveState.value = 'saved'
    previewOpen.value = false
    successMessage.value = '草稿已生成并保存，请核对事实、编辑后主动归档。'
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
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
    workdayStatus.value = await getWorkdayStatus(reportDate.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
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
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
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
      reportDate.value = date
      void loadReport()
    }
  },
)

onBeforeRouteLeave(async () => {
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
onBeforeUnmount(clearSaveTimer)
</script>

<template>
  <div class="today-page">
    <header class="page-header">
      <div>
        <p class="eyebrow">
          今日工作台
        </p>
        <h2>{{ reportDateText }}</h2>
        <p>提交和未提交修改都是事实来源；会议、联调、学习和其他工作可手工补充。</p>
      </div>
      <div class="header-actions">
        <input
          v-model="reportDate"
          class="date-input"
          type="date"
          :max="toLocalDateKey(new Date())"
          @change="changeDate"
        >
        <span
          v-if="report"
          class="status-tag"
          :class="report.status"
        >
          {{ report.status === 'archived' ? '已归档' : '草稿' }}
        </span>
      </div>
    </header>

    <div
      v-if="loadState === 'loading'"
      class="state-panel"
    >
      正在读取日报与已选材料…
    </div>
    <div
      v-else-if="loadState === 'error'"
      class="state-panel error-panel"
      role="alert"
    >
      <strong>日报读取失败</strong>
      <p>{{ errorMessage }}</p>
      <button
        class="secondary-button"
        type="button"
        @click="loadReport"
      >
        重新加载
      </button>
    </div>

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
          <input
            v-model="overtimeReason"
            type="text"
            maxlength="200"
            placeholder="加班说明（可选）"
            :disabled="workdayBusy"
          >
          <button
            class="secondary-button"
            type="button"
            :disabled="workdayBusy"
            @click="toggleOvertime"
          >
            标记临时加班
          </button>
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
        <button
          class="secondary-button"
          type="button"
          :disabled="workdayBusy"
          @click="toggleOvertime"
        >
          取消加班标记
        </button>
      </section>
      <ol
        class="workflow-steps"
        aria-label="日报处理流程"
      >
        <li :class="{ complete: selectedCommitIds.length > 0 || hasSelectedUncommitted(uncommittedRepositories) || manualInput.trim() }">
          <span>1</span>
          <div><strong>采集事实</strong><small>提交、未提交修改与手工补充</small></div>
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

      <section class="today-work-grid">
        <div class="facts-column">
          <div
            class="tab-list fact-tabs"
            role="tablist"
            aria-label="日报事实来源"
          >
            <button
              id="commits-tab"
              class="tab-button"
              :class="{ active: factTab === 'commits' }"
              type="button"
              role="tab"
              :aria-selected="factTab === 'commits'"
              aria-controls="commits-panel"
              @click="factTab = 'commits'"
            >
              提交记录
            </button>
            <button
              id="uncommitted-tab"
              class="tab-button"
              :class="{ active: factTab === 'uncommitted' }"
              type="button"
              role="tab"
              :aria-selected="factTab === 'uncommitted'"
              aria-controls="uncommitted-panel"
              @click="factTab = 'uncommitted'"
            >
              未提交修改
            </button>
          </div>
          <div class="scan-toolbar">
            <p>{{ factTab === 'commits' ? '只读扫描本地分支，不修改仓库、索引或提交历史。' : '读取当前工作区快照；未跟踪文件单独处理，不上传完整 diff。' }}</p>
            <button
              class="secondary-button"
              type="button"
              :disabled="scanning || uncommittedScanning || busy"
              @click="factTab === 'commits' ? scan() : scanUncommitted()"
            >
              {{ factTab === 'commits' ? (scanning ? '正在扫描…' : '扫描当天提交') : (uncommittedScanning ? '正在扫描…' : '扫描未提交修改') }}
            </button>
          </div>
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
            v-else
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
              @saved="markUncommittedSaved"
            />
          </div>
        </div>

        <div class="draft-column">
          <section class="settings-card draft-editor-card">
            <div class="field-group">
              <label for="manual-input">手工工作内容</label>
              <p class="field-help">
                记录 Git 无法体现的会议、联调、学习、调试和问题处理等事实。
              </p>
              <textarea
                id="manual-input"
                v-model="manualInput"
                rows="5"
                maxlength="20000"
                :disabled="busy"
                placeholder="例如：与前端联调日报接口，处理空提交日的展示问题。"
              />
            </div>
            <div class="generation-bar">
              <p>{{ uncommittedSnippetTotals.files ? `将发送 ${uncommittedSnippetTotals.files} 个已选代码片段，请在完整提示词中核对。` : '不发送代码片段；仅使用已选提交、未提交文件元数据和手工描述。' }}</p>
              <button
                class="primary-button"
                type="button"
                :disabled="loadingPreview || busy || isSaving || scanning || uncommittedScanning"
                @click="openPreview"
              >
                {{ loadingPreview ? '正在组装…' : '预览并生成日报' }}
              </button>
            </div>
            <div class="field-group">
              <label for="report-content">日报草稿</label>
              <p class="field-help">
                模型只生成草稿；你可以直接编辑，归档始终需要主动确认。
              </p>
              <textarea
                id="report-content"
                v-model="content"
                class="report-editor"
                rows="12"
                maxlength="100000"
                :disabled="busy"
                placeholder="可手工填写，或通过上方按钮生成草稿。"
              />
            </div>
            <div class="editor-footer">
              <span
                class="save-state"
                :class="{ error: saveState === 'error' }"
                role="status"
              >{{ saveStateText }}</span>
              <button
                class="secondary-button"
                type="button"
                :disabled="!canSave"
                @click="persistDraft"
              >
                {{ isSaving ? '保存中…' : '立即保存' }}
              </button>
            </div>
            <div class="workbench-meta">
              <span>最近更新：{{ updatedAtText }}</span>
              <span>{{ previewMode ? '内存预览' : '本机 SQLite' }}</span>
            </div>
          </section>

          <section class="archive-card">
            <div>
              <h3>审核与归档</h3>
              <p>{{ report?.status === 'archived' ? '已在本地归档；再次修改会记录新的更新时间，并将相关周报标记为源日报已变化。' : '请等待保存完成并核对事实后归档；归档不代表已提交到公司。' }}</p>
            </div>
            <button
              class="primary-button"
              type="button"
              :disabled="!canArchive"
              @click="archiveReport"
            >
              {{ isArchiving ? '归档中…' : report?.status === 'archived' ? '已归档' : '审核并归档' }}
            </button>
          </section>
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
          请检查完整提示词中的实际代码片段。确认生成后，网络成功才会保存新草稿；失败不会改变当前内容或选择。
        </p>
      </template>
      <template #actions>
        <button
          class="secondary-button"
          type="button"
          :disabled="isGenerating"
          @click="previewOpen = false"
        >
          取消
        </button>
        <button
          class="primary-button"
          type="button"
          :disabled="isGenerating"
          @click="generate"
        >
          {{ isGenerating ? '正在生成，请稍候…' : '确认生成草稿' }}
        </button>
      </template>
    </AppModal>
  </div>
</template>
