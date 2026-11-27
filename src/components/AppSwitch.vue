<script setup lang="ts">
import { computed, useAttrs } from 'vue'
import { controlSizeClass } from '../domain/controlSize'
import type { ControlSize } from '../types/ui'

defineOptions({ inheritAttrs: false })
const attrs = useAttrs()
const inputAttrs = computed(() => Object.fromEntries(
  Object.entries(attrs).filter(([key]) => key !== 'class' && key !== 'style'),
))

withDefaults(defineProps<{
  size?: ControlSize
  disabled?: boolean
  error?: boolean
}>(), {
  size: undefined,
  disabled: false,
  error: false,
})
const model = defineModel<boolean>({ default: false })
</script>

<template>
  <label
    class="app-choice app-switch"
    :class="[attrs.class, controlSizeClass(size), { 'is-disabled': disabled, 'is-error': error }]"
    :style="attrs.style"
  >
    <input
      v-bind="inputAttrs"
      v-model="model"
      type="checkbox"
      role="switch"
      :disabled="disabled"
      :aria-invalid="error || undefined"
    >
    <span
      class="app-switch-track"
      aria-hidden="true"
    />
    <span class="app-choice-label"><slot /></span>
  </label>
</template>
