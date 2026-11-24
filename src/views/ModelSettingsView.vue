<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { onBeforeRouteLeave } from 'vue-router'
import { getErrorMessage, isStylePreview } from '../services/command'
import { testModelConnection } from '../services/reportService'
import {
  deleteApiKey,
  getModelSettings,
  listPromptTemplates,
  saveApiKey,
  saveModelSettings,
  savePromptTemplate,
} from '../services/settingsService'
import type { ModelSettings, PromptKind, PromptTemplate } from '../types/settings'

const previewMode = isStylePreview()
const modelForm = ref<ModelSettings>({
  baseUrl: 'https://api.deepseek.com',
  model: 'deepseek-chat',
  timeoutSeconds: 120,
  maxTokens: 6000,
  hasApiKey: false,
})
const apiKey = ref('')
const templates = ref<PromptTemplate[]>([])
const activeKind = ref<PromptKind>('daily')
const promptForm = ref({ name: '', content: '' })
const loading = ref(true)
const saving = ref(false)
const testing = ref(false)
const errorMessage = ref('')
const successMessage = ref('')
const originalPrompt = ref('')
const originalModel = ref('')

const kindLabels: Record<PromptKind, string> = {
  daily: '公司日报',
  company: '公司周报',
  school: '学校实习周报',
}

const hasUnsavedChanges = computed(
  () =>
    JSON.stringify(promptForm.value) !== originalPrompt.value ||
    JSON.stringify(modelForm.value) !== originalModel.value ||
    apiKey.value.length > 0,
)

const variableHelp = computed(() =>
  activeKind.value === 'daily'
    ? '可用变量：{{date}}、{{reportType}}、{{commits}}、{{manualInput}}'
    : '可用变量：{{weekStart}}、{{weekEnd}}、{{dailyReports}}、{{manualInput}}、{{nextWeekPlan}}',
)

async function load() {
  loading.value = true
  errorMessage.value = ''
  try {
    const [settings, promptData] = await Promise.all([getModelSettings(), listPromptTemplates()])
    modelForm.value = settings
    originalModel.value = JSON.stringify(settings)
    templates.value = promptData
    selectPrompt(activeKind.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    loading.value = false
  }
}

function selectPrompt(kind: PromptKind) {
  activeKind.value = kind
  const template = templates.value.find((item) => item.kind === kind)
  promptForm.value = { name: template?.name || '', content: template?.content || '' }
  originalPrompt.value = JSON.stringify(promptForm.value)
}

async function submitModelSettings() {
  saving.value = true
  clearMessages()
  try {
    modelForm.value = await saveModelSettings({
      baseUrl: modelForm.value.baseUrl,
      model: modelForm.value.model,
      timeoutSeconds: modelForm.value.timeoutSeconds,
      maxTokens: modelForm.value.maxTokens,
    })
    originalModel.value = JSON.stringify(modelForm.value)
    successMessage.value = previewMode ? '预览接口设置已更新，仅保留在内存中。' : '模型地址、名称、超时和输出上限已保存。'
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    saving.value = false
  }
}

async function submitApiKey() {
  if (!apiKey.value.trim()) {
    errorMessage.value = '请输入要保存的 API Key。'
    return
  }
  saving.value = true
  clearMessages()
  try {
    modelForm.value = await saveApiKey(apiKey.value)
    originalModel.value = JSON.stringify(modelForm.value)
    apiKey.value = ''
    successMessage.value = previewMode
      ? '样式预览：仅切换密钥配置外观，未保存任何凭据。'
      : 'API Key 已保存到 Windows 凭据管理器，页面不会回显密钥。'
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    saving.value = false
  }
}

async function clearApiKey() {
  if (!window.confirm('确定从 Windows 凭据管理器删除 DeepSeek API Key 吗？')) {
    return
  }
  saving.value = true
  clearMessages()
  try {
    modelForm.value = await deleteApiKey()
    originalModel.value = JSON.stringify(modelForm.value)
    successMessage.value = previewMode ? '样式预览：已清除内存中的密钥配置外观。' : 'API Key 已删除。'
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    saving.value = false
  }
}

async function testConnection() {
  testing.value = true
  clearMessages()
  try {
    const result = await testModelConnection()
    successMessage.value = result.message
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    testing.value = false
  }
}

async function submitPrompt() {
  saving.value = true
  clearMessages()
  try {
    await savePromptTemplate({ kind: activeKind.value, ...promptForm.value })
    templates.value = await listPromptTemplates()
    selectPrompt(activeKind.value)
    successMessage.value = `${kindLabels[activeKind.value]}模板已保存为新版本并启用。`
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    saving.value = false
  }
}

function clearMessages() {
  errorMessage.value = ''
  successMessage.value = ''
}

onBeforeRouteLeave(() => {
  return !hasUnsavedChanges.value || window.confirm('当前设置或提示词有未保存修改，确定离开吗？')
})

onMounted(load)
</script>

<template>
  <div class="settings-page">
    <header class="page-header">
      <div>
        <p class="eyebrow">
          草稿生成配置
        </p>
        <h2>模型与提示词</h2>
        <p>请求由 Rust 后端发起；密钥只保存在 Windows 凭据管理器。</p>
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
      正在读取模型与提示词设置…
    </div>

    <template v-else>
      <section class="settings-card">
        <div class="card-heading">
          <div>
            <h3>DeepSeek 兼容接口</h3>
            <p>仅支持 HTTPS；超时后不会自动无限重试，也不会清空编辑内容。</p>
          </div>
          <span
            class="status-tag"
            :class="modelForm.hasApiKey ? 'archived' : 'draft'"
          >
            {{ modelForm.hasApiKey ? '密钥已配置' : '未配置密钥' }}
          </span>
        </div>
        <form
          class="form-grid"
          @submit.prevent="submitModelSettings"
        >
          <label class="form-field">
            <span>API 基础地址</span>
            <input
              v-model="modelForm.baseUrl"
              type="url"
              required
              placeholder="https://api.deepseek.com"
            >
          </label>
          <label class="form-field">
            <span>模型名称</span>
            <input
              v-model="modelForm.model"
              type="text"
              required
            >
          </label>
          <label class="form-field">
            <span>超时时间（秒）</span>
            <input
              v-model.number="modelForm.timeoutSeconds"
              type="number"
              min="5"
              max="300"
              required
            >
          </label>
          <label class="form-field">
            <span>输出上限（tokens）</span>
            <input
              v-model.number="modelForm.maxTokens"
              type="number"
              min="256"
              max="16384"
              required
            >
          </label>
          <p class="field-help full-width">
            推理内容也计入输出上限。默认 6000 tokens；遇到 finish_reason = length 时可适当提高。长报告建议将超时设置为 120 秒。
          </p>
          <div class="form-actions full-width">
            <button
              class="primary-button"
              type="submit"
              :disabled="saving"
            >
              保存接口设置
            </button>
            <button
              class="secondary-button"
              type="button"
              :disabled="testing || !modelForm.hasApiKey"
              @click="testConnection"
            >
              {{ testing ? '正在测试…' : '测试已保存配置' }}
            </button>
          </div>
        </form>
        <div class="key-form">
          <label class="form-field">
            <span>{{ modelForm.hasApiKey ? '替换 API Key' : 'API Key' }}</span>
            <input
              v-model="apiKey"
              type="password"
              autocomplete="new-password"
              placeholder="密钥仅用于保存，不会回显"
              @keydown.enter.prevent="submitApiKey"
            >
          </label>
          <button
            class="secondary-button"
            type="button"
            :disabled="saving"
            @click="submitApiKey"
          >
            保存密钥
          </button>
          <button
            v-if="modelForm.hasApiKey"
            class="danger-button"
            type="button"
            :disabled="saving"
            @click="clearApiKey"
          >
            删除密钥
          </button>
        </div>
      </section>

      <section class="settings-card">
        <div class="card-heading">
          <div>
            <h3>提示词模板</h3>
            <p>保存会生成新版本，旧版本仍保留在本地数据库中。</p>
          </div>
        </div>
        <div
          class="tab-list"
          role="tablist"
          aria-label="提示词类型"
        >
          <button
            v-for="kind in (['daily', 'company', 'school'] as PromptKind[])"
            :key="kind"
            class="tab-button"
            :class="{ active: activeKind === kind }"
            type="button"
            role="tab"
            :aria-selected="activeKind === kind"
            @click="selectPrompt(kind)"
          >
            {{ kindLabels[kind] }}
          </button>
        </div>
        <form @submit.prevent="submitPrompt">
          <label class="form-field template-name">
            <span>模板名称</span>
            <input
              v-model="promptForm.name"
              type="text"
              required
            >
          </label>
          <label class="form-field">
            <span>模板内容</span>
            <textarea
              v-model="promptForm.content"
              class="prompt-editor"
              rows="18"
              required
            />
          </label>
          <p class="variable-help">
            {{ variableHelp }}
          </p>
          <div class="form-actions">
            <button
              class="primary-button"
              type="submit"
              :disabled="saving"
            >
              保存为新版本并启用
            </button>
          </div>
        </form>
      </section>
    </template>
  </div>
</template>
