<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import AppAlert from '../components/AppAlert.vue'
import AppBadge from '../components/AppBadge.vue'
import AppButton from '../components/AppButton.vue'
import AppCard from '../components/AppCard.vue'
import AppEmptyState from '../components/AppEmptyState.vue'
import AppModal from '../components/AppModal.vue'
import AppDatePicker from '../components/AppDatePicker.vue'
import AppSelect from '../components/AppSelect.vue'
import { formatDateTime } from '../domain/date'
import { getErrorMessage } from '../services/command'
import { notify } from '../services/noticeService'
import { listDailyCommits, listDailyDocuments, listDailyReports, listReportVersions } from '../services/reportService'
import { copyText, exportText } from '../services/systemService'
import type { CommitSnapshot } from '../types/git'
import type { DailyReport, ReportVersion } from '../types/report'
import type { DocumentSource } from '../types/document'
import { DOCUMENT_WORK_STATUS_LABELS } from '../types/document'

const router = useRouter()
const reports = ref<DailyReport[]>([])
const selected = ref<DailyReport | null>(null)
const commits = ref<CommitSnapshot[]>([])
const documents = ref<DocumentSource[]>([])
const versions = ref<ReportVersion[]>([])
const statusFilter = ref('all')
const monthFilter = ref('')
const loading = ref(true)
const versionsOpen = ref(false)
const errorMessage = ref('')
const successMessage = ref('')

const filteredReports = computed(() =>
  reports.value.filter((report) => {
    const statusMatches = statusFilter.value === 'all' || report.status === statusFilter.value
    const monthMatches = !monthFilter.value || report.reportDate.startsWith(monthFilter.value)
    return statusMatches && monthMatches
  }),
)

async function load() {
  loading.value = true
  try {
    reports.value = await listDailyReports(366)
    if (reports.value.length) await selectReport(reports.value[0])
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    loading.value = false
  }
}

async function selectReport(report: DailyReport, announce = false) {
  selected.value = report
  try {
    [commits.value, documents.value] = await Promise.all([
      listDailyCommits(report.reportDate),
      listDailyDocuments(report.reportDate),
    ])
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    if (announce) notify.error(errorMessage.value)
  }
}

async function copyReport() {
  if (!selected.value) return
  try {
    await copyText(selected.value.content)
    successMessage.value = '日报内容已复制到剪贴板。'
    notify.success(successMessage.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
  }
}

async function exportReport(format: 'txt' | 'md') {
  if (!selected.value) return
  try {
    const result = await exportText(
      selected.value.content,
      `DevBrief-日报-${selected.value.reportDate}`,
      format,
    )
    if (result) {
      successMessage.value = `${result.message}${result.path ? ` 文件：${result.path}` : ''}`
      notify.success(successMessage.value)
    }
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
  }
}

async function openVersions() {
  if (!selected.value) return
  try {
    versions.value = await listReportVersions('daily', selected.value.id)
    versionsOpen.value = true
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
  }
}

function openInWorkbench() {
  if (selected.value) router.push({ path: '/', query: { date: selected.value.reportDate } })
}

onMounted(load)
</script>

<template>
  <div class="settings-page">
    <header class="page-header">
      <div>
        <p class="eyebrow">
          日报历史与详情
        </p><h2>本地日报档案</h2><p>可追溯所选提交、手工描述、模型原始输出和提示词快照。</p>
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
      description="正在读取日报历史…"
    />

    <div
      v-else
      class="history-layout"
    >
      <aside class="history-list-card">
        <div class="history-filters">
          <AppSelect
            v-model="statusFilter"
            size="small"
            aria-label="按状态筛选"
          >
            <el-option
              value="all"
              label="全部状态"
            />
            <el-option
              value="draft"
              label="草稿"
            />
            <el-option
              value="archived"
              label="已归档"
            />
          </AppSelect>
          <AppDatePicker
            v-model="monthFilter"
            size="small"
            type="month"
            aria-label="按月份筛选"
          />
        </div>
        <button
          v-for="report in filteredReports"
          :key="report.id"
          class="daily-history-item"
          :class="{ active: selected?.id === report.id }"
          type="button"
          @click="selectReport(report, true)"
        >
          <strong>{{ report.reportDate }}</strong>
          <span :class="report.status">{{ report.status === 'archived' ? '已归档' : '草稿' }}</span>
          <small>{{ report.content.trim() || '暂无正文' }}</small>
        </button>
        <AppEmptyState
          v-if="!filteredReports.length"
          description="没有符合筛选条件的日报。"
        />
      </aside>

      <AppCard
        v-if="selected"
        :title="selected.reportDate"
        :description="`最近更新：${formatDateTime(selected.updatedAt)}`"
        class="history-detail-card"
      >
        <template #actions>
          <AppBadge :tone="selected.status === 'archived' ? 'success' : 'warning'">
            {{ selected.status === 'archived' ? '已归档' : '草稿' }}
          </AppBadge>
        </template>
        <div class="detail-actions">
          <AppButton @click="openInWorkbench">
            在工作台打开
          </AppButton>
          <AppButton @click="copyReport">
            复制
          </AppButton>
          <AppButton @click="exportReport('txt')">
            导出 TXT
          </AppButton>
          <AppButton @click="exportReport('md')">
            导出 Markdown
          </AppButton>
          <AppButton
            variant="text"
            @click="openVersions"
          >
            历史版本
          </AppButton>
        </div>
        <h4>最终文本</h4>
        <pre class="report-content-view">{{ selected.content || '暂无正文' }}</pre>
        <h4>手工工作内容</h4>
        <pre class="report-content-view compact">{{ selected.manualInput || '未填写' }}</pre>
        <h4>本次选用提交（{{ commits.length }}）</h4>
        <div
          v-if="commits.length"
          class="record-list"
        >
          <div
            v-for="commit in commits"
            :key="commit.id"
            class="history-commit"
          >
            <strong>{{ commit.repositoryAlias }} · {{ commit.subject }}</strong>
            <span><code>{{ commit.shortHash }}</code> · {{ commit.authorName }} · {{ formatDateTime(commit.committedAt) }}</span>
          </div>
        </div>
        <AppEmptyState
          v-else
          description="本日报未关联 Git 提交。"
        />
        <h4>本次选用文档摘要（{{ documents.length }}）</h4>
        <div
          v-if="documents.length"
          class="record-list"
        >
          <div
            v-for="document in documents"
            :key="document.summaryId"
            class="history-commit"
          >
            <strong>{{ document.fileName }} · 摘要 v{{ document.summaryVersion }}</strong>
            <span>{{ DOCUMENT_WORK_STATUS_LABELS[document.workStatus] }}（用户标记） · {{ document.isCurrent ? '当前来源版本' : '来源已有新版本，历史关联保持不变' }}</span>
            <pre class="report-content-view compact">{{ document.summaryText }}</pre>
            <code>SHA-256 {{ document.contentHash }}</code>
          </div>
        </div>
        <AppEmptyState
          v-else
          description="本日报未关联文档摘要。"
        />
        <details class="trace-details">
          <summary>模型原始输出</summary><pre class="prompt-preview">{{ selected.modelRawOutput || '无模型输出' }}</pre>
        </details>
        <details class="trace-details">
          <summary>提示词快照</summary><pre class="prompt-preview">{{ selected.promptSnapshot || '无提示词快照' }}</pre>
        </details>
        <details class="trace-details">
          <summary>结构化输入材料</summary><pre class="prompt-preview">{{ selected.inputMaterials }}</pre>
        </details>
      </AppCard>
      <AppEmptyState
        v-else
        description="选择一条日报查看详情。"
      />
    </div>

    <AppModal
      :open="versionsOpen"
      title="日报历史版本"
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
              @click="copyText(version.content)"
            >
              复制此版本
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
