<script setup lang="ts">
import { controlSizeClass } from '../domain/controlSize'
import type { ControlSize } from '../types/ui'

withDefaults(defineProps<{
  size?: ControlSize
  align?: 'start' | 'center' | 'end'
  wrap?: boolean
}>(), {
  size: undefined,
  align: 'end',
  wrap: true,
})
</script>

<template>
  <div
    class="app-form-row"
    :class="[controlSizeClass(size), `app-form-row--${align}`, { 'app-form-row--nowrap': !wrap }]"
  >
    <slot />
  </div>
</template>
