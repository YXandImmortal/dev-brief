<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import AppModal from '../components/AppModal.vue'
import { formatDateTime } from '../domain/date'
import { getErrorMessage } from '../services/command'
import { listDailyCommits, listDailyReports, listReportVersions } from '../services/reportService'
import { copyText, exportText } from '../services/systemService'
import type { CommitSnapshot } from '../types/git'
import type { DailyReport, ReportVersion } from '../types/report'

const router = useRouter()
const reports = ref<DailyReport[]>([])
const selected = ref<DailyReport | null>(null)
const commits = ref<CommitSnapshot[]>([])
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

async function selectReport(report: DailyReport) {
  selected.value = report
  try {
    commits.value = await listDailyCommits(report.reportDate)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  }
}

async function copyReport() {
  if (!selected.value) return
  try {
    await copyText(selected.value.content)
    successMessage.value = '日报内容已复制到剪贴板。'
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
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
    if (result) successMessage.value = `${result.message}${result.path ? ` 文件：${result.path}` : ''}`
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  }
}

async function openVersions() {
  if (!selected.value) return
  try {
    versions.value = await listReportVersions('daily', selected.value.id)
    versionsOpen.value = true
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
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
      正在读取日报历史…
    </div>

    <div
      v-else
      class="history-layout"
    >
      <aside class="history-list-card">
        <div class="history-filters">
          <select
            v-model="statusFilter"
            aria-label="按状态筛选"
          >
            <option value="all">
              全部状态
            </option><option value="draft">
              草稿
            </option><option value="archived">
              已归档
            </option>
          </select>
          <input
            v-model="monthFilter"
            type="month"
            aria-label="按月份筛选"
          >
        </div>
        <button
          v-for="report in filteredReports"
          :key="report.id"
          class="daily-history-item"
          :class="{ active: selected?.id === report.id }"
          type="button"
          @click="selectReport(report)"
        >
          <strong>{{ report.reportDate }}</strong>
          <span :class="report.status">{{ report.status === 'archived' ? '已归档' : '草稿' }}</span>
          <small>{{ report.content.trim() || '暂无正文' }}</small>
        </button>
        <p
          v-if="!filteredReports.length"
          class="empty-text"
        >
          没有符合筛选条件的日报。
        </p>
      </aside>

      <section
        v-if="selected"
        class="history-detail-card"
      >
        <div class="card-heading">
          <div><h3>{{ selected.reportDate }}</h3><p>最近更新：{{ formatDateTime(selected.updatedAt) }}</p></div>
          <span
            class="status-tag"
            :class="selected.status"
          >{{ selected.status === 'archived' ? '已归档' : '草稿' }}</span>
        </div>
        <div class="detail-actions">
          <button
            class="secondary-button"
            type="button"
            @click="openInWorkbench"
          >
            在工作台打开
          </button>
          <button
            class="secondary-button"
            type="button"
            @click="copyReport"
          >
            复制
          </button>
          <button
            class="secondary-button"
            type="button"
            @click="exportReport('txt')"
          >
            导出 TXT
          </button>
          <button
            class="secondary-button"
            type="button"
            @click="exportReport('md')"
          >
            导出 Markdown
          </button>
          <button
            class="text-button"
            type="button"
            @click="openVersions"
          >
            历史版本
          </button>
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
        <p
          v-else
          class="empty-text"
        >
          本日报未关联 Git 提交。
        </p>
        <details class="trace-details">
          <summary>模型原始输出</summary><pre class="prompt-preview">{{ selected.modelRawOutput || '无模型输出' }}</pre>
        </details>
        <details class="trace-details">
          <summary>提示词快照</summary><pre class="prompt-preview">{{ selected.promptSnapshot || '无提示词快照' }}</pre>
        </details>
        <details class="trace-details">
          <summary>结构化输入材料</summary><pre class="prompt-preview">{{ selected.inputMaterials }}</pre>
        </details>
      </section>
      <p
        v-else
        class="state-panel"
      >
        选择一条日报查看详情。
      </p>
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
            <time>{{ formatDateTime(version.createdAt) }}</time><button
              class="text-button"
              type="button"
              @click="copyText(version.content)"
            >
              复制此版本
            </button>
          </div>
          <pre>{{ version.content }}</pre>
        </article>
      </div>
      <p
        v-else
        class="empty-text"
      >
        暂无重新生成前保存的旧稿。
      </p>
    </AppModal>
  </div>
</template>
