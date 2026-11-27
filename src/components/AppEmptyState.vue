<script setup lang="ts">
defineProps<{
  title?: string
  description: string
}>()
</script>

<template>
  <div class="app-empty-state">
    <strong v-if="title">{{ title }}</strong>
    <p>{{ description }}</p>
    <div
      v-if="$slots.actions"
      class="app-empty-actions"
    >
      <slot name="actions" />
    </div>
  </div>
</template>
