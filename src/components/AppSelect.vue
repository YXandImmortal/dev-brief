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
const model = defineModel<string | number | boolean | null>({ default: '' })
</script>

<template>
  <el-select
    v-model="model"
    class="app-control app-select"
    :class="[controlSizeClass(size), { 'is-error': error }]"
    :size="size"
    :popper-class="`devbrief-select-popper devbrief-select-popper--${size || 'default'}`"
    :fit-input-width="true"
    :clearable="false"
    :validate-event="false"
    :teleported="true"
    :aria-invalid="error || undefined"
  >
    <slot />
  </el-select>
</template>
