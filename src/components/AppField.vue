<script setup lang="ts">
import { computed, useId } from 'vue'
import { controlSizeClass } from '../domain/controlSize'
import type { ControlSize } from '../types/ui'

const props = withDefaults(defineProps<{
  for: string
  label: string
  size?: ControlSize
  help?: string
  error?: string
  required?: boolean
}>(), {
  size: undefined,
  help: '',
  error: '',
  required: false,
})
const id = useId()
const helpId = computed(() => props.help || props.error ? `field-${id}-description` : undefined)
</script>

<template>
  <div
    class="app-field form-field"
    :class="controlSizeClass(props.size)"
  >
    <label
      class="app-field-label"
      :for="props.for"
    >
      {{ label }}<span
        v-if="required"
        aria-hidden="true"
      > *</span>
    </label>
    <slot :described-by="helpId" />
    <p
      v-if="error"
      :id="helpId"
      class="app-field-error"
      role="alert"
    >
      {{ error }}
    </p>
    <p
      v-else-if="help"
      :id="helpId"
      class="app-field-help"
    >
      {{ help }}
    </p>
  </div>
</template>
