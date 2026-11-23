<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { onBeforeRouteLeave } from 'vue-router'
import { getErrorMessage, isStylePreview } from '../services/command'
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
import type { AuthorIdentity, GitStatus, Repository } from '../types/settings'
import { DEFAULT_UNCOMMITTED_POLICY } from '../types/uncommitted'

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
const hasUnsavedChanges = computed(
  () =>
    repositoryForm.value.path.trim().length > 0 ||
    repositoryForm.value.alias.trim().length > 0 ||
    authorForm.value.email.trim().length > 0 ||
    authorForm.value.username.trim().length > 0 ||
    authorForm.value.aliases.trim().length > 0 ||
    JSON.stringify(gitForm.value) !== originalGitSettings.value ||
    JSON.stringify(uncommittedPolicy.value) !== originalUncommittedPolicy.value,
)

async function load() {
  loading.value = true
  errorMessage.value = ''
  try {
    const [repositoryData, authorData, status, policy] = await Promise.all([
      listRepositories(),
      listAuthorIdentities(),
      getGitStatus(),
      getUncommittedPolicy(),
    ])
    uncommittedPolicy.value = policy
    originalUncommittedPolicy.value = JSON.stringify(policy)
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
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    saving.value = false
  }
}

function editRepository(repository: Repository) {
  repositoryForm.value = { id: repository.id, path: repository.path, alias: repository.alias }
}

async function toggleRepository(repository: Repository, event: Event) {
  const enabled = (event.target as HTMLInputElement).checked
  try {
    await setRepositoryEnabled(repository.id, enabled)
    repository.enabled = enabled
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  }
}

async function removeRepository(repository: Repository) {
  if (!window.confirm(`确定移除“${repository.alias}”吗？已归档报告会保留，相关提交快照将删除。`)) {
    return
  }
  try {
    await deleteRepository(repository.id)
    repositories.value = await listRepositories()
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
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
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
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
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
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
  } finally {
    saving.value = false
  }
}

onBeforeRouteLeave(() => {
  return !hasUnsavedChanges.value || window.confirm('仓库或作者配置有未保存修改，确定离开吗？')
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
      正在读取仓库与作者配置…
    </div>

    <template v-else>
      <section class="settings-card">
        <div class="card-heading">
          <div>
            <h3>Git 可执行文件</h3>
            <p>留空时自动检测 PATH 中的 Git；也可指定 git.exe 的完整路径。</p>
          </div>
          <span
            class="status-tag"
            :class="gitStatus?.available ? 'archived' : 'draft'"
          >
            {{ gitStatus?.available ? '可用' : '不可用' }}
          </span>
        </div>
        <p class="muted-text">
          {{ gitStatus?.version }}
        </p>
        <form
          class="form-grid"
          @submit.prevent="submitGitSettings"
        >
          <label class="form-field full-width">
            <span>Git 路径</span>
            <input
              v-model="gitForm.gitPath"
              type="text"
              placeholder="例如 C:\Program Files\Git\cmd\git.exe"
            >
          </label>
          <label class="form-field">
            <span>命令超时（秒）</span>
            <input
              v-model.number="gitForm.timeoutSeconds"
              type="number"
              min="5"
              max="120"
              required
            >
          </label>
          <label class="checkbox-field">
            <input
              v-model="gitForm.includeMerges"
              type="checkbox"
            >
            默认勾选合并提交
          </label>
          <div class="form-actions full-width">
            <button
              class="primary-button"
              type="submit"
              :disabled="saving"
            >
              保存并检测
            </button>
          </div>
        </form>
      </section>

      <section class="settings-card">
        <div class="card-heading">
          <div>
            <h3>未提交代码片段限制</h3>
            <p>默认最多 3 个文件、单文件 12 KiB、合计 24 KiB；超限会拒绝发送，不会静默截断。</p>
          </div>
        </div>
        <form
          class="form-grid three-columns"
          @submit.prevent="submitUncommittedPolicy"
        >
          <label class="form-field">
            <span>最多片段文件数</span>
            <input
              v-model.number="uncommittedPolicy.maxFiles"
              type="number"
              min="1"
              max="10"
              required
            >
          </label>
          <label class="form-field">
            <span>单文件上限（KiB）</span>
            <input
              v-model.number="uncommittedPolicy.maxFileKib"
              type="number"
              min="1"
              max="1024"
              required
            >
          </label>
          <label class="form-field">
            <span>合计上限（KiB）</span>
            <input
              v-model.number="uncommittedPolicy.maxTotalKib"
              type="number"
              min="1"
              max="2048"
              required
            >
          </label>
          <div class="form-actions full-width">
            <button
              class="secondary-button"
              type="submit"
              :disabled="saving"
            >
              保存片段限制
            </button>
          </div>
        </form>
      </section>

      <section class="settings-card">
        <div class="card-heading">
          <div>
            <h3>本地仓库</h3>
            <p>添加时会确认 Git 根目录；扫描覆盖本地分支，不执行联网或写操作。</p>
          </div>
          <span class="count-badge">{{ repositories.length }} 个</span>
        </div>
        <form
          class="form-grid"
          @submit.prevent="submitRepository"
        >
          <label class="form-field">
            <span>显示别名</span>
            <input
              v-model="repositoryForm.alias"
              type="text"
              maxlength="80"
              required
              placeholder="例如 实习项目"
            >
          </label>
          <label class="form-field path-field">
            <span>仓库路径</span>
            <input
              v-model="repositoryForm.path"
              type="text"
              required
              placeholder="选择或输入本地仓库目录"
            >
          </label>
          <div class="form-actions inline-actions">
            <button
              class="secondary-button"
              type="button"
              @click="chooseRepository"
            >
              选择目录
            </button>
            <button
              class="primary-button"
              type="submit"
              :disabled="saving"
            >
              {{ repositoryForm.id ? '保存修改' : '添加仓库' }}
            </button>
            <button
              v-if="repositoryForm.id"
              class="text-button"
              type="button"
              @click="repositoryForm = { id: null, path: '', alias: '' }"
            >
              取消编辑
            </button>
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
            <label class="switch-label">
              <input
                type="checkbox"
                :checked="repository.enabled"
                @change="toggleRepository(repository, $event)"
              >
              {{ repository.enabled ? '启用' : '停用' }}
            </label>
            <button
              class="text-button"
              type="button"
              @click="editRepository(repository)"
            >
              编辑
            </button>
            <button
              class="text-button danger-text"
              type="button"
              @click="removeRepository(repository)"
            >
              移除
            </button>
          </article>
        </div>
        <p
          v-else
          class="empty-text"
        >
          尚未配置仓库。配置仓库和作者后即可扫描提交。
        </p>
      </section>

      <section class="settings-card">
        <div class="card-heading">
          <div>
            <h3>作者身份</h3>
            <p>邮箱用于可靠匹配；用户名和别名用于补充识别 Git 中的名称变化。</p>
          </div>
          <span class="count-badge">{{ authors.length }} 个</span>
        </div>
        <form
          class="form-grid three-columns"
          @submit.prevent="submitAuthor"
        >
          <label class="form-field">
            <span>作者邮箱</span>
            <input
              v-model="authorForm.email"
              type="email"
              required
              placeholder="you@example.com"
            >
          </label>
          <label class="form-field">
            <span>用户名</span>
            <input
              v-model="authorForm.username"
              type="text"
              placeholder="Git 用户名（可选）"
            >
          </label>
          <label class="form-field">
            <span>别名</span>
            <input
              v-model="authorForm.aliases"
              type="text"
              placeholder="多个别名用逗号分隔"
            >
          </label>
          <div class="form-actions full-width">
            <button
              class="primary-button"
              type="submit"
              :disabled="saving"
            >
              {{ authorForm.id ? '保存作者' : '添加作者' }}
            </button>
            <button
              v-if="authorForm.id"
              class="text-button"
              type="button"
              @click="authorForm = { id: null, email: '', username: '', aliases: '' }"
            >
              取消编辑
            </button>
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
            <button
              class="text-button"
              type="button"
              @click="editAuthor(author)"
            >
              编辑
            </button>
            <button
              class="text-button danger-text"
              type="button"
              @click="removeAuthor(author)"
            >
              删除
            </button>
          </article>
        </div>
        <p
          v-else
          class="empty-text"
        >
          至少配置一个作者邮箱，避免把他人提交写入报告。
        </p>
      </section>
    </template>
  </div>
</template>
