<script setup lang="ts">
withDefaults(defineProps<{
  tone?: 'neutral' | 'success' | 'warning' | 'danger' | 'brand'
  size?: 'sm' | 'md'
}>(), {
  tone: 'neutral',
  size: 'md',
})
</script>

<template>
  <span
    class="app-badge"
    :class="[`app-badge--${tone}`, `app-badge--${size}`]"
  ><slot /></span>
</template>
