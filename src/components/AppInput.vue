<script setup lang="ts">
import { controlSizeClass } from '../domain/controlSize'
import type { ControlSize } from '../types/ui'

const props = withDefaults(defineProps<{
  modelValue?: string | number
  modelModifiers?: { number?: boolean }
  type?: 'text' | 'password' | 'number' | 'url' | 'email'
  size?: ControlSize
  error?: boolean
}>(), {
  modelValue: '',
  modelModifiers: () => ({}),
  type: 'text',
  size: undefined,
  error: false,
})
const emit = defineEmits<{ 'update:modelValue': [value: string | number] }>()

function onInput(event: Event) {
  const target = event.target as HTMLInputElement
  if (props.type === 'number' || props.modelModifiers.number) {
    const value = target.valueAsNumber
    emit('update:modelValue', Number.isNaN(value) ? target.value : value)
    return
  }
  emit('update:modelValue', target.value)
}
</script>

<template>
  <input
    class="app-control app-input"
    :class="[controlSizeClass(size), { 'is-error': error }]"
    :type="type"
    :value="modelValue"
    :aria-invalid="error || undefined"
    @input="onInput"
  >
</template>
