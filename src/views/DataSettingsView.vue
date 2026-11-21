<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { getErrorMessage } from '../services/command'
import { getDatabasePath } from '../services/settingsService'
import { backupDatabase, chooseDatabaseBackup, restoreDatabase } from '../services/systemService'

const databasePath = ref('')
const selectedBackup = ref('')
const busy = ref(false)
const errorMessage = ref('')
const successMessage = ref('')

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
        <div><h3>数据位置</h3><p>数据库不放在任何用户 Git 仓库中。</p></div><span class="count-badge">v0.0.1</span>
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
  </div>
</template>
