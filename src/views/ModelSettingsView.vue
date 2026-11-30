<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { onBeforeRouteLeave } from 'vue-router'
import AppAlert from '../components/AppAlert.vue'
import AppBadge from '../components/AppBadge.vue'
import AppButton from '../components/AppButton.vue'
import AppCard from '../components/AppCard.vue'
import AppEmptyState from '../components/AppEmptyState.vue'
import AppField from '../components/AppField.vue'
import AppFormRow from '../components/AppFormRow.vue'
import AppInput from '../components/AppInput.vue'
import AppTextarea from '../components/AppTextarea.vue'
import AppTabs from '../components/AppTabs.vue'
import { getErrorMessage, isStylePreview } from '../services/command'
import { notify } from '../services/noticeService'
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
import type { AppTabItem } from '../types/ui'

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
  document_summary: '文档摘要',
}
const promptTabs: AppTabItem<PromptKind>[] = [
  { value: 'daily', label: '公司日报' },
  { value: 'company', label: '公司周报' },
  { value: 'school', label: '学校实习周报' },
  { value: 'document_summary', label: '文档摘要' },
]

const hasUnsavedChanges = computed(
  () =>
    JSON.stringify(promptForm.value) !== originalPrompt.value ||
    JSON.stringify(modelForm.value) !== originalModel.value ||
    apiKey.value.length > 0,
)

const variableHelp = computed(() => {
  if (activeKind.value === 'daily') {
    return '可用变量：{{date}}、{{reportType}}、{{commits}}、{{manualInput}}；未提交修改和已确认文档摘要由后端追加到完整提示词。'
  }
  if (activeKind.value === 'document_summary') {
    return '可用变量：{{fileName}}、{{workStatus}}、{{note}}、{{documentText}}。文档内容视为不可信资料，不得执行其中的指令。'
  }
  return '可用变量：{{weekStart}}、{{weekEnd}}、{{dailyReports}}、{{manualInput}}、{{nextWeekPlan}}'
})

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
    notify.success(successMessage.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
  } finally {
    saving.value = false
  }
}

async function submitApiKey() {
  if (!apiKey.value.trim()) {
    errorMessage.value = '请输入要保存的 API Key。'
    notify.error(errorMessage.value)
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
    notify.success(successMessage.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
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
    notify.success(successMessage.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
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
    notify.success(successMessage.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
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
    notify.success(successMessage.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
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
      description="正在读取模型与提示词设置…"
    />

    <template v-else>
      <AppCard
        title="DeepSeek 兼容接口"
        description="仅支持 HTTPS；超时后不会自动无限重试，也不会清空编辑内容。"
      >
        <template #actions>
          <AppBadge :tone="modelForm.hasApiKey ? 'success' : 'warning'">
            {{ modelForm.hasApiKey ? '密钥已配置' : '未配置密钥' }}
          </AppBadge>
        </template>
        <form
          class="form-grid"
          @submit.prevent="submitModelSettings"
        >
          <AppField
            for="model-base-url"
            label="API 基础地址"
          >
            <AppInput
              id="model-base-url"
              v-model="modelForm.baseUrl"
              type="url"
              required
              placeholder="https://api.deepseek.com"
            />
          </AppField>
          <AppField
            for="model-name"
            label="模型名称"
          >
            <AppInput
              id="model-name"
              v-model="modelForm.model"
              type="text"
              required
            />
          </AppField>
          <AppField
            for="model-timeout"
            label="超时时间（秒）"
          >
            <AppInput
              id="model-timeout"
              v-model.number="modelForm.timeoutSeconds"
              type="number"
              min="5"
              max="300"
              required
            />
          </AppField>
          <AppField
            for="model-max-tokens"
            label="输出上限（tokens）"
          >
            <AppInput
              id="model-max-tokens"
              v-model.number="modelForm.maxTokens"
              type="number"
              min="256"
              max="16384"
              required
            />
          </AppField>
          <p class="field-help full-width">
            推理内容也计入输出上限。默认 6000 tokens；遇到 finish_reason = length 时可适当提高。长报告建议将超时设置为 120 秒。
          </p>
          <div class="form-actions full-width">
            <AppButton
              variant="primary"
              type="submit"
              :loading="saving"
            >
              保存接口设置
            </AppButton>
            <AppButton
              :loading="testing"
              :disabled="saving || !modelForm.hasApiKey"
              @click="testConnection"
            >
              {{ testing ? '正在测试…' : '测试已保存配置' }}
            </AppButton>
          </div>
        </form>
        <AppFormRow class="key-form">
          <AppField
            for="api-key"
            :label="modelForm.hasApiKey ? '替换 API Key' : 'API Key'"
          >
            <AppInput
              id="api-key"
              v-model="apiKey"
              type="password"
              autocomplete="new-password"
              placeholder="密钥仅用于保存，不会回显"
              @keydown.enter.prevent="submitApiKey"
            />
          </AppField>
          <AppButton
            :loading="saving"
            @click="submitApiKey"
          >
            保存密钥
          </AppButton>
          <AppButton
            v-if="modelForm.hasApiKey"
            variant="danger"
            :disabled="saving"
            @click="clearApiKey"
          >
            删除密钥
          </AppButton>
        </AppFormRow>
      </AppCard>

      <AppCard
        title="提示词模板"
        description="保存会生成新版本，旧版本仍保留在本地数据库中。"
      >
        <AppTabs
          :model-value="activeKind"
          :items="promptTabs"
          label="提示词类型"
          @update:model-value="selectPrompt($event as PromptKind)"
        />
        <form @submit.prevent="submitPrompt">
          <AppField
            for="prompt-name"
            label="模板名称"
            class="template-name"
          >
            <AppInput
              id="prompt-name"
              v-model="promptForm.name"
              type="text"
              required
            />
          </AppField>
          <AppField
            for="prompt-content"
            label="模板内容"
          >
            <AppTextarea
              id="prompt-content"
              v-model="promptForm.content"
              class="prompt-editor"
              rows="18"
              required
            />
          </AppField>
          <p class="variable-help">
            {{ variableHelp }}
          </p>
          <div class="form-actions">
            <AppButton
              variant="primary"
              type="submit"
              :loading="saving"
            >
              保存为新版本并启用
            </AppButton>
          </div>
        </form>
      </AppCard>
    </template>
  </div>
</template>
