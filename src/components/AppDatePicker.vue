<script setup lang="ts">
import { computed } from 'vue'
import { controlSizeClass } from '../domain/controlSize'
import type { ControlSize } from '../types/ui'

const props = withDefaults(defineProps<{
  type?: 'date' | 'month'
  size?: ControlSize
  error?: boolean
  disabled?: boolean
  required?: boolean
  placeholder?: string
  format?: string
  disabledDate?: (date: Date) => boolean
}>(), {
  type: 'date',
  size: undefined,
  error: false,
  disabled: false,
  required: false,
  placeholder: '',
  format: undefined,
  disabledDate: undefined,
})
const model = defineModel<string>({ default: '' })
const valueFormat = computed(() => props.type === 'month' ? 'YYYY-MM' : 'YYYY-MM-DD')
const displayFormat = computed(() => props.format || valueFormat.value)
const popperClass = computed(() =>
  `devbrief-date-popper devbrief-date-popper--${props.type} devbrief-date-popper--${props.size || 'default'}`,
)
</script>

<template>
  <el-date-picker
    v-model="model"
    class="app-control app-date-picker"
    :class="[controlSizeClass(size), { 'is-error': error }]"
    :type="type"
    :size="size"
    :format="displayFormat"
    :value-format="valueFormat"
    :popper-class="popperClass"
    :disabled="disabled"
    :disabled-date="disabledDate"
    :clearable="false"
    :editable="true"
    :validate-event="false"
    :teleported="true"
    :show-week-number="type === 'date'"
    :placeholder="placeholder"
    :aria-invalid="error || undefined"
    :aria-required="required || undefined"
  />
</template>
