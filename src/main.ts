import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import CalendarApp from './calendar/CalendarApp.vue'
import DailyLogApp from './dailylog/DailyLogApp.vue'
import SearchExportApp from './searchexport/SearchExportApp.vue'
import SentinelApp from './SentinelApp.vue'
import SettingsApp from './settings/SettingsApp.vue'
import TagManagerApp from './tagmanager/TagManagerApp.vue'
import NoteWindowApp from './NoteWindowApp.vue'
import './styles/base.css'

// 同一份页面代码服务多个窗口：主面板、日历视图、完全隐藏时边缘上的感应条、
// 设置窗口、标签管理窗口、检索和导出窗口、每日日志窗口。
// Rust 端创建窗口时会注入 __LITEDO_WINDOW，说明这一份页面在哪个窗口里。
const windowKind = window.__LITEDO_WINDOW

const root =
  windowKind === 'calendar'
    ? CalendarApp
    : windowKind === 'sentinel'
      ? SentinelApp
      : windowKind === 'settings-window'
        ? SettingsApp
        : windowKind === 'tag-manager'
          ? TagManagerApp
          : windowKind === 'search-export'
            ? SearchExportApp
          : windowKind === 'daily-log'
            ? DailyLogApp
          : windowKind === 'note-window'
            ? NoteWindowApp
            : App

createApp(root).use(createPinia()).mount('#app')
