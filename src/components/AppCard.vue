<script setup lang="ts">
defineProps<{
  title?: string
  description?: string
}>()
</script>

<template>
  <section class="app-card">
    <header
      v-if="title || description || $slots.actions"
      class="app-card-heading"
    >
      <div>
        <h3 v-if="title">
          {{ title }}
        </h3>
        <p v-if="description">
          {{ description }}
        </p>
      </div>
      <div
        v-if="$slots.actions"
        class="app-card-actions"
      >
        <slot name="actions" />
      </div>
    </header>
    <slot />
  </section>
</template>
