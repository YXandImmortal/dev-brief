<script setup lang="ts">
import { computed } from 'vue'
import today from '../assets/sidebar/menu/today.svg?raw'
import dailyHistory from '../assets/sidebar/menu/daily-history.svg?raw'
import weekly from '../assets/sidebar/menu/weekly.svg?raw'
import repositories from '../assets/sidebar/menu/repositories.svg?raw'
import model from '../assets/sidebar/menu/model.svg?raw'
import workdays from '../assets/sidebar/menu/workdays.svg?raw'
import reminders from '../assets/sidebar/menu/reminders.svg?raw'
import data from '../assets/sidebar/menu/data.svg?raw'

const props = defineProps<{ name: string }>()
const icons: Record<string, string> = {
  today,
  dailyHistory,
  weekly,
  repositories,
  model,
  workdays,
  reminders,
  data,
}
const svg = computed(() => icons[props.name] || '')
</script>

<template>
  <!-- eslint-disable vue/no-v-html -->
  <span
    class="sidebar-svg-icon"
    aria-hidden="true"
    v-html="svg"
  />
  <!-- eslint-enable vue/no-v-html -->
</template>
