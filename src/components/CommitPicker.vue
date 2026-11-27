<script setup lang="ts">
import { computed } from 'vue'
import AppAlert from './AppAlert.vue'
import AppBadge from './AppBadge.vue'
import AppCard from './AppCard.vue'
import AppEmptyState from './AppEmptyState.vue'
import AppCheckbox from './AppCheckbox.vue'
import { formatDateTime } from '../domain/date'
import type { CommitSnapshot, RepositoryScanResult } from '../types/git'

const props = defineProps<{
  commits: CommitSnapshot[]
  repositories: RepositoryScanResult[]
  scanning: boolean
  disabled?: boolean
}>()
const selectedIds = defineModel<number[]>({ required: true })

const groups = computed(() => {
  const grouped = new Map<string, CommitSnapshot[]>()
  for (const commit of props.commits) {
    const commits = grouped.get(commit.repositoryAlias) || []
    commits.push(commit)
    grouped.set(commit.repositoryAlias, commits)
  }
  return [...grouped.entries()].map(([alias, commits]) => ({ alias, commits }))
})

function toggle(commitId: number, checked: boolean) {
  selectedIds.value = checked
    ? [...new Set([...selectedIds.value, commitId])]
    : selectedIds.value.filter((id) => id !== commitId)
}
</script>

<template>
  <AppCard
    title="当天 Git 提交"
    description="按本机日期和提交者时间统计本地分支；只有勾选的提交会发送给模型。"
    class="commit-picker"
  >
    <template #actions>
      <AppBadge
        tone="brand"
        size="sm"
      >
        已选 {{ selectedIds.length }} / {{ commits.length }}
      </AppBadge>
    </template>

    <div
      v-if="repositories.some((item) => item.error)"
      class="scan-errors"
    >
      <AppAlert
        v-for="item in repositories.filter((entry) => entry.error)"
        :key="item.repositoryId"
        tone="error"
      >
        <strong>{{ item.repositoryAlias }}：</strong>{{ item.error }}
      </AppAlert>
    </div>
    <AppEmptyState
      v-if="scanning"
      description="正在扫描配置仓库，请稍候…"
    />
    <template v-else-if="groups.length">
      <div
        v-for="group in groups"
        :key="group.alias"
        class="commit-group"
      >
        <h4>{{ group.alias }}</h4>
        <div
          v-for="commit in group.commits"
          :key="commit.id"
          class="commit-row"
        >
          <AppCheckbox
            size="small"
            :model-value="selectedIds.includes(commit.id)"
            :disabled="disabled"
            :aria-label="`选择提交 ${commit.subject}`"
            @update:model-value="toggle(commit.id, $event)"
          />
          <div class="commit-content">
            <div class="commit-title">
              <strong>{{ commit.subject }}</strong>
              <span
                v-if="commit.isMerge"
                class="merge-badge"
              >合并</span>
            </div>
            <div class="commit-meta">
              <code>{{ commit.shortHash }}</code>
              <span>{{ commit.authorName }}</span>
              <time>{{ formatDateTime(commit.committedAt) }}</time>
              <span v-if="commit.branches.length">{{ commit.branches.join('、') }}</span>
            </div>
            <details v-if="commit.body.trim() !== commit.subject.trim()">
              <summary>完整提交说明</summary>
              <pre>{{ commit.body }}</pre>
            </details>
          </div>
        </div>
      </div>
    </template>
    <AppEmptyState
      v-else
      description="当前没有已扫描提交。空提交日属于正常情况，不代表没有工作，可仅依据手工描述生成日报。"
    />
  </AppCard>
</template>
