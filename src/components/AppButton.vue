<script setup lang="ts">
withDefaults(defineProps<{
  variant?: 'primary' | 'secondary' | 'danger' | 'text'
  type?: 'button' | 'submit'
  disabled?: boolean
  loading?: boolean
}>(), {
  variant: 'secondary',
  type: 'button',
  disabled: false,
  loading: false,
})
</script>

<template>
  <button
    class="app-button"
    :class="[`app-button--${variant}`, { 'is-loading': loading }]"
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
