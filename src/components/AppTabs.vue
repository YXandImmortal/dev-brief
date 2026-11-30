<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref, useId, watch } from 'vue'
import type { ComponentPublicInstance } from 'vue'
import { nextTabIndex } from '../domain/tabs'
import { getTabIndicatorStyle } from '../domain/tabIndicator'
import type { AppTabItem } from '../types/ui'

const props = withDefaults(defineProps<{
  items: AppTabItem[]
  modelValue: string
  label: string
  disabled?: boolean
}>(), { disabled: false })
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()
const id = useId()
const tabListRef = ref<HTMLElement | null>(null)
const tabRefs: (HTMLButtonElement | null)[] = []
const indicatorStyle = ref(getTabIndicatorStyle())
const indicatorReady = ref(false)
let resizeObserver: ResizeObserver | undefined
let readyFrame: number | undefined

function setTabRef(element: Element | ComponentPublicInstance | null, index: number) {
  tabRefs[index] = element instanceof HTMLButtonElement ? element : null
}

function updateIndicator() {
  const selectedIndex = props.items.findIndex((item) => item.value === props.modelValue)
  indicatorStyle.value = getTabIndicatorStyle(tabRefs[selectedIndex])
}

function observeTabSizes() {
  resizeObserver?.disconnect()
  if (tabListRef.value) resizeObserver?.observe(tabListRef.value)
  tabRefs.forEach((tab) => {
    if (tab) resizeObserver?.observe(tab)
  })
}

async function refreshIndicator(observe = false) {
  await nextTick()
  if (observe) observeTabSizes()
  updateIndicator()
}

watch(() => props.modelValue, () => void refreshIndicator(), { flush: 'post' })
watch(() => props.items, () => void refreshIndicator(true), { deep: true, flush: 'post' })

onMounted(() => {
  resizeObserver = new ResizeObserver(updateIndicator)
  observeTabSizes()
  updateIndicator()
  readyFrame = requestAnimationFrame(() => {
    indicatorReady.value = true
  })
})

onBeforeUnmount(() => {
  resizeObserver?.disconnect()
  if (readyFrame !== undefined) cancelAnimationFrame(readyFrame)
})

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
    ref="tabListRef"
    class="app-tabs"
    :class="{ 'is-indicator-ready': indicatorReady }"
    role="tablist"
    :aria-label="label"
    :aria-disabled="disabled || undefined"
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
    <span
      class="app-tabs-indicator"
      :style="indicatorStyle"
      aria-hidden="true"
    />
  </div>
</template>
