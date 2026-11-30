<script setup lang="ts">
import { isTauri } from '@tauri-apps/api/core'
import { getErrorMessage } from '../services/command'
import { notify } from '../services/noticeService'
import { openExternalUrl } from '../services/systemService'

const props = defineProps<{
  href: string
}>()

async function openLink(event: MouseEvent) {
  if (!isTauri()) return
  event.preventDefault()
  try {
    await openExternalUrl(props.href)
  } catch (error) {
    notify.error(getErrorMessage(error))
  }
}
</script>

<template>
  <a
    class="app-link"
    :href="props.href"
    target="_blank"
    rel="noopener noreferrer"
    @click="openLink"
  ><slot /></a>
</template>
