<script setup lang="ts">
import { controlSizeClass } from '../domain/controlSize'
import type { ControlSize } from '../types/ui'

withDefaults(defineProps<{
  size?: ControlSize
  error?: boolean
  disabled?: boolean
  required?: boolean
  placeholder?: string
}>(), {
  size: undefined,
  error: false,
  disabled: false,
  required: false,
  placeholder: '',
})
const model = defineModel<string>({ default: '' })
</script>

<template>
  <el-time-picker
    v-model="model"
    class="app-control app-time-picker"
    :class="[controlSizeClass(size), { 'is-error': error }]"
    :size="size"
    format="HH:mm"
    value-format="HH:mm"
    :popper-class="`devbrief-time-popper devbrief-time-popper--${size || 'default'}`"
    :disabled="disabled"
    :clearable="false"
    :editable="true"
    :teleported="true"
    :placeholder="placeholder"
    :aria-invalid="error || undefined"
    :aria-required="required || undefined"
  />
</template>
