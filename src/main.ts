import { createApp } from 'vue'
import { ElConfigProvider, ElDatePicker, ElOption, ElSelect, ElTimePicker } from 'element-plus'
import App from './App.vue'
import { router } from './router'
import 'element-plus/dist/index.css'
import 'dayjs/locale/zh-cn'
import './style.css'

const app = createApp(App)
const components = { ElConfigProvider, ElSelect, ElOption, ElDatePicker, ElTimePicker }
for (const [name, component] of Object.entries(components)) {
  app.component(name, component)
}
app.use(router).mount('#app')
