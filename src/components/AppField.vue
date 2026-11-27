<script setup lang="ts">
import { computed, useId } from 'vue'

const props = withDefaults(defineProps<{
  for: string
  label: string
  help?: string
  error?: string
  required?: boolean
}>(), {
  help: '',
  error: '',
  required: false,
})
const id = useId()
const helpId = computed(() => props.help || props.error ? `field-${id}-description` : undefined)
</script>

<template>
  <div class="app-field form-field">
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
