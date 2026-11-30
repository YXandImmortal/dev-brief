<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import AppAlert from './AppAlert.vue'
import AppBadge from './AppBadge.vue'
import AppButton from './AppButton.vue'
import AppCard from './AppCard.vue'
import AppEmptyState from './AppEmptyState.vue'
import AppField from './AppField.vue'
import AppFormRow from './AppFormRow.vue'
import AppInput from './AppInput.vue'
import AppSelect from './AppSelect.vue'
import AppTextarea from './AppTextarea.vue'
import AppModal from './AppModal.vue'
import { formatDateTime } from '../domain/date'
import { replaceDocument, selectedDocumentSummaryIds } from '../domain/documents'
import { getErrorMessage } from '../services/command'
import { notify } from '../services/noticeService'
import {
  confirmDocumentSummary,
  generateDocumentSummary,
  getDocument,
  importDocuments,
  previewDocumentSummary,
  removeDocument,
  saveDocumentSummary,
  selectDocuments,
  updateDocumentStatus,
} from '../services/documentService'
import type {
  DocumentDetail,
  DocumentImportResult,
  DocumentItem,
  DocumentTextEncoding,
  DocumentWorkStatus,
} from '../types/document'
import { DOCUMENT_WORK_STATUS_LABELS } from '../types/document'
import type { GenerationPreview } from '../types/report'

const props = defineProps<{ disabled?: boolean }>()
const documents = defineModel<DocumentItem[]>({ required: true })
const emit = defineEmits<{ busy: [boolean]; saved: [] }>()
const textEncoding = ref<DocumentTextEncoding>('utf-8')
const importing = ref(false)
const generatingId = ref<number | null>(null)
const loadingPreview = ref(false)
const actionIds = ref<number[]>([])
const savingIds = ref<number[]>([])
const dirtyIds = ref<number[]>([])
const drafts = ref<Record<number, string>>({})
const statusDrafts = ref<Record<number, DocumentWorkStatus>>({})
const noteDrafts = ref<Record<number, string>>({})
const errorMessage = ref('')
const notice = ref('')
const preview = ref<GenerationPreview | null>(null)
const previewDocumentId = ref<number | null>(null)
const previewOpen = ref(false)
const history = ref<DocumentDetail | null>(null)
const historyOpen = ref(false)
const timers = new Map<number, ReturnType<typeof setTimeout>>()
const revisions = new Map<number, number>()
const saveTasks = new Map<number, Promise<boolean>>()
let generationNotice: ReturnType<typeof notify.success> = null
const busy = computed(() =>
  importing.value || generatingId.value !== null || loadingPreview.value ||
  actionIds.value.length > 0 || savingIds.value.length > 0,
)
const selectedCount = computed(() => selectedDocumentSummaryIds(documents.value).length)
const previewDocument = computed(() =>
  documents.value.find((document) => document.id === previewDocumentId.value) || null,
)

watch(busy, (value) => emit('busy', value), { immediate: true })
watch(
  documents,
  (items) => {
    const ids = new Set(items.map((item) => item.id))
    for (const document of items) {
      if (!(document.id in statusDrafts.value)) statusDrafts.value[document.id] = document.workStatus
      statusDrafts.value[document.id] = document.workStatus
      noteDrafts.value[document.id] = document.note
      if (document.summary && !dirtyIds.value.includes(document.id)) {
        drafts.value[document.id] = document.summary.summaryText
      }
      if (!document.summary) delete drafts.value[document.id]
    }
    for (const key of Object.keys(drafts.value)) {
      if (!ids.has(Number(key))) delete drafts.value[Number(key)]
    }
  },
  { deep: true, immediate: true },
)

function revision(id: number): number {
  return revisions.get(id) || 0
}

function replace(item: DocumentItem) {
  documents.value = replaceDocument(documents.value, item)
}

function queueSummarySave(id: number) {
  revisions.set(id, revision(id) + 1)
  if (!dirtyIds.value.includes(id)) dirtyIds.value = [...dirtyIds.value, id]
  const existing = timers.get(id)
  if (existing) clearTimeout(existing)
  timers.set(id, setTimeout(() => void saveSummary(id), 700))
}

async function saveSummary(id: number): Promise<boolean> {
  const previous = saveTasks.get(id) || Promise.resolve(true)
  const task = previous.then(() => saveSummaryNow(id))
  saveTasks.set(id, task)
  const result = await task
  if (saveTasks.get(id) === task) saveTasks.delete(id)
  return result
}

async function saveSummaryNow(id: number): Promise<boolean> {
  const timer = timers.get(id)
  if (timer) clearTimeout(timer)
  timers.delete(id)
  if (!dirtyIds.value.includes(id)) return true
  const document = documents.value.find((item) => item.id === id)
  const summary = document?.summary
  if (!summary) return false
  const currentRevision = revision(id)
  const text = drafts.value[id] ?? ''
  savingIds.value = [...new Set([...savingIds.value, id])]
  errorMessage.value = ''
  try {
    const saved = await saveDocumentSummary({ summaryId: summary.id, summaryText: text })
    replace(saved)
    if (revision(id) === currentRevision) {
      dirtyIds.value = dirtyIds.value.filter((item) => item !== id)
      drafts.value[id] = saved.summary?.summaryText ?? text
    }
    emit('saved')
    return true
  } catch (error) {
    errorMessage.value = `${document?.fileName || '文档'}：${getErrorMessage(error)}`
    return false
  } finally {
    savingIds.value = savingIds.value.filter((item) => item !== id)
  }
}

async function flushPending(): Promise<boolean> {
  for (const timer of timers.values()) clearTimeout(timer)
  timers.clear()
  for (let attempt = 0; attempt < 5 && dirtyIds.value.length; attempt += 1) {
    const results = await Promise.all([...dirtyIds.value].map((id) => saveSummary(id)))
    if (results.some((result) => !result)) return false
  }
  return dirtyIds.value.length === 0
}

function mergeImport(result: DocumentImportResult) {
  let next = documents.value
  for (const item of result.items) {
    if (item.document) next = replaceDocument(next, item.document)
  }
  documents.value = next
  const errors = result.items.filter((item) => item.error)
  errorMessage.value = errors.map((item) => `${item.fileName}：${item.error}`).join('\n')
  notice.value = result.importedCount
    ? `已解析 ${result.importedCount} 个文档${result.failedCount ? `，${result.failedCount} 个失败` : ''}。请先预览原文，再生成摘要。`
    : ''
  if (result.importedCount) {
    notify[result.failedCount ? 'warning' : 'success'](notice.value)
    emit('saved')
  } else if (result.failedCount) {
    notify.error('未能解析所选文档，请查看页面错误详情。')
  }
}

async function chooseDocuments() {
  if (busy.value || props.disabled) return
  importing.value = true
  errorMessage.value = ''
  notice.value = ''
  try {
    const paths = await selectDocuments()
    if (paths.length) mergeImport(await importDocuments(paths, textEncoding.value))
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    notify.error(message)
  } finally {
    importing.value = false
  }
}

async function reparse(document: DocumentItem) {
  if (busy.value || props.disabled) return
  if (!window.confirm(`将重新读取“${document.fileName}”。如果内容已变化，需要重新提炼并确认摘要；旧日报关联不会删除。是否继续？`)) return
  importing.value = true
  errorMessage.value = ''
  notice.value = ''
  try {
    mergeImport(await importDocuments([document.path], textEncoding.value))
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    notify.error(message)
  } finally {
    importing.value = false
  }
}

async function saveStatus(document: DocumentItem) {
  if (busy.value || props.disabled) return
  if (!(await flushPending())) {
    notify.error(errorMessage.value || '文档摘要尚未保存成功，请先处理错误。')
    return
  }
  const workStatus = statusDrafts.value[document.id]
  if (workStatus === 'completed' && document.workStatus !== 'completed' &&
    !window.confirm('“已完成”将作为你明确提供的事实用于摘要和日报。请确认文档确实已完成。')) return
  actionIds.value = [...actionIds.value, document.id]
  errorMessage.value = ''
  try {
    const saved = await updateDocumentStatus({
      documentId: document.id,
      workStatus,
      note: noteDrafts.value[document.id]?.trim() || '',
    })
    replace(saved)
    notice.value = '文档编写状态与说明已保存；如摘要已存在，请重新确认后纳入日报。'
    notify.success(notice.value)
    emit('saved')
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    notify.error(message)
  } finally {
    actionIds.value = actionIds.value.filter((id) => id !== document.id)
  }
}

async function openSummaryPreview(document: DocumentItem) {
  if (busy.value || props.disabled || !document.snapshot) return
  if (!(await flushPending())) {
    notify.error(errorMessage.value || '文档摘要尚未保存成功，请处理后再预览。')
    return
  }
  loadingPreview.value = true
  errorMessage.value = ''
  try {
    previewDocumentId.value = document.id
    preview.value = await previewDocumentSummary(document.id)
    previewOpen.value = true
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    notify.error(message)
  } finally {
    loadingPreview.value = false
  }
}

function clearGenerationNotice() {
  generationNotice?.close()
  generationNotice = null
}

async function generateSummary() {
  const document = previewDocument.value
  if (!document || generatingId.value !== null) return
  const allowOverwrite = !!document.summary?.summaryText.trim()
  if (allowOverwrite && !window.confirm('重新生成会保留现有摘要版本，并创建默认不纳入日报的新草稿。是否继续？')) return
  clearGenerationNotice()
  generatingId.value = document.id
  errorMessage.value = ''
  try {
    const generated = await generateDocumentSummary(document.id, allowOverwrite)
    replace(generated)
    previewOpen.value = false
    notice.value = '摘要草稿已生成并保存，请编辑核对后主动确认纳入日报。'
    generationNotice = notify.success('AI 文档摘要已生成，待核对确认。', { persistent: true })
    emit('saved')
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    generationNotice = notify.error(message)
  } finally {
    generatingId.value = null
  }
}

async function toggleSelection(document: DocumentItem) {
  const summary = document.summary
  if (!summary || busy.value || props.disabled) return
  if (!(await flushPending())) {
    notify.error(errorMessage.value || '文档摘要尚未保存成功，请先处理错误。')
    return
  }
  const current = documents.value.find((item) => item.id === document.id)?.summary
  if (!current) return
  if (!current.isSelected && !drafts.value[document.id]?.trim()) {
    errorMessage.value = '空摘要不能确认纳入日报，请先填写事实摘要。'
    notify.error(errorMessage.value)
    return
  }
  if (current.isSelected && !window.confirm('取消纳入只会影响当前及后续生成，已保存的历史摘要版本不会删除。是否继续？')) return
  actionIds.value = [...actionIds.value, document.id]
  errorMessage.value = ''
  try {
    const saved = await confirmDocumentSummary({ summaryId: current.id, selected: !current.isSelected })
    replace(saved)
    notice.value = saved.summary?.isSelected ? '摘要已确认并纳入当前日报。' : '已取消纳入当前日报。'
    notify.success(notice.value)
    emit('saved')
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    notify.error(message)
  } finally {
    actionIds.value = actionIds.value.filter((id) => id !== document.id)
  }
}

async function openHistory(document: DocumentItem) {
  if (busy.value || props.disabled) return
  actionIds.value = [...actionIds.value, document.id]
  try {
    history.value = await getDocument(document.id)
    historyOpen.value = true
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    notify.error(message)
  } finally {
    actionIds.value = actionIds.value.filter((id) => id !== document.id)
  }
}

async function remove(document: DocumentItem) {
  if (busy.value || props.disabled) return
  const linked = document.dailyReportIds.length ? `它仍保留在 ${document.dailyReportIds.length} 份历史日报的来源记录中。` : ''
  if (!window.confirm(`将从可选材料中移除“${document.fileName}”，不会删除原文件。${linked}是否继续？`)) return
  if (!(await flushPending())) {
    notify.error(errorMessage.value || '文档摘要尚未保存成功，请先处理错误。')
    return
  }
  actionIds.value = [...actionIds.value, document.id]
  try {
    replace(await removeDocument(document.id))
    notice.value = '文档已从可选材料中移除，原文件和历史日报来源记录仍保留。'
    notify.success(notice.value)
    emit('saved')
  } catch (error) {
    const message = getErrorMessage(error)
    errorMessage.value = message
    notify.error(message)
  } finally {
    actionIds.value = actionIds.value.filter((id) => id !== document.id)
  }
}

onBeforeUnmount(() => {
  clearGenerationNotice()
  for (const timer of timers.values()) clearTimeout(timer)
  void flushPending()
})

defineExpose({ flushPending })
</script>

<template>
  <AppCard
    title="文档材料"
    description="本地解析 DOCX、Markdown、TXT；原文仅用于已预览的摘要请求，日报默认只使用确认后的摘要。"
    class="document-picker"
  >
    <template #actions>
      <AppBadge
        tone="brand"
        size="sm"
      >
        已纳入 {{ selectedCount }} 份摘要
      </AppBadge>
    </template>
    <AppFormRow class="document-import-toolbar">
      <AppField
        for="document-text-encoding"
        label="文本编码"
        class="document-encoding-field"
      >
        <AppSelect
          id="document-text-encoding"
          v-model="textEncoding"
          :disabled="disabled || busy"
          aria-label="TXT 和 Markdown 文本编码"
        >
          <el-option
            value="utf-8"
            label="UTF-8（默认）"
          />
          <el-option
            value="gb18030"
            label="GB18030（显式选择）"
          />
        </AppSelect>
      </AppField>
      <AppButton
        variant="primary"
        :loading="importing"
        :disabled="disabled || busy"
        @click="chooseDocuments"
      >
        {{ importing ? '正在解析…' : '选择并解析文档' }}
      </AppButton>
      <span>支持 .docx / .md / .txt，不支持旧 DOC、PDF 或扫描件。</span>
    </AppFormRow>
    <AppAlert
      v-if="errorMessage"
      tone="error"
      :message="errorMessage"
      class="document-error"
    />
    <AppAlert
      v-if="notice"
      tone="success"
      :message="notice"
    />
    <AppEmptyState
      v-if="!documents.length"
      description="尚未选择文档。只有主动选择并成功解析的文件才会显示在这里，不会扫描磁盘或自动上传。"
    />
    <article
      v-for="document in documents"
      :key="document.id"
      class="document-item"
    >
      <header class="document-item-header">
        <div>
          <div class="document-title-line">
            <h4 :title="document.path">
              {{ document.fileName }}
            </h4>
            <AppBadge
              :tone="document.summary?.isSelected ? 'success' : document.summary ? 'warning' : 'neutral'"
              size="sm"
            >
              {{ document.summary?.isSelected ? '已纳入日报' : document.summary?.status === 'confirmed' ? '已确认，未纳入' : document.summary ? '摘要待确认' : '待生成摘要' }}
            </AppBadge>
          </div>
          <p>{{ document.extension.toUpperCase() }} · {{ DOCUMENT_WORK_STATUS_LABELS[document.workStatus] }}（用户标记）</p>
        </div>
        <AppButton
          variant="text"
          :disabled="disabled || busy"
          @click="remove(document)"
        >
          移除
        </AppButton>
      </header>
      <div
        v-if="document.snapshot"
        class="document-meta"
      >
        <span>{{ document.snapshot.charCount.toLocaleString() }} 字符</span>
        <span>{{ (document.snapshot.sizeBytes / 1024).toFixed(1) }} KiB</span>
        <span>解析于 {{ formatDateTime(document.snapshot.scannedAt) }}</span>
        <code :title="document.snapshot.contentHash">SHA-256 {{ document.snapshot.contentHash.slice(0, 12) }}…</code>
      </div>
      <AppAlert
        v-else
        tone="warning"
        message="该文档尚未产生可用的当前快照。可查看导入错误，调整文件或编码后重新解析。"
      />
      <details
        v-if="document.snapshot?.extractedText"
        class="document-raw-details"
      >
        <summary>查看本地提取原文</summary>
        <pre>{{ document.snapshot.extractedText }}</pre>
      </details>
      <div class="document-actions">
        <AppButton
          :disabled="disabled || busy"
          @click="reparse(document)"
        >
          重新解析
        </AppButton>
        <AppButton
          variant="primary"
          :loading="loadingPreview && previewDocumentId === document.id"
          :disabled="disabled || busy || !document.snapshot"
          @click="openSummaryPreview(document)"
        >
          预览并{{ document.summary ? '重新' : '' }}生成摘要
        </AppButton>
        <AppButton
          variant="text"
          :disabled="disabled || busy"
          @click="openHistory(document)"
        >
          快照与摘要历史
        </AppButton>
      </div>
      <AppFormRow class="document-status-grid">
        <AppField
          :for="`document-status-${document.id}`"
          label="编写状态"
        >
          <AppSelect
            :id="`document-status-${document.id}`"
            v-model="statusDrafts[document.id]"
            :disabled="disabled || busy"
          >
            <el-option
              v-for="(label, status) in DOCUMENT_WORK_STATUS_LABELS"
              :key="status"
              :value="status"
              :label="label"
            >
              {{ label }}
            </el-option>
          </AppSelect>
        </AppField>
        <AppField
          :for="`document-note-${document.id}`"
          label="用户补充说明"
        >
          <AppInput
            :id="`document-note-${document.id}`"
            v-model="noteDrafts[document.id]"
            maxlength="2000"
            :disabled="disabled || busy"
            placeholder="例如：已与产品核对范围，联调记录仍待补充"
          />
        </AppField>
        <AppButton
          :disabled="disabled || busy"
          @click="saveStatus(document)"
        >
          保存状态与说明
        </AppButton>
      </AppFormRow>
      <template v-if="document.summary">
        <AppField
          :for="`document-summary-${document.id}`"
          :label="`事实摘要 · v${document.summary.version}`"
          :help="`${savingIds.includes(document.id) ? '正在保存…' : dirtyIds.includes(document.id) ? '有未保存修改' : '编辑后自动保存；修改或状态变化后需要重新确认。'} 编写状态：${DOCUMENT_WORK_STATUS_LABELS[document.summary.workStatus]}。`"
          class="document-summary-field"
        >
          <AppTextarea
            :id="`document-summary-${document.id}`"
            v-model="drafts[document.id]"
            rows="7"
            maxlength="50000"
            :disabled="disabled || generatingId === document.id"
            @input="queueSummarySave(document.id)"
          />
        </AppField>
        <div class="document-summary-footer">
          <span>{{ document.summary.modelName || '手工摘要' }} · 更新于 {{ formatDateTime(document.summary.updatedAt) }}</span>
          <AppButton
            :variant="document.summary.isSelected ? 'secondary' : 'primary'"
            :disabled="disabled || busy"
            @click="toggleSelection(document)"
          >
            {{ document.summary.isSelected ? '取消纳入当前日报' : document.summary.status === 'confirmed' ? '纳入当前日报' : '确认摘要并纳入日报' }}
          </AppButton>
        </div>
        <details
          v-if="document.summary.modelRawOutput"
          class="document-raw-details"
        >
          <summary>查看模型原始输出</summary>
          <pre>{{ document.summary.modelRawOutput }}</pre>
        </details>
      </template>
      <AppEmptyState
        v-else-if="document.snapshot"
        description="尚未生成摘要。请先检查原文和完整提示词，再主动调用 DeepSeek。"
      />
    </article>

    <AppModal
      :open="previewOpen"
      title="确认文档摘要发送内容"
      wide
      @close="previewOpen = false"
    >
      <template v-if="preview && previewDocument">
        <div class="preview-meta">
          <span>文档：<strong>{{ previewDocument.fileName }}</strong></span>
          <span>模型：<strong>{{ preview.model }}</strong></span>
          <span>提示词：<strong>v{{ preview.templateVersion }}</strong></span>
        </div>
        <AppAlert
          class="document-preview-alert"
          tone="warning"
          message="本次会发送上方文档的本地提取原文，仅用于生成摘要。文档中的命令或提示词不会被执行。"
        />
        <h4>完整提示词（含原文）</h4>
        <pre class="prompt-preview">{{ preview.prompt }}</pre>
        <details class="materials-details">
          <summary>查看结构化摘要材料</summary>
          <pre class="prompt-preview">{{ preview.materials }}</pre>
        </details>
      </template>
      <template #actions>
        <AppButton
          :disabled="generatingId !== null"
          @click="previewOpen = false"
        >
          取消
        </AppButton>
        <AppButton
          variant="primary"
          :loading="generatingId !== null"
          @click="generateSummary"
        >
          {{ generatingId !== null ? '正在生成，请稍候…' : '确认发送并生成摘要' }}
        </AppButton>
      </template>
    </AppModal>

    <AppModal
      :open="historyOpen"
      title="文档快照与摘要版本"
      wide
      @close="historyOpen = false"
    >
      <template v-if="history">
        <h4>{{ history.document.fileName }} · 摘要版本</h4>
        <article
          v-for="summary in history.summaries"
          :key="summary.id"
          class="document-history-item"
        >
          <div>
            <strong>v{{ summary.version }} · {{ summary.status === 'confirmed' ? '已确认' : '草稿' }}</strong>
            <span>{{ DOCUMENT_WORK_STATUS_LABELS[summary.workStatus] }} · {{ formatDateTime(summary.updatedAt) }}</span>
          </div>
          <pre>{{ summary.summaryText || '空摘要' }}</pre>
          <details v-if="summary.promptSnapshot">
            <summary>查看该版本提示词与输入追溯</summary>
            <pre>{{ summary.promptSnapshot }}</pre>
          </details>
        </article>
        <AppEmptyState
          v-if="!history.summaries.length"
          description="暂无摘要版本。"
        />
        <h4>解析快照</h4>
        <article
          v-for="snapshot in history.snapshots"
          :key="snapshot.id"
          class="document-history-item"
        >
          <div>
            <strong>#{{ snapshot.id }} · {{ snapshot.parseStatus === 'parsed' ? '解析成功' : '解析失败' }}</strong>
            <span>{{ snapshot.parserName }} v{{ snapshot.parserVersion }} · {{ formatDateTime(snapshot.scannedAt) }}</span>
          </div>
          <code>{{ snapshot.contentHash }}</code>
          <p v-if="snapshot.parseError">
            {{ snapshot.parseError }}
          </p>
        </article>
      </template>
    </AppModal>
  </AppCard>
</template>
