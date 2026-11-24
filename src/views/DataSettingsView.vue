<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { formatDateTime } from '../domain/date'
import { getErrorMessage } from '../services/command'
import { clearDiagnosticLogs, exportDiagnosticLogs, getDiagnosticLogs } from '../services/logService'
import type { DiagnosticLogEntry } from '../types/log'
import { getDatabasePath } from '../services/settingsService'
import { backupDatabase, chooseDatabaseBackup, restoreDatabase } from '../services/systemService'

const databasePath = ref('')
const selectedBackup = ref('')
const busy = ref(false)
const errorMessage = ref('')
const successMessage = ref('')
const logPath = ref('')
const logs = ref<DiagnosticLogEntry[]>([])
const logsLoading = ref(false)

async function loadLogs() {
  logsLoading.value = true
  try {
    const overview = await getDiagnosticLogs(50)
    logPath.value = overview.path
    logs.value = overview.entries
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    logsLoading.value = false
  }
}

async function clearLogs() {
  if (!window.confirm('确定清空本地诊断日志吗？报告、配置和 API Key 不受影响。')) return
  busy.value = true
  errorMessage.value = ''
  try {
    const result = await clearDiagnosticLogs()
    successMessage.value = result.message
    await loadLogs()
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    busy.value = false
  }
}

async function exportLogs() {
  busy.value = true
  errorMessage.value = ''
  try {
    const result = await exportDiagnosticLogs()
    if (result) successMessage.value = `${result.message} 文件：${result.path}`
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    busy.value = false
  }
}

function logDetails(entry: DiagnosticLogEntry): string {
  return JSON.stringify(entry.details ?? {}, null, 2)
}

async function backup() {
  busy.value = true
  errorMessage.value = ''
  try {
    const result = await backupDatabase()
    if (result) successMessage.value = `${result.message} 文件：${result.path}`
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    busy.value = false
  }
}

async function chooseBackup() {
  try {
    const path = await chooseDatabaseBackup()
    if (path) {
      selectedBackup.value = path
      successMessage.value = '已选择备份文件，请在恢复前确认。'
    }
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  }
}

async function restore() {
  if (!selectedBackup.value) return
  if (!window.confirm('恢复会用备份内容替换当前数据库。应用会先自动创建当前数据的安全备份，且不会恢复或覆盖 API Key。是否继续？')) {
    return
  }
  busy.value = true
  errorMessage.value = ''
  try {
    const result = await restoreDatabase(selectedBackup.value)
    successMessage.value = `${result.message} 安全备份：${result.path}。页面即将重新加载。`
    selectedBackup.value = ''
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    busy.value = false
  }
}

onMounted(async () => {
  try {
    databasePath.value = await getDatabasePath()
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  }
  await loadLogs()
})
</script>

<template>
  <div class="settings-page">
    <header class="page-header">
      <div>
        <p class="eyebrow">
          数据与通用设置
        </p><h2>本地数据安全</h2><p>业务数据保存在本机 SQLite，API Key 独立保存在 Windows 凭据管理器。</p>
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

    <section class="settings-card">
      <div class="card-heading">
        <div><h3>数据位置</h3><p>数据库不放在任何用户 Git 仓库中。</p></div><span class="count-badge">本地 SQLite</span>
      </div>
      <code class="database-path">{{ databasePath || '正在读取…' }}</code>
      <div class="data-facts">
        <span>版本化迁移</span><span>外键与事务</span><span>密钥不进入数据库</span>
      </div>
    </section>

    <section class="settings-card">
      <div class="card-heading">
        <div><h3>备份数据库</h3><p>生成包含报告、设置、模板和提醒记录的 SQLite 备份，不包含 API Key。</p></div>
      </div>
      <button
        class="primary-button"
        type="button"
        :disabled="busy"
        @click="backup"
      >
        {{ busy ? '正在处理…' : '选择位置并备份' }}
      </button>
    </section>

    <section class="settings-card">
      <div class="card-heading">
        <div><h3>恢复数据库</h3><p>恢复前校验应用标识、备份版本和完整性，并自动保留当前数据安全备份。</p></div>
      </div>
      <div class="form-actions">
        <button
          class="secondary-button"
          type="button"
          :disabled="busy"
          @click="chooseBackup"
        >
          选择备份文件
        </button>
        <button
          class="primary-button"
          type="button"
          :disabled="busy || !selectedBackup"
          @click="restore"
        >
          确认恢复
        </button>
      </div>
      <p
        v-if="selectedBackup"
        class="selected-backup"
      >
        待恢复文件：{{ selectedBackup }}
      </p>
      <p class="muted-text">
        恢复完成后页面会重新加载。备份和恢复过程均不会读取或导出 API Key。
      </p>
    </section>

    <section class="settings-card diagnostics-card">
      <div class="card-heading">
        <div>
          <h3>诊断日志</h3>
          <p>记录模型状态、耗时和本地操作；不记录完整提示词、报告正文、代码片段或 API Key。</p>
        </div>
        <span class="count-badge">最近 {{ logs.length }} 条</span>
      </div>
      <code class="database-path">{{ logPath || '正在读取日志位置…' }}</code>
      <div class="form-actions log-actions">
        <button
          class="secondary-button"
          type="button"
          :disabled="logsLoading || busy"
          @click="loadLogs"
        >
          {{ logsLoading ? '正在刷新…' : '刷新日志' }}
        </button>
        <button
          class="secondary-button"
          type="button"
          :disabled="busy || !logs.length"
          @click="exportLogs"
        >
          导出最近 200 条
        </button>
        <button
          class="danger-button"
          type="button"
          :disabled="busy || !logs.length"
          @click="clearLogs"
        >
          清空日志
        </button>
      </div>
      <div
        v-if="logsLoading"
        class="empty-text"
      >
        正在读取本地诊断日志…
      </div>
      <div
        v-else-if="logs.length"
        class="log-list"
      >
        <article
          v-for="entry in logs"
          :key="`${entry.timestamp}-${entry.event}`"
          class="log-entry"
          :class="entry.level"
        >
          <div class="log-entry-heading">
            <strong>{{ entry.event }}</strong>
            <time>{{ formatDateTime(entry.timestamp) }}</time>
          </div>
          <p>{{ entry.message }}</p>
          <details v-if="entry.details">
            <summary>诊断详情</summary>
            <pre>{{ logDetails(entry) }}</pre>
          </details>
        </article>
      </div>
      <p
        v-else
        class="empty-text"
      >
        暂无诊断日志。发起模型连接测试或生成报告后，可在这里查看请求指标。
      </p>
    </section>
  </div>
</template>
