<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { onBeforeRouteLeave } from 'vue-router'
import AppAlert from '../components/AppAlert.vue'
import AppBadge from '../components/AppBadge.vue'
import AppButton from '../components/AppButton.vue'
import AppCard from '../components/AppCard.vue'
import AppEmptyState from '../components/AppEmptyState.vue'
import AppField from '../components/AppField.vue'
import AppInput from '../components/AppInput.vue'
import AppTextarea from '../components/AppTextarea.vue'
import AppCheckbox from '../components/AppCheckbox.vue'
import AppSwitch from '../components/AppSwitch.vue'
import { getErrorMessage, isStylePreview } from '../services/command'
import { notify } from '../services/noticeService'
import {
  deleteAuthorIdentity,
  deleteRepository,
  getGitStatus,
  listAuthorIdentities,
  listRepositories,
  saveAuthorIdentity,
  saveGitSettings,
  saveRepository,
  selectDirectory,
  setRepositoryEnabled,
} from '../services/settingsService'
import { getUncommittedPolicy, saveUncommittedPolicy } from '../services/uncommittedService'
import { getDocumentPolicy, saveDocumentPolicy } from '../services/documentService'
import type { AuthorIdentity, GitStatus, Repository } from '../types/settings'
import { DEFAULT_UNCOMMITTED_POLICY } from '../types/uncommitted'
import { DEFAULT_DOCUMENT_POLICY } from '../types/document'

const previewMode = isStylePreview()
const repositories = ref<Repository[]>([])
const authors = ref<AuthorIdentity[]>([])
const gitStatus = ref<GitStatus | null>(null)
const repositoryForm = ref({ id: null as number | null, path: '', alias: '' })
const authorForm = ref({ id: null as number | null, email: '', username: '', aliases: '' })
const gitForm = ref({ gitPath: '', includeMerges: false, timeoutSeconds: 20 })
const loading = ref(true)
const saving = ref(false)
const errorMessage = ref('')
const successMessage = ref('')
const originalGitSettings = ref('{}')
const uncommittedPolicy = ref({ ...DEFAULT_UNCOMMITTED_POLICY })
const originalUncommittedPolicy = ref(JSON.stringify(DEFAULT_UNCOMMITTED_POLICY))
const documentPolicy = ref({ ...DEFAULT_DOCUMENT_POLICY })
const documentPatterns = ref('')
const originalDocumentPolicy = ref('{}')
const hasUnsavedChanges = computed(
  () =>
    repositoryForm.value.path.trim().length > 0 ||
    repositoryForm.value.alias.trim().length > 0 ||
    authorForm.value.email.trim().length > 0 ||
    authorForm.value.username.trim().length > 0 ||
    authorForm.value.aliases.trim().length > 0 ||
    JSON.stringify(gitForm.value) !== originalGitSettings.value ||
    JSON.stringify(uncommittedPolicy.value) !== originalUncommittedPolicy.value ||
    JSON.stringify({ policy: documentPolicy.value, patterns: documentPatterns.value }) !== originalDocumentPolicy.value,
)

async function load() {
  loading.value = true
  errorMessage.value = ''
  try {
    const [repositoryData, authorData, status, policy, documentLimits] = await Promise.all([
      listRepositories(),
      listAuthorIdentities(),
      getGitStatus(),
      getUncommittedPolicy(),
      getDocumentPolicy(),
    ])
    uncommittedPolicy.value = policy
    originalUncommittedPolicy.value = JSON.stringify(policy)
    documentPolicy.value = documentLimits
    documentPatterns.value = documentLimits.sensitivePatterns.join('\n')
    originalDocumentPolicy.value = JSON.stringify({ policy: documentLimits, patterns: documentPatterns.value })
    repositories.value = repositoryData
    authors.value = authorData
    gitStatus.value = status
    gitForm.value = {
      gitPath: status.path === 'git' ? '' : status.path,
      includeMerges: status.includeMerges,
      timeoutSeconds: status.timeoutSeconds,
    }
    originalGitSettings.value = JSON.stringify(gitForm.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    loading.value = false
  }
}

async function chooseRepository() {
  try {
    const path = await selectDirectory('选择本地 Git 仓库')
    if (path) {
      repositoryForm.value.path = path
      if (!repositoryForm.value.alias) {
        repositoryForm.value.alias = path.split(/[\\/]/).filter(Boolean).pop() || '本地仓库'
      }
    }
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
  }
}

async function submitRepository() {
  saving.value = true
  errorMessage.value = ''
  successMessage.value = ''
  try {
    await saveRepository(repositoryForm.value.id, {
      path: repositoryForm.value.path,
      alias: repositoryForm.value.alias,
    })
    successMessage.value = previewMode
      ? '虚构仓库配置已更新，仅保留在内存中。'
      : repositoryForm.value.id
        ? '仓库配置已更新。'
        : '仓库已添加并通过 Git 检测。'
    repositoryForm.value = { id: null, path: '', alias: '' }
    repositories.value = await listRepositories()
    notify.success(successMessage.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
  } finally {
    saving.value = false
  }
}

function editRepository(repository: Repository) {
  repositoryForm.value = { id: repository.id, path: repository.path, alias: repository.alias }
}

async function toggleRepository(repository: Repository, enabled: boolean) {
  try {
    await setRepositoryEnabled(repository.id, enabled)
    repository.enabled = enabled
    notify.success(enabled ? `仓库“${repository.alias}”已启用。` : `仓库“${repository.alias}”已停用。`)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
  }
}

async function removeRepository(repository: Repository) {
  if (!window.confirm(`确定移除“${repository.alias}”吗？已归档报告会保留，相关提交快照将删除。`)) {
    return
  }
  try {
    await deleteRepository(repository.id)
    repositories.value = await listRepositories()
    notify.success(successMessage.value)
    successMessage.value = '仓库配置已移除。'
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  }
}

async function submitAuthor() {
  saving.value = true
  errorMessage.value = ''
  successMessage.value = ''
  try {
    await saveAuthorIdentity(authorForm.value.id, {
      email: authorForm.value.email,
      username: authorForm.value.username,
      aliases: authorForm.value.aliases.split(/[,，]/).map((item) => item.trim()).filter(Boolean),
    })
    successMessage.value = previewMode ? '虚构作者身份已更新，仅保留在内存中。' : '作者身份已保存。'
    authorForm.value = { id: null, email: '', username: '', aliases: '' }
    authors.value = await listAuthorIdentities()
    notify.success(successMessage.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
  } finally {
    saving.value = false
  }
}

function editAuthor(author: AuthorIdentity) {
  authorForm.value = {
    id: author.id,
    email: author.email,
    username: author.username,
    aliases: author.aliases.join('，'),
  }
}

async function removeAuthor(author: AuthorIdentity) {
  if (!window.confirm(`确定删除作者身份“${author.email}”吗？`)) {
    return
  }
  try {
    await deleteAuthorIdentity(author.id)
    authors.value = await listAuthorIdentities()
    notify.success(successMessage.value)
    successMessage.value = '作者身份已删除。'
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  }
}

async function submitGitSettings() {
  saving.value = true
  errorMessage.value = ''
  successMessage.value = ''
  try {
    gitStatus.value = await saveGitSettings(gitForm.value)
    originalGitSettings.value = JSON.stringify(gitForm.value)
    successMessage.value = previewMode ? '预览 Git 设置已更新，未执行真实检测。' : 'Git 设置已保存并通过可用性检测。'
    notify.success(successMessage.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
  } finally {
    saving.value = false
  }
}

async function submitUncommittedPolicy() {
  saving.value = true
  errorMessage.value = ''
  successMessage.value = ''
  try {
    uncommittedPolicy.value = await saveUncommittedPolicy(uncommittedPolicy.value)
    originalUncommittedPolicy.value = JSON.stringify(uncommittedPolicy.value)
    successMessage.value = '代码片段限制已保存；发送仍需要逐文件加载、预览和勾选。'
    notify.success(successMessage.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
  } finally {
    saving.value = false
  }
}

async function submitDocumentPolicy() {
  saving.value = true
  errorMessage.value = ''
  successMessage.value = ''
  try {
    documentPolicy.value = await saveDocumentPolicy({
      ...documentPolicy.value,
      sensitivePatterns: documentPatterns.value.split('\n').map((item) => item.trim()).filter(Boolean),
    })
    documentPatterns.value = documentPolicy.value.sensitivePatterns.join('\n')
    originalDocumentPolicy.value = JSON.stringify({ policy: documentPolicy.value, patterns: documentPatterns.value })
    successMessage.value = '文档解析限制与敏感路径规则已保存；超限仍会明确拒绝，不会静默截断。'
    notify.success(successMessage.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
  } finally {
    saving.value = false
  }
}

onBeforeRouteLeave(() => {
  return !hasUnsavedChanges.value || window.confirm('仓库、作者或文档解析配置有未保存修改，确定离开吗？')
})

onMounted(load)
</script>

<template>
  <div class="settings-page">
    <header class="page-header">
      <div>
        <p class="eyebrow">
          本地采集配置
        </p>
        <h2>仓库和作者</h2>
        <p>只扫描明确配置的本地仓库，Git 操作全程只读。</p>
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
      description="正在读取仓库与作者配置…"
    />

    <template v-else>
      <AppCard
        title="Git 可执行文件"
        description="留空时自动检测 PATH 中的 Git；也可指定 git.exe 的完整路径。"
      >
        <template #actions>
          <AppBadge :tone="gitStatus?.available ? 'success' : 'warning'">
            {{ gitStatus?.available ? '可用' : '不可用' }}
          </AppBadge>
        </template>
        <p class="muted-text">
          {{ gitStatus?.version }}
        </p>
        <form
          class="form-grid"
          @submit.prevent="submitGitSettings"
        >
          <AppField
            for="git-path"
            label="Git 路径"
            class="full-width"
          >
            <AppInput
              id="git-path"
              v-model="gitForm.gitPath"
              type="text"
              placeholder="例如 C:\Program Files\Git\cmd\git.exe"
            />
          </AppField>
          <AppField
            for="git-timeout"
            label="命令超时（秒）"
          >
            <AppInput
              id="git-timeout"
              v-model.number="gitForm.timeoutSeconds"
              type="number"
              min="5"
              max="120"
              required
            />
          </AppField>
          <AppCheckbox
            v-model="gitForm.includeMerges"
            class="checkbox-field"
          >
            默认勾选合并提交
          </AppCheckbox>
          <div class="form-actions full-width">
            <AppButton
              variant="primary"
              type="submit"
              :loading="saving"
            >
              保存并检测
            </AppButton>
          </div>
        </form>
      </AppCard>

      <AppCard
        title="未提交代码片段限制"
        description="默认最多 3 个文件、单文件 12 KiB、合计 24 KiB；超限会拒绝发送，不会静默截断。"
      >
        <form
          class="form-grid three-columns"
          @submit.prevent="submitUncommittedPolicy"
        >
          <AppField
            for="policy-max-files"
            label="最多片段文件数"
          >
            <AppInput
              id="policy-max-files"
              v-model.number="uncommittedPolicy.maxFiles"
              type="number"
              min="1"
              max="10"
              required
            />
          </AppField>
          <AppField
            for="policy-max-file-kib"
            label="单文件上限（KiB）"
          >
            <AppInput
              id="policy-max-file-kib"
              v-model.number="uncommittedPolicy.maxFileKib"
              type="number"
              min="1"
              max="1024"
              required
            />
          </AppField>
          <AppField
            for="policy-max-total-kib"
            label="合计上限（KiB）"
          >
            <AppInput
              id="policy-max-total-kib"
              v-model.number="uncommittedPolicy.maxTotalKib"
              type="number"
              min="1"
              max="2048"
              required
            />
          </AppField>
          <div class="form-actions full-width">
            <AppButton
              type="submit"
              :loading="saving"
            >
              保存片段限制
            </AppButton>
          </div>
        </form>
      </AppCard>

      <AppCard
        title="文档解析限制"
        description="默认最多 10 个文档、单文件 2 MiB、单文档 50000 字符、合计 100000 字符；仅支持 DOCX、Markdown、TXT。"
      >
        <form
          class="form-grid"
          @submit.prevent="submitDocumentPolicy"
        >
          <AppField
            for="document-max-documents"
            label="每批最多文档数"
          >
            <AppInput
              id="document-max-documents"
              v-model.number="documentPolicy.maxDocuments"
              type="number"
              min="1"
              max="50"
              required
            />
          </AppField>
          <AppField
            for="document-max-file-kib"
            label="单文件上限（KiB）"
          >
            <AppInput
              id="document-max-file-kib"
              v-model.number="documentPolicy.maxFileKib"
              type="number"
              min="1"
              max="10240"
              required
            />
          </AppField>
          <AppField
            for="document-max-chars"
            label="单文档字符上限"
          >
            <AppInput
              id="document-max-chars"
              v-model.number="documentPolicy.maxDocumentChars"
              type="number"
              min="100"
              max="200000"
              required
            />
          </AppField>
          <AppField
            for="document-max-total-chars"
            label="本批合计字符上限"
          >
            <AppInput
              id="document-max-total-chars"
              v-model.number="documentPolicy.maxTotalChars"
              type="number"
              min="100"
              max="500000"
              required
            />
          </AppField>
          <AppField
            for="document-sensitive-patterns"
            label="追加敏感路径规则"
            help="每行一条，按路径小写文本匹配；默认密钥、凭据、依赖目录等规则始终生效。"
            class="full-width"
          >
            <AppTextarea
              id="document-sensitive-patterns"
              v-model="documentPatterns"
              rows="3"
              placeholder="例如：内部评审"
            />
          </AppField>
          <p class="field-help full-width">
            合计字符上限不能小于单文档上限。敏感规则只用于阻止读取，不会替换或改写文档原文。
          </p>
          <div class="form-actions full-width">
            <AppButton
              type="submit"
              :loading="saving"
            >
              保存文档解析限制
            </AppButton>
          </div>
        </form>
      </AppCard>

      <AppCard
        title="本地仓库"
        description="添加时会确认 Git 根目录；扫描覆盖本地分支，不执行联网或写操作。"
      >
        <template #actions>
          <AppBadge
            tone="brand"
            size="sm"
          >
            {{ repositories.length }} 个
          </AppBadge>
        </template>
        <form
          class="form-grid"
          @submit.prevent="submitRepository"
        >
          <AppField
            for="repository-alias"
            label="显示别名"
          >
            <AppInput
              id="repository-alias"
              v-model="repositoryForm.alias"
              type="text"
              maxlength="80"
              required
              placeholder="例如 实习项目"
            />
          </AppField>
          <AppField
            for="repository-path"
            label="仓库路径"
            class="path-field"
          >
            <AppInput
              id="repository-path"
              v-model="repositoryForm.path"
              type="text"
              required
              placeholder="选择或输入本地仓库目录"
            />
          </AppField>
          <div class="form-actions inline-actions">
            <AppButton @click="chooseRepository">
              选择目录
            </AppButton>
            <AppButton
              variant="primary"
              type="submit"
              :loading="saving"
            >
              {{ repositoryForm.id ? '保存修改' : '添加仓库' }}
            </AppButton>
            <AppButton
              v-if="repositoryForm.id"
              variant="text"
              @click="repositoryForm = { id: null, path: '', alias: '' }"
            >
              取消编辑
            </AppButton>
          </div>
        </form>
        <div
          v-if="repositories.length"
          class="record-list"
        >
          <article
            v-for="repository in repositories"
            :key="repository.id"
            class="record-row"
          >
            <div class="record-main">
              <strong>{{ repository.alias }}</strong>
              <span>{{ repository.path }}</span>
            </div>
            <AppSwitch
              :model-value="repository.enabled"
              class="switch-label"
              size="small"
              @update:model-value="toggleRepository(repository, $event)"
            >
              {{ repository.enabled ? '启用' : '停用' }}
            </AppSwitch>
            <AppButton
              variant="text"
              @click="editRepository(repository)"
            >
              编辑
            </AppButton>
            <AppButton
              variant="text"
              class="danger-text"
              @click="removeRepository(repository)"
            >
              移除
            </AppButton>
          </article>
        </div>
        <AppEmptyState
          v-else
          description="尚未配置仓库。配置仓库和作者后即可扫描提交。"
        />
      </AppCard>

      <AppCard
        title="作者身份"
        description="邮箱用于可靠匹配；用户名和别名用于补充识别 Git 中的名称变化。"
      >
        <template #actions>
          <AppBadge
            tone="brand"
            size="sm"
          >
            {{ authors.length }} 个
          </AppBadge>
        </template>
        <form
          class="form-grid three-columns"
          @submit.prevent="submitAuthor"
        >
          <AppField
            for="author-email"
            label="作者邮箱"
          >
            <AppInput
              id="author-email"
              v-model="authorForm.email"
              type="email"
              required
              placeholder="you@example.com"
            />
          </AppField>
          <AppField
            for="author-username"
            label="用户名"
          >
            <AppInput
              id="author-username"
              v-model="authorForm.username"
              type="text"
              placeholder="Git 用户名（可选）"
            />
          </AppField>
          <AppField
            for="author-aliases"
            label="别名"
          >
            <AppInput
              id="author-aliases"
              v-model="authorForm.aliases"
              type="text"
              placeholder="多个别名用逗号分隔"
            />
          </AppField>
          <div class="form-actions full-width">
            <AppButton
              variant="primary"
              type="submit"
              :loading="saving"
            >
              {{ authorForm.id ? '保存作者' : '添加作者' }}
            </AppButton>
            <AppButton
              v-if="authorForm.id"
              variant="text"
              @click="authorForm = { id: null, email: '', username: '', aliases: '' }"
            >
              取消编辑
            </AppButton>
          </div>
        </form>
        <div
          v-if="authors.length"
          class="record-list"
        >
          <article
            v-for="author in authors"
            :key="author.id"
            class="record-row"
          >
            <div class="record-main">
              <strong>{{ author.email }}</strong>
              <span>{{ [author.username, ...author.aliases].filter(Boolean).join('、') || '未配置名称别名' }}</span>
            </div>
            <AppButton
              variant="text"
              @click="editAuthor(author)"
            >
              编辑
            </AppButton>
            <AppButton
              variant="text"
              class="danger-text"
              @click="removeAuthor(author)"
            >
              删除
            </AppButton>
          </article>
        </div>
        <AppEmptyState
          v-else
          description="至少配置一个作者邮箱，避免把他人提交写入报告。"
        />
      </AppCard>
    </template>
  </div>
</template>
