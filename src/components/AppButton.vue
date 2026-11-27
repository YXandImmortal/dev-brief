<script setup lang="ts">
import { controlSizeClass } from '../domain/controlSize'
import type { ControlSize } from '../types/ui'

withDefaults(defineProps<{
  variant?: 'primary' | 'secondary' | 'danger' | 'text'
  type?: 'button' | 'submit'
  size?: ControlSize
  disabled?: boolean
  loading?: boolean
}>(), {
  variant: 'secondary',
  type: 'button',
  size: undefined,
  disabled: false,
  loading: false,
})
</script>

<template>
  <button
    class="app-button app-control"
    :class="[`app-button--${variant}`, controlSizeClass(size), { 'is-loading': loading }]"
    :type="type"
    :disabled="disabled || loading"
    :aria-busy="loading"
  >
    <span
      v-if="loading"
      class="app-button-spinner"
      aria-hidden="true"
    />
    <span class="app-button-content"><slot /></span>
  </button>
</template>
