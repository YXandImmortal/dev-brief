<script setup lang="ts">
import { controlSizeClass } from '../domain/controlSize'
import type { ControlSize } from '../types/ui'

withDefaults(defineProps<{
  size?: ControlSize
  error?: boolean
}>(), {
  size: undefined,
  error: false,
})
const model = defineModel<string>({ default: '' })
</script>

<template>
  <textarea
    v-model="model"
    class="app-control app-textarea"
    :class="[controlSizeClass(size), { 'is-error': error }]"
    :aria-invalid="error || undefined"
  />
</template>
