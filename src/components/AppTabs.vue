<script setup lang="ts">
import { nextTick, useId } from 'vue'
import type { ComponentPublicInstance } from 'vue'
import { nextTabIndex } from '../domain/tabs'
import type { AppTabItem } from '../types/ui'

const props = withDefaults(defineProps<{
  items: AppTabItem[]
  modelValue: string
  label: string
  disabled?: boolean
}>(), { disabled: false })
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()
const id = useId()
const tabRefs: HTMLButtonElement[] = []

function setTabRef(element: Element | ComponentPublicInstance | null, index: number) {
  if (element instanceof HTMLButtonElement) tabRefs[index] = element
}

function onKeydown(event: KeyboardEvent, index: number) {
  if (props.disabled) return
  const nextIndex = nextTabIndex(index, props.items.length, event.key)
  if (nextIndex === null) return
  event.preventDefault()
  const item = props.items[nextIndex]
  emit('update:modelValue', item.value)
  void nextTick(() => tabRefs[nextIndex]?.focus())
}
</script>

<template>
  <div
    class="app-tabs"
    role="tablist"
    :aria-label="label"
  >
    <button
      v-for="(item, index) in items"
      :id="item.id || `app-tab-${id}-${item.value}`"
      :key="item.value"
      :ref="(element) => setTabRef(element, index)"
      class="app-tab"
      :class="{ active: item.value === modelValue }"
      type="button"
      role="tab"
      :tabindex="item.value === modelValue ? 0 : -1"
      :aria-selected="item.value === modelValue"
      :aria-controls="item.panelId"
      :disabled="disabled"
      @click="emit('update:modelValue', item.value)"
      @keydown="onKeydown($event, index)"
    >
      {{ item.label }}
      <span
        v-if="item.badge !== undefined"
        class="app-tab-badge"
      >{{ item.badge }}</span>
    </button>
  </div>
</template>
