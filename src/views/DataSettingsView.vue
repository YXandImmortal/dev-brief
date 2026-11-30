<script setup lang="ts">
import { onMounted, ref } from 'vue'
import AppAlert from '../components/AppAlert.vue'
import AppBadge from '../components/AppBadge.vue'
import AppButton from '../components/AppButton.vue'
import AppCard from '../components/AppCard.vue'
import AppEmptyState from '../components/AppEmptyState.vue'
import { formatDateTime } from '../domain/date'
import { getErrorMessage } from '../services/command'
import { notify } from '../services/noticeService'
import { formatRestoreNotice, saveRestoreNotice } from '../services/restoreNoticeService'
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

async function loadLogs(announce = false) {
  logsLoading.value = true
  try {
    const overview = await getDiagnosticLogs(50)
    logPath.value = overview.path
    logs.value = overview.entries
    if (announce) notify.success('诊断日志已刷新。')
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    if (announce) notify.error(errorMessage.value)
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
    notify.success(successMessage.value)
    await loadLogs()
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
  } finally {
    busy.value = false
  }
}

async function exportLogs() {
  busy.value = true
  errorMessage.value = ''
  try {
    const result = await exportDiagnosticLogs()
    if (result) {
      successMessage.value = `${result.message} 文件：${result.path}`
      notify.success(successMessage.value)
    }
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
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
    if (result) {
      successMessage.value = `${result.message} 文件：${result.path}`
      notify.success(successMessage.value)
    }
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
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
      notify.info(successMessage.value)
    }
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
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
    if (!saveRestoreNotice(result)) notify.success(formatRestoreNotice(result), { persistent: true })
    selectedBackup.value = ''
    window.location.reload()
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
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

    <AppCard
      title="数据位置"
      description="数据库不放在任何用户 Git 仓库中。"
    >
      <template #actions>
        <AppBadge
          tone="brand"
          size="sm"
        >
          本地 SQLite
        </AppBadge>
      </template>
      <code class="database-path">{{ databasePath || '正在读取…' }}</code>
      <div class="data-facts">
        <span>版本化迁移</span><span>外键与事务</span><span>密钥不进入数据库</span>
      </div>
    </AppCard>

    <AppCard
      title="备份数据库"
      description="生成包含报告、设置、模板和提醒记录的 SQLite 备份，不包含 API Key。"
    >
      <AppButton
        variant="primary"
        :loading="busy"
        @click="backup"
      >
        {{ busy ? '正在处理…' : '选择位置并备份' }}
      </AppButton>
    </AppCard>

    <AppCard
      title="恢复数据库"
      description="恢复前校验应用标识、备份版本和完整性，并自动保留当前数据安全备份。"
    >
      <div class="form-actions">
        <AppButton
          :disabled="busy"
          @click="chooseBackup"
        >
          选择备份文件
        </AppButton>
        <AppButton
          variant="primary"
          :loading="busy"
          :disabled="!selectedBackup"
          @click="restore"
        >
          确认恢复
        </AppButton>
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
    </AppCard>

    <AppCard
      title="诊断日志"
      description="记录模型状态、耗时和本地操作；不记录完整提示词、报告正文、代码片段或 API Key。"
      class="diagnostics-card"
    >
      <template #actions>
        <AppBadge
          tone="brand"
          size="sm"
        >
          最近 {{ logs.length }} 条
        </AppBadge>
      </template>
      <code class="database-path">{{ logPath || '正在读取日志位置…' }}</code>
      <div class="form-actions log-actions">
        <AppButton
          :loading="logsLoading"
          :disabled="busy"
          @click="loadLogs(true)"
        >
          {{ logsLoading ? '正在刷新…' : '刷新日志' }}
        </AppButton>
        <AppButton
          :disabled="busy || !logs.length"
          @click="exportLogs"
        >
          导出最近 200 条
        </AppButton>
        <AppButton
          variant="danger"
          :loading="busy"
          :disabled="!logs.length"
          @click="clearLogs"
        >
          清空日志
        </AppButton>
      </div>
      <AppEmptyState
        v-if="logsLoading"
        description="正在读取本地诊断日志…"
      />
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
      <AppEmptyState
        v-else
        description="暂无诊断日志。发起模型连接测试或生成报告后，可在这里查看请求指标。"
      />
    </AppCard>
  </div>
</template>
