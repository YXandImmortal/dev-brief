import { createRouter, createWebHashHistory } from 'vue-router'
import TodayView from './views/TodayView.vue'
import RepositorySettingsView from './views/RepositorySettingsView.vue'
import ModelSettingsView from './views/ModelSettingsView.vue'
import WeeklyView from './views/WeeklyView.vue'
import DailyHistoryView from './views/DailyHistoryView.vue'
import ReminderSettingsView from './views/ReminderSettingsView.vue'
import DataSettingsView from './views/DataSettingsView.vue'
import WorkdaySettingsView from './views/WorkdaySettingsView.vue'

export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', name: 'today', component: TodayView },
    { path: '/weekly', name: 'weekly', component: WeeklyView },
    { path: '/daily-history', name: 'daily-history', component: DailyHistoryView },
    { path: '/workdays', name: 'workdays', component: WorkdaySettingsView },
    { path: '/reminders', name: 'reminders', component: ReminderSettingsView },
    { path: '/data', name: 'data', component: DataSettingsView },
    { path: '/repositories', name: 'repositories', component: RepositorySettingsView },
    { path: '/model', name: 'model', component: ModelSettingsView },
    ...(import.meta.env.DEV ? [{ path: '/notice-test', name: 'notice-test', component: () => import('./views/NoticeTestView.vue') }] : []),
    { path: '/:pathMatch(.*)*', redirect: '/' },
  ],
})
