<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import AppAlert from './AppAlert.vue'
import AppBadge from './AppBadge.vue'
import AppButton from './AppButton.vue'
import AppCard from './AppCard.vue'
import AppEmptyState from './AppEmptyState.vue'
import AppField from './AppField.vue'
import AppSelect from './AppSelect.vue'
import AppCheckbox from './AppCheckbox.vue'
import { formatDateTime } from '../domain/date'
import {
  CHANGE_KIND_LABELS,
  STAGED_STATUS_LABELS,
  TEST_STATUS_LABELS,
  selectionInput,
  snippetSelectionError,
  snippetSize,
  snippetTotals,
} from '../domain/uncommitted'
import { getErrorMessage } from '../services/command'
import { notify } from '../services/noticeService'
import { getUncommittedSnippet, saveUncommittedSelection } from '../services/uncommittedService'
import type {
  TestStatus,
  UncommittedFile,
  UncommittedPolicy,
  UncommittedRepositoryResult,
  UncommittedSnapshot,
} from '../types/uncommitted'

const props = defineProps<{
  items: UncommittedRepositoryResult[]
  policy: UncommittedPolicy
  disabled?: boolean
}>()
const repositories = defineModel<UncommittedRepositoryResult[]>({ required: true })
const emit = defineEmits<{ busy: [boolean]; saved: [] }>()
const saving = ref(false)
const loadingIds = ref<number[]>([])
const errorMessage = ref('')
const notice = ref('')
const busy = computed(() => saving.value || loadingIds.value.length > 0)
const selectedFiles = computed(() => repositories.value.flatMap((item) => item.snapshot?.files || [])
  .filter((file) => file.selected).length)
const totals = computed(() => snippetTotals(repositories.value))

watch(busy, (value) => emit('busy', value), { immediate: true })

function copySnapshot(snapshot: UncommittedSnapshot): UncommittedSnapshot {
  return { ...snapshot, files: snapshot.files.map((file) => ({ ...file })) }
}

function replaceSnapshot(snapshot: UncommittedSnapshot) {
  repositories.value = repositories.value.map((item) => item.repositoryId === snapshot.repositoryId
    ? { ...item, snapshot }
    : item)
}

async function persist(snapshot: UncommittedSnapshot) {
  saving.value = true
  errorMessage.value = ''
  notice.value = ''
  try {
    const saved = await saveUncommittedSelection(selectionInput(snapshot))
    replaceSnapshot(saved)
    emit('saved')
    notice.value = '未提交修改的选择已保存。'
    notify.success(notice.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
  } finally {
    saving.value = false
  }
}

function changeMetadata(snapshot: UncommittedSnapshot, fileId: number, selected: boolean) {
  const draft = copySnapshot(snapshot)
  const file = draft.files.find((candidate) => candidate.id === fileId)
  if (!file || file.isSensitive || file.isBinary) return
  file.selected = selected
  if (!selected) file.includeInPrompt = false
  void persist(draft)
}

async function loadSnippet(snapshot: UncommittedSnapshot, file: UncommittedFile) {
  if (busy.value || props.disabled) return
  errorMessage.value = ''
  notice.value = ''
  loadingIds.value = [...loadingIds.value, file.id]
  try {
    const result = await getUncommittedSnippet(file.id)
    const draft = copySnapshot(snapshot)
    const target = draft.files.find((candidate) => candidate.id === file.id)
    if (target) {
      target.snippet = result.snippet
      target.snippetHash = result.snippetHash
      replaceSnapshot(draft)
    }
    notice.value = '片段已加载。请检查实际内容后，再单独勾选“发送此片段”。'
    notify.info(notice.value)
  } catch (error) {
    errorMessage.value = getErrorMessage(error)
    notify.error(errorMessage.value)
  } finally {
    loadingIds.value = loadingIds.value.filter((id) => id !== file.id)
  }
}

function changeSnippet(snapshot: UncommittedSnapshot, fileId: number, include: boolean) {
  const draft = copySnapshot(snapshot)
  const file = draft.files.find((candidate) => candidate.id === fileId)
  if (!file) return
  if (include) {
    const reason = snippetSelectionError(repositories.value, file, props.policy)
    if (reason) {
      errorMessage.value = reason
      notify.error(reason)
      return
    }
  }
  file.includeInPrompt = include
  void persist(draft)
}

function changeTestStatus(snapshot: UncommittedSnapshot, status: TestStatus) {
  if (status === 'passed' && !window.confirm('请确认你已人工验证这些修改。DevBrief 不会执行用户项目的测试，也不会自动判定测试通过。是否继续？')) return
  const draft = { ...snapshot, testStatus: status }
  void persist(draft)
}

function disabledReason(file: UncommittedFile): string | null {
  if (!file.selected) return '先勾选文件元数据，再选择代码片段。'
  return snippetSelectionError(repositories.value, file, props.policy)
}
</script>

<template>
  <AppCard
    title="未提交修改"
    description="默认只发送所选文件的路径、状态和增删行数；代码片段默认不发送。"
    class="uncommitted-picker"
  >
    <template #actions>
      <AppBadge
        tone="brand"
        size="sm"
      >
        已选 {{ selectedFiles }} 个文件
      </AppBadge>
    </template>
    <div class="uncommitted-policy">
      <span>片段 {{ totals.files }} / {{ policy.maxFiles }} 个文件</span>
      <span>{{ (totals.bytes / 1024).toFixed(1) }} / {{ policy.maxTotalKib }} KiB</span>
      <span>单文件不超过 {{ policy.maxFileKib }} KiB</span>
    </div>
    <AppAlert
      v-if="errorMessage"
      tone="error"
      :message="errorMessage"
    />
    <AppAlert
      v-if="notice"
      tone="success"
      :message="notice"
    />
    <div
      v-for="item in repositories"
      :key="item.repositoryId"
      class="uncommitted-repository"
    >
      <AppAlert
        v-if="item.error"
        tone="error"
      >
        <strong>{{ item.repositoryAlias }}：</strong>{{ item.error }}
      </AppAlert>
      <template v-if="item.snapshot">
        <div class="uncommitted-repository-heading">
          <div>
            <h4>{{ item.snapshot.repositoryAlias }}</h4>
            <p>扫描于 {{ formatDateTime(item.snapshot.scannedAt) }}，代表当时的工作区快照。</p>
          </div>
          <AppField
            :for="`uncommitted-test-${item.snapshot.repositoryId}`"
            label="测试状态"
            class="test-status-field"
          >
            <AppSelect
              :id="`uncommitted-test-${item.snapshot.repositoryId}`"
              :model-value="item.snapshot.testStatus"
              :disabled="disabled || saving"
              @update:model-value="changeTestStatus(item.snapshot!, $event as TestStatus)"
            >
              <el-option
                v-for="(label, status) in TEST_STATUS_LABELS"
                :key="status"
                :value="status"
                :label="label"
              >
                {{ label }}
              </el-option>
            </AppSelect>
          </AppField>
        </div>
        <p
          v-if="item.snapshot.testStatus === 'passed'"
          class="test-status-note"
        >
          “已通过”来自你的明确确认；DevBrief 未执行该仓库的测试。
        </p>
        <div
          v-if="item.snapshot.files.length"
          class="uncommitted-files"
        >
          <article
            v-for="file in item.snapshot.files"
            :key="file.id"
            class="uncommitted-file"
          >
            <div class="uncommitted-file-heading">
              <div class="uncommitted-file-select">
                <AppCheckbox
                  size="small"
                  :model-value="file.selected"
                  :disabled="disabled || saving || file.isSensitive || file.isBinary"
                  :aria-label="`选择文件 ${file.path}`"
                  @update:model-value="changeMetadata(item.snapshot!, file.id, $event)"
                />
                <code>{{ file.path }}</code>
              </div>
              <span class="file-change-kind">{{ CHANGE_KIND_LABELS[file.changeKind] }}</span>
            </div>
            <div class="uncommitted-file-meta">
              <span>{{ STAGED_STATUS_LABELS[file.stagedStatus] }}</span>
              <span class="lines-added">+{{ file.addedLines }}</span>
              <span class="lines-deleted">−{{ file.deletedLines }}</span>
              <span v-if="file.isSensitive">敏感文件已排除</span>
              <span v-else-if="file.isBinary">二进制文件已排除</span>
              <span v-else-if="file.changeKind === 'conflicted'">请先解决冲突</span>
            </div>
            <div
              v-if="!file.isSensitive && !file.isBinary && file.changeKind !== 'conflicted'"
              class="snippet-controls"
            >
              <AppButton
                variant="text"
                size="small"
                :loading="loadingIds.includes(file.id)"
                :disabled="disabled || busy"
                @click="loadSnippet(item.snapshot!, file)"
              >
                {{ loadingIds.includes(file.id) ? '正在读取…' : file.snippet ? '重新读取片段' : '查看代码片段' }}
              </AppButton>
              <AppCheckbox
                v-if="file.snippet"
                class="snippet-send-checkbox"
                size="small"
                :model-value="file.includeInPrompt"
                :disabled="disabled || saving || !!disabledReason(file)"
                @update:model-value="changeSnippet(item.snapshot!, file.id, $event)"
              >
                发送此片段
              </AppCheckbox>
            </div>
            <p
              v-if="!file.isSensitive && !file.isBinary && file.changeKind !== 'conflicted' && disabledReason(file)"
              class="snippet-reason"
            >
              {{ disabledReason(file) }}
            </p>
            <details
              v-if="file.snippet"
              class="snippet-details"
            >
              <summary>查看实际发送片段 · {{ (snippetSize(file) / 1024).toFixed(1) }} KiB</summary>
              <p>来源：{{ item.snapshot.repositoryAlias }} / {{ file.path }}</p>
              <pre>{{ file.snippet }}</pre>
            </details>
          </article>
        </div>
        <AppEmptyState
          v-else
          description="本次扫描没有发现未提交修改。没有提交或修改不代表没有工作，仍可填写手工工作内容。"
        />
      </template>
    </div>
    <AppEmptyState
      v-if="!repositories.length"
      description="尚未扫描未提交修改。扫描只读取工作区状态，不会暂存、提交或更改任何文件。"
    />
    <p class="field-help uncommitted-footnote">
      仅勾选文件不代表代码会发送；最终发送内容以生成前的完整提示词预览为准。
    </p>
  </AppCard>
</template>
