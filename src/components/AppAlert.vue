<script setup lang="ts">
withDefaults(defineProps<{
  tone?: 'info' | 'success' | 'warning' | 'error'
  message?: string
}>(), {
  tone: 'info',
  message: '',
})
</script>

<template>
  <div
    class="app-alert"
    :class="`app-alert--${tone}`"
    :role="tone === 'error' ? 'alert' : 'status'"
  >
    <span v-if="message">{{ message }}</span><slot />
  </div>
</template>
