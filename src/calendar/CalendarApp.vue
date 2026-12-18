<script setup lang="ts">
// 日历视图窗口（CL-01）：独立的窗口，标题“日历视图”。
// 它有自己的透明度（0 到 100），只影响这个窗口，和主面板互不影响。
// 工具栏：上一期间、下一期间、今天、待安排数、逾期数；右侧是周视图、月视图和置顶。

import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import Icon from '../components/Icon.vue'
import Toast from '../components/Toast.vue'
import ColorPicker from '../components/ColorPicker.vue'
import { api, messageOf } from '../lib/api'
import { daysInMonth, monthStart, todayString } from '../lib/date'
import { isLegalRestday, isLegalWorkday, weekdayOf } from '../lib/holidays'
import { applySkin, applyTranslucency } from '../lib/skins'
import { useCalendar } from '../stores/calendar'
import type { TodoColorMode } from '../lib/todoColor'
import { useCollections } from '../stores/collections'
import { useUi } from '../stores/ui'
import { useSettings } from '../stores/settings'
import TodoEditDialog from '../components/TodoEditDialog.vue'
import ContextMenu from '../components/ContextMenu.vue'
import { useTodos } from '../stores/todos'
import CalTask from './CalTask.vue'
import MonthGrid from './MonthGrid.vue'
import WeekView from './WeekView.vue'

const cal = useCalendar()
const ui = useUi()
const settings = useSettings()
const collections = useCollections()
// 右键菜单的完成/删除等动作走 todos store（本窗口自己的实例，动作为 api 直改，视图靠事件刷新）
useTodos()

const opacity = ref(100)
const pinned = ref(false)
/** 日历文字颜色：null 是跟随透明度自适应（默认），选了颜色就固定用它 */
const fontColor = ref<string | null>(null)
const colorOpen = ref(false)

// ---- 日历设置（本次更新）：待办配色 + 显示模式 + 当天待办排序方式 ----
const settingsOpen = ref(false)
type CalSort = 'manual' | 'deadline' | 'time' | 'priority' | 'added'
const calSort = ref<CalSort>('manual')
type CalDisplay = 'default' | 'compact'
const calDisplay = ref<CalDisplay>('default')
const calColorMode = ref<TodoColorMode>('list')
const CAL_COLOR_OPTIONS: { value: TodoColorMode; label: string }[] = [
  { value: 'list', label: '清单颜色' },
  { value: 'priority', label: '优先级颜色' },
  { value: 'status', label: '状态颜色' },
]
const CAL_SORT_OPTIONS: { value: string; label: string }[] = [
  { value: 'manual', label: '手动顺序' },
  { value: 'deadline', label: '按截止时间' },
  { value: 'time', label: '按开始时间' },
  { value: 'priority', label: '按优先级' },
  { value: 'added', label: '按添加时间' },
]

function setCalSort(value: CalSort) {
  calSort.value = value
  cal.sortMode = value
  saveCalendarLook()
}

function setCalDisplay(value: CalDisplay) {
  calDisplay.value = value
  cal.displayMode = value
  saveCalendarLook()
}

function setCalColorMode(value: TodoColorMode) {
  calColorMode.value = value
  cal.colorMode = value
  saveCalendarLook()
}

function saveCalendarLook() {
  ui.perform(() => api.settings.patch({
    calendar: { sort: calSort.value, displayMode: calDisplay.value, todoColorMode: calColorMode.value },
  }))
}

// ---- 显示日（2026-11 更新：全部日期/工作日/休息日/自定义星期，周、月视图共用）----
type DayMode = 'all' | 'workday' | 'restday' | 'custom'
const DAY_OPTIONS: { value: DayMode; label: string; hint: string; icon: string }[] = [
  { value: 'all', label: '全部日期', hint: '显示一周的所有日期', icon: 'calendar' },
  { value: 'workday', label: '工作日', hint: '按法定放假和调休安排', icon: 'briefcase' },
  { value: 'restday', label: '休息日', hint: '周末、法定休息日，排除补班', icon: 'coffee' },
  { value: 'custom', label: '自定义星期', hint: '按固定星期勾选，适合单休、双休', icon: 'sliders' },
]
const WEEKDAY_CHIPS = ['一', '二', '三', '四', '五', '六', '日']
const dayOpen = ref(false)
/** 筛选栏开合（漏斗按钮），和显示日面板互不影响 */
const filterOpen = ref(false)
const dayMode = ref<DayMode>('all')
/** 自定义星期勾选的日子，1=周一 … 7=周日 */
const customDays = ref<number[]>([])
/** 保留有安排的日期：隐藏日期有待办时仍显示 */
const keepScheduled = ref(true)

function setDayMode(mode: DayMode) {
  dayMode.value = mode
  saveDayFilter()
}

function toggleCustomDay(day: number) {
  customDays.value = customDays.value.includes(day)
    ? customDays.value.filter((d) => d !== day)
    : [...customDays.value, day].sort((a, b) => a - b)
  saveDayFilter()
}

function toggleKeep() {
  keepScheduled.value = !keepScheduled.value
  saveDayFilter()
}

function resetDayFilter() {
  dayMode.value = 'all'
  customDays.value = []
  keepScheduled.value = true
  saveDayFilter()
}

function saveDayFilter() {
  ui.perform(() => api.settings.patch({ calendar: { dayMode: dayMode.value, customDays: customDays.value, keepScheduled: keepScheduled.value } }))
}

/** 这天是否按筛选显示（不考虑保留开关） */
function dayAllowed(day: string): boolean {
  if (dayMode.value === 'all') return true
  if (dayMode.value === 'custom') return customDays.value.includes(weekdayOf(day))
  return dayMode.value === 'workday' ? isLegalWorkday(day) : isLegalRestday(day)
}

/** 这天要不要隐藏（保留开关开着时，有待办的日子不隐藏） */
function dayHidden(day: string): boolean {
  if (dayAllowed(day)) return false
  return !(keepScheduled.value && cal.tasksOf(day).length > 0)
}
/** 常用色板移到了 components/ColorPicker.vue；这里只留开合和落库 */
function onDocMousedown(event: MouseEvent) {
  const hit = (selector: string) => (event.target as HTMLElement).closest(selector)
  if (colorOpen.value && !hit('.font-color')) colorOpen.value = false
  if (settingsOpen.value && !hit('.cal-settings')) settingsOpen.value = false
  if (dayOpen.value && !hit('.day-filter')) dayOpen.value = false
  if (jumpOpen.value && !hit('.jump-pop') && !hit('.heading')) jumpOpen.value = false
  if (filterOpen.value && !hit('.filter-toggle') && !hit('.filter-bar')) filterOpen.value = false
}

onMounted(() => document.addEventListener('mousedown', onDocMousedown))
onUnmounted(() => document.removeEventListener('mousedown', onDocMousedown))

const maximized = ref(false)
const unlisteners: UnlistenFn[] = []

async function loadSettings() {
  const settings = await api.settings.get()
  applySkin(settings.skin)
  document.documentElement.style.setProperty('--scale', String(settings.fontScale))
  opacity.value = Math.round(settings.calendar.opacity * 100)
  pinned.value = settings.calendar.pinned
  fontColor.value = settings.calendar.fontColor ?? null
  dayMode.value = settings.calendar.dayMode ?? 'all'
  customDays.value = settings.calendar.customDays ?? []
  keepScheduled.value = settings.calendar.keepScheduled ?? true
  calSort.value = (settings.calendar.sort ?? 'manual') as CalSort
  cal.sortMode = calSort.value
  calDisplay.value = settings.calendar.displayMode ?? 'default'
  cal.displayMode = calDisplay.value
  calColorMode.value = settings.calendar.todoColorMode ?? 'list'
  cal.colorMode = calColorMode.value
}



// 拖动滑块时立刻预览；松手后才存起来。
// 透明度只管底色：0 时底色完全透明，壁纸原样透出来，不加任何背景效果。
// 文字靠自己的光晕保持清楚，见 styles/base.css。
watch(
  [opacity, fontColor],
  ([value, color]) => applyTranslucency(value / 100, color),
  { immediate: true },
)

function commitOpacity() {
  ui.perform(() => api.calendar.setOpacity(opacity.value / 100))
}

/** 选日历文字颜色：存进设置的 calendar 段，自适应就是存 null */
function pickColor(color: string | null) {
  fontColor.value = color
  colorOpen.value = false
  window.clearTimeout(saveTimer)
  ui.perform(() => api.settings.patch({ calendar: { fontColor: color } }))
}

async function togglePin() {
  try {
    pinned.value = await api.calendar.setPinned(!pinned.value)
  } catch (error) {
    ui.notify(messageOf(error))
  }
}

async function toggleMaximize() {
  try {
    maximized.value = await api.window.toggleMaximize()
  } catch (error) {
    ui.notify(messageOf(error))
  }
}

const heading = computed(() => {
  if (cal.mode === 'week') {
    const [start, end] = cal.range
    return `${Number(start.slice(5, 7))}月${Number(start.slice(8, 10))}日 - ${Number(end.slice(5, 7))}月${Number(end.slice(8, 10))}日`
  }
  const first = monthStart(cal.anchor)
  return `${first.slice(0, 4)}年${Number(first.slice(5, 7))}月`
})

// ---- 跳转日期（O-10）：点标题弹小日历，选日期跳过去 ----
const jumpOpen = ref(false)
const jumpMonth = ref(todayString().slice(0, 8) + '01')

const jumpMonthLabel = computed(() => `${Number(jumpMonth.value.slice(5, 7))}月`)
const jumpCells = computed(() => {
  const first = monthStart(jumpMonth.value)
  const firstWeekday = (new Date(`${first}T00:00:00`).getDay() + 6) % 7
  const total = daysInMonth(first)
  const cells: { day: string; outside: boolean }[] = []
  for (let i = 0; i < firstWeekday; i++) {
    const d = new Date(`${first}T00:00:00`)
    d.setDate(d.getDate() - firstWeekday + i)
    cells.push({ day: `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`, outside: true })
  }
  for (let i = 1; i <= total; i++) {
    cells.push({ day: `${first.slice(0, 8)}${String(i).padStart(2, '0')}`, outside: false })
  }
  return cells
})

function jumpShift(direction: 1 | -1) {
  const d = new Date(`${jumpMonth.value}T00:00:00`)
  d.setMonth(d.getMonth() + direction)
  jumpMonth.value = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-01`
}

function jumpTo(day: string) {
  jumpOpen.value = false
  if (day === cal.anchor) return
  cal.anchor = day
  void cal.load()
}

// ---- 拖动改期（O-11）----

interface MoveDialog {
  id: string
  title: string
  from: string
  to: string
  remindAt: string
}

const moveDialog = ref<MoveDialog | null>(null)
const moveKeepReminder = ref(true)

function addDaysIso(day: string, delta: number): string {
  const d = new Date(`${day}T00:00:00`)
  d.setDate(d.getDate() + delta)
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
}

async function onDropDay(day: string, event: DragEvent) {
  const payload = event.dataTransfer?.getData('application/x-litedo-todo')
  if (!payload) return
  const data = JSON.parse(payload) as { id: string; day: string; repeatRule: string; remindAt: string; title: string }
  event.preventDefault()
  if (data.day === day) return
  const repeating = !!data.repeatRule && data.repeatRule !== '' && data.repeatRule !== 'none'
  if (repeating) {
    // 重复待办（J-04 仅改这一次）：弹确认，原日期标跳过、新日期生成独立待办
    moveKeepReminder.value = true
    moveDialog.value = { id: data.id, title: data.title, from: data.day, to: day, remindAt: data.remindAt }
    return
  }
  // 普通待办：直接挪，跨日待办保持时长
  const delta = Math.round((new Date(`${day}T00:00:00`).getTime() - new Date(`${data.day}T00:00:00`).getTime()) / 86400000)
  const todo = cal.items.find((t) => t.id === data.id)
  const patch: Record<string, unknown> = { dueDate: day }
  if (todo?.dueEndDate) patch.dueEndDate = addDaysIso(todo.dueEndDate, delta)
  await ui.perform(() => api.todos.update(data.id, patch))
}

async function confirmMoveRepeat() {
  const dialog = moveDialog.value
  if (!dialog) return
  const ok = await ui.perform(() => api.data.moveRepeatOnce(dialog.id, dialog.from, dialog.to, moveKeepReminder.value))
  if (ok) {
    moveDialog.value = null
    ui.notify(`已改到 ${dialog.to}`)
  }
}

// ---- 当天列表（O-06）：双击格子空白展开；左侧的日期面板在右，右侧的在左 ----

const dayList = ref<string | null>(null)
const dayListSide = ref<'left' | 'right'>('right')
const dayListWidth = ref(340)
const dayListNew = ref('')

/** 双击格子空白（点在待办上不算）：按格子所在列决定面板往哪边展开 */
function onCellDblClick(day: string, event: MouseEvent) {
  if ((event.target as HTMLElement).closest('.task, .cell-head')) return
  dayListNew.value = ''
  const column = cal.days.indexOf(day) % 7
  dayListSide.value = column < 4 ? 'right' : 'left'
  dayList.value = day
}

async function addDayListTodo() {
  const title = dayListNew.value.trim()
  if (!title || !dayList.value) return
  const day = dayList.value
  dayListNew.value = ''
  await ui.perform(async () => {
    await api.todos.create({ title, dueDate: day })
  })
}

function startDayListResize(event: PointerEvent) {
  const startX = event.clientX
  const startWidth = dayListWidth.value
  const move = (e: PointerEvent) => {
    const delta = dayListSide.value === 'right' ? startX - e.clientX : e.clientX - startX
    dayListWidth.value = Math.min(Math.max(startWidth + delta, 260), 560)
  }
  const up = () => {
    window.removeEventListener('pointermove', move)
    window.removeEventListener('pointerup', up)
  }
  window.addEventListener('pointermove', move)
  window.addEventListener('pointerup', up)
}

/** 方向键微调宽度，Home 恢复默认（O-06） */
function onDayListKey(event: KeyboardEvent) {
  if (event.key === 'ArrowLeft') dayListWidth.value = Math.min(dayListWidth.value + 16, 560)
  else if (event.key === 'ArrowRight') dayListWidth.value = Math.max(dayListWidth.value - 16, 260)
  else if (event.key === 'Home') dayListWidth.value = 340
  else return
  event.preventDefault()
}

const stepLabel = computed(() => (cal.mode === 'week' ? '周' : '月'))
const weekdays = ['周一', '周二', '周三', '周四', '周五', '周六', '周日']

onMounted(async () => {
  document.title = '日历视图'
  try {
    await loadSettings()
    await cal.start()
    void collections.load()
    unlisteners.push(await listen('settings-changed', () => loadSettings()))
  } catch (error) {
    ui.notify(messageOf(error))
  }
})

onUnmounted(() => {
  cal.stop()
  unlisteners.forEach((unlisten) => unlisten())
})
</script>

<template>
  <div class="cal-window">
    <header class="titlebar" data-tauri-drag-region>
      <Icon name="calendar" :size="18" class="logo" />
      <span class="title" data-tauri-drag-region>日历视图</span>
      <div class="tools">
        <button class="tool" title="最小化" @click="api.window.minimize()"><Icon name="minimize" /></button>
        <button class="tool" :title="maximized ? '还原' : '最大化'" @click="toggleMaximize">
          <Icon :name="maximized ? 'unmaximize' : 'maximize'" />
        </button>
        <button class="tool" title="关闭" @click="api.calendar.hide()"><Icon name="close" /></button>
      </div>
    </header>

    <div class="toolbar">
      <div class="nav">
        <button class="nav-btn" :title="`上一${stepLabel}`" @click="cal.shift(-1)"><Icon name="chevron-left" :size="14" /></button>
        <button class="nav-btn today" @click="cal.goToday()">今天</button>
        <button class="nav-btn" :title="`下一${stepLabel}`" @click="cal.shift(1)"><Icon name="chevron-right" :size="14" /></button>
      </div>

      <div class="summary">
        <button class="heading" :class="{ open: jumpOpen }" title="跳转日期" @click="jumpOpen = !jumpOpen">{{ heading }}</button>
        <div v-if="jumpOpen" class="jump-pop">
          <div class="jump-nav">
            <button class="jump-nav-btn" @click="jumpShift(-1)"><Icon name="chevron-left" :size="12" /></button>
            <span class="jump-month">{{ jumpMonthLabel }}</span>
            <button class="jump-nav-btn" @click="jumpShift(1)"><Icon name="chevron-right" :size="12" /></button>
          </div>
          <div class="jump-week">
            <span v-for="label in ['一', '二', '三', '四', '五', '六', '日']" :key="label">{{ label }}</span>
          </div>
          <div class="jump-grid">
            <button
              v-for="cell in jumpCells"
              :key="cell.day"
              class="jump-day"
              :class="{ outside: cell.outside, today: cell.day === todayString(), picked: cal.anchor === cell.day }"
              @click="jumpTo(cell.day)"
            >
              {{ Number(cell.day.slice(8, 10)) }}
            </button>
          </div>
          <button class="jump-today" @click="jumpTo(todayString())">回到今天</button>
        </div>
        <span class="pill" title="还没有安排日期的待办">待安排 <b>{{ cal.counts.unscheduled }}</b></span>
        <span class="pill" :class="{ alert: cal.counts.overdue > 0 }" title="过了安排日期还没完成的待办">逾期 <b>{{ cal.counts.overdue }}</b></span>
      </div>

      <label class="opacity" title="只影响日历视图，不影响主面板">
        透明度
        <input v-model.number="opacity" type="range" min="0" max="100" step="1" @change="commitOpacity" />
        <span class="value">{{ opacity }}%</span>
      </label>

      <div class="font-color">
        <button
          class="color-btn"
          title="日历文字颜色：默认跟随透明度自适应"
          @click="colorOpen = !colorOpen"
        >
          <span class="color-chip" :style="fontColor ? { background: fontColor } : undefined">A</span>
        </button>
        <div v-if="colorOpen" class="color-pop">
          <ColorPicker :color="fontColor" adaptive-label="跟随透明度" @preview="fontColor = $event" @commit="pickColor" />
        </div>
      </div>

      <div class="cal-settings">
        <button class="color-btn" title="日历设置：待办颜色、显示模式、排序方式" @click="settingsOpen = !settingsOpen">
          <Icon name="sliders" :size="15" />
        </button>
        <div v-if="settingsOpen" class="cal-settings-pop">
          <p class="cs-row">
            <span class="cs-label">待办颜色</span>
            <select class="cs-select" :value="calColorMode" @change="setCalColorMode(($event.target as HTMLSelectElement).value as TodoColorMode)">
              <option v-for="option in CAL_COLOR_OPTIONS" :key="option.value" :value="option.value">{{ option.label }}</option>
            </select>
          </p>
          <p class="cs-row">
            <span class="cs-label">显示模式</span>
            <select class="cs-select" :value="calDisplay" @change="setCalDisplay(($event.target as HTMLSelectElement).value as CalDisplay)">
              <option value="default">默认</option>
              <option value="compact">紧凑（原版风格）</option>
            </select>
          </p>
          <p class="cs-row">
            <span class="cs-label">排序方式</span>
            <select class="cs-select" :value="calSort" @change="setCalSort(($event.target as HTMLSelectElement).value as CalSort)">
              <option v-for="option in CAL_SORT_OPTIONS" :key="option.value" :value="option.value">{{ option.label }}</option>
            </select>
          </p>
          <p class="cs-hint">清单色优先，没设清单色退回优先级色，再退回状态色；已完成的待办恒为灰色。周、月视图共用。</p>
        </div>
      </div>

      <div class="views">
        <button :class="{ active: cal.mode === 'week' }" @click="cal.setMode('week')">周视图</button>
        <button :class="{ active: cal.mode === 'month' }" @click="cal.setMode('month')">月视图</button>
        <button class="pin" :class="{ active: pinned }" :title="pinned ? '取消置顶' : '置顶'" @click="togglePin">
          <Icon name="pin" :size="15" />
        </button>
      </div>

      <div class="day-filter">
        <button class="day-btn" :class="{ on: dayMode !== 'all' }" title="显示日" @click="dayOpen = !dayOpen">
          <Icon name="columns" :size="15" />
        </button>
        <div v-if="dayOpen" class="day-pop">
          <div class="day-head">
            <span class="day-title">显示日</span>
            <button class="day-reset" @click="resetDayFilter">重置</button>
          </div>
          <button
            v-for="opt in DAY_OPTIONS"
            :key="opt.value"
            class="day-opt"
            :class="{ on: dayMode === opt.value }"
            @click="setDayMode(opt.value)"
          >
            <Icon :name="opt.icon" :size="17" class="day-ico" />
            <span class="day-text">
              <b>{{ opt.label }}</b>
              <i>{{ opt.hint }}</i>
            </span>
            <Icon v-if="dayMode === opt.value" name="check" :size="15" class="day-check" />
          </button>
          <div v-if="dayMode === 'custom'" class="day-week">
            <button
              v-for="(label, index) in WEEKDAY_CHIPS"
              :key="label"
              class="week-chip"
              :class="{ on: customDays.includes(index + 1) }"
              @click="toggleCustomDay(index + 1)"
            >
              {{ label }}
            </button>
          </div>
          <div class="day-keep">
            <span class="day-text">
              <b>保留有安排的日期</b>
              <i>隐藏日期有待办或日程时仍显示</i>
            </span>
            <button class="switch" :class="{ on: keepScheduled }" role="switch" :aria-checked="keepScheduled" @click="toggleKeep">
              <span class="knob" />
            </button>
          </div>
          <p class="day-note">周、月视图共用此设置，提醒照常。</p>
        </div>
      </div>

      <div class="filter-toggle">
        <button class="day-btn" :class="{ on: cal.filterActive }" title="筛选" @click="filterOpen = !filterOpen">
          <Icon name="filter" :size="15" />
        </button>
      </div>
    </div>

    <!-- 筛选栏（漏斗）：搜索 + 清单/状态/优先级/标签，和"显示日"相互独立 -->
    <div v-if="filterOpen" class="filter-bar">
      <input v-model="cal.filter.search" class="search" placeholder="搜索待办…" />
      <label class="filter-item">
        清单
        <select :value="cal.filter.listId" @change="cal.setFilter({ listId: ($event.target as HTMLSelectElement).value })">
          <option value="">全部</option>
          <option v-for="list in collections.lists" :key="list.id" :value="list.id">{{ list.name }}</option>
        </select>
      </label>
      <label class="filter-item">
        状态
        <select :value="cal.filter.status" @change="cal.setFilter({ status: ($event.target as HTMLSelectElement).value as '' | 'undone' | 'done' })">
          <option value="">全部</option>
          <option value="undone">未完成</option>
          <option value="done">已完成</option>
        </select>
      </label>
      <label class="filter-item">
        优先级
        <select :value="cal.filter.priority === null ? '' : String(cal.filter.priority)" @change="cal.setFilter({ priority: ($event.target as HTMLSelectElement).value === '' ? null : Number(($event.target as HTMLSelectElement).value) })">
          <option value="">全部</option>
          <option value="1">高</option>
          <option value="2">中</option>
          <option value="3">低</option>
          <option value="0">无</option>
        </select>
      </label>
      <label class="filter-item">
        标签
        <select :value="cal.filter.tagId" @change="cal.setFilter({ tagId: ($event.target as HTMLSelectElement).value })">
          <option value="">全部</option>
          <option v-for="tag in collections.tags" :key="tag.id" :value="tag.id">{{ tag.name }}</option>
        </select>
      </label>
      <button class="filter-reset" @click="cal.resetFilter()">重置</button>
    </div>

    <!-- 月视图需要一行星期表头；周视图的每一列自己带日期 -->
    <div v-if="cal.mode === 'month'" class="weekdays">
      <span v-for="(label, index) in weekdays" :key="label" :class="{ weekend: index >= 5 }">{{ label }}</span>
    </div>

    <MonthGrid v-if="cal.mode === 'month'" :hidden="dayHidden" @drop-day="onDropDay" @dblclick-day="onCellDblClick" />
    <WeekView v-else :hidden="dayHidden" @drop-day="onDropDay" @dblclick-day="onCellDblClick" />

    <!-- 当天列表（O-06）：双击日期格空白处展开，可在里面添加事项 -->
    <div
      v-if="dayList"
      class="day-list"
      :class="{ left: dayListSide === 'left' }"
      tabindex="0"
      @keydown="onDayListKey"
    >
      <div class="day-list-head">
        <b>{{ dayList }}</b>
        <span class="day-list-count">{{ cal.tasksOf(dayList).length }} 条</span>
        <button class="day-list-close" title="收起" @click="dayList = null"><Icon name="close" :size="12" /></button>
      </div>
      <div class="day-list-tasks">
        <CalTask v-for="todo in cal.tasksOf(dayList)" :key="todo.id + todo.dueDate" :todo="todo" :day="dayList" />
        <p v-if="!cal.tasksOf(dayList).length" class="day-list-empty">这一天还没有待办。</p>
      </div>
      <div class="day-list-add">
        <input
          v-model="dayListNew"
          class="day-list-input"
          placeholder="添加待办，回车保存"
          @keydown.enter="addDayListTodo"
        />
      </div>
      <div class="day-list-edge" @pointerdown.prevent="startDayListResize" />
    </div>

    <!-- 拖动改期确认（O-11，仅重复待办）：原日期标跳过，生成一条独立待办放到新日期 -->    <div v-if="moveDialog" class="scrim" @mousedown.self="moveDialog = null">
      <div class="dialog move-dialog">
        <header class="dialog-head">
          <p class="dialog-title">调整安排日期</p>
          <button class="dialog-close" title="取消日历改期" @click="moveDialog = null"><Icon name="close" :size="14" /></button>
        </header>
        <div class="dialog-body">
          <p class="move-line">
            原安排 <b>{{ moveDialog.from }}</b>
            <span class="move-arrow">→</span>
            改为新安排 <b>{{ moveDialog.to }}</b>
          </p>
          <p class="dialog-note">仅调整这一次，保留原重复规则。</p>
          <template v-if="moveDialog.remindAt">
            <p class="dialog-label">改期后的提醒处理</p>
            <label class="dialog-radio"><input v-model="moveKeepReminder" type="radio" :value="true" />保留原提醒时间</label>
            <label class="dialog-radio"><input v-model="moveKeepReminder" type="radio" :value="false" />随改期一起平移</label>
          </template>
        </div>
        <footer class="dialog-foot">
          <button class="btn" @click="moveDialog = null">取消</button>
          <button class="btn primary" @click="confirmMoveRepeat">仅调整本次（确认改期）</button>
        </footer>
      </div>
    </div>
  </div>

  <Toast />


<TodoEditDialog v-if="ui.editor" :todo="ui.editor.todo" @close="ui.closeEditor()" @keydown.stop />
  <ContextMenu />
</template>

<style scoped>
.cal-window {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  overflow: hidden;
  background: var(--surface-panel);
  border: 1px solid var(--panel-border);
  border-radius: var(--r-panel);
}

.titlebar {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  height: 34px;
  padding: 0 8px 0 14px;
  border-bottom: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  background: var(--surface-title);
}

.logo {
  flex: none;
  color: var(--accent);
}

.title {
  flex: 1;
  min-width: 0;
  color: var(--accent-strong);
  font-size: var(--fs);
  font-weight: 600;
}

.tools {
  display: flex;
  flex: none;
  gap: 3px;
}

.tool {
  display: grid;
  place-items: center;
  width: 26px;
  height: 26px;
  border-radius: calc(8px * var(--scale));
  color: var(--text-1);
}

.tool:hover {
  background: var(--hover-strong);
}

.toolbar {
  display: grid;
  flex: none;
  /* 依次是：翻页、摘要、透明度、文字颜色、视图切换、显示日、筛选 */
  grid-template-columns: auto minmax(0, 1fr) auto auto auto auto auto;
  align-items: center;
  gap: 10px;
  padding: 7px 16px 5px;
}

.nav {
  display: flex;
  align-items: center;
  gap: 3px;
}

/* 翻页箭头：27 × 27 的圆角方块；底色跟透明度联动（0% 时只剩浅色文字浮在壁纸上） */
.nav-btn {
  display: grid;
  place-items: center;
  width: 27px;
  height: 27px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(8px * var(--scale));
  background: var(--calendar-control-bg);
  color: var(--text-2);
}

.nav-btn:hover {
  background: var(--calendar-control-hover-bg);
  color: var(--text-1);
}

/* 今天：单独的胶囊 */
.nav-btn.today {
  width: auto;
  padding: 0 calc(10px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
  font-weight: 500;
}

.nav-btn.today:hover {
  color: var(--text-1);
}

/* 日期范围：纯文字，11 号、500 字重、次级文字色（同原版） */
.summary {
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
  padding: 0 3px;
}

.heading {
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
  font-weight: 500;
  white-space: nowrap;
}

.heading:hover,
.heading.open {
  color: var(--accent-strong);
}

/* 跳转日期的小日历（O-10） */
.jump-pop {
  position: absolute;
  top: calc(100% + 6px);
  left: 0;
  z-index: 40;
  width: 238px;
  padding: 10px;
  border: 1px solid var(--line);
  border-radius: calc(10px * var(--scale));
  background: var(--raised);
  box-shadow: 0 10px 24px var(--shadow);
}

.jump-nav {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 6px;
}

.jump-month {
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
  font-weight: 600;
}

.jump-nav-btn {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  border-radius: calc(6px * var(--scale));
  color: var(--text-2);
}

.jump-nav-btn:hover {
  background: var(--hover);
  color: var(--text-1);
}

.jump-week,
.jump-grid {
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  gap: 2px;
}

.jump-week span {
  color: var(--text-3);
  font-size: calc(10px * var(--scale));
  text-align: center;
}

.jump-day {
  display: grid;
  place-items: center;
  height: 26px;
  border-radius: calc(6px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.jump-day.outside {
  color: var(--text-3);
}

.jump-day:hover {
  background: var(--hover);
  color: var(--text-1);
}

.jump-day.today {
  color: var(--accent-strong);
  font-weight: 600;
}

.jump-day.picked {
  background: var(--accent);
  color: var(--on-accent);
}

.jump-today {
  width: 100%;
  height: 26px;
  margin-top: 8px;
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.jump-today:hover {
  color: var(--text-1);
}

/* 当天列表（O-06）：双击格子空白展开，贴窗口内侧 */
.day-list {
  position: absolute;
  top: 52px;
  bottom: 8px;
  right: 8px;
  z-index: 50;
  display: flex;
  flex-direction: column;
  width: v-bind('dayListWidth + "px"');
  border: 1px solid var(--line);
  border-radius: calc(10px * var(--scale));
  background: var(--raised);
  box-shadow: 0 12px 28px var(--shadow);
  outline: none;
}

.day-list.left {
  right: auto;
  left: 8px;
}

.day-list-head {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border-bottom: 1px solid var(--line);
}

.day-list-head b {
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
}

.day-list-count {
  flex: 1;
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
}

.day-list-close {
  display: grid;
  place-items: center;
  width: 20px;
  height: 20px;
  border-radius: calc(5px * var(--scale));
  color: var(--text-3);
}

.day-list-close:hover {
  background: var(--hover);
  color: var(--text-1);
}

.day-list-tasks {
  flex: 1;
  min-height: 0;
  padding: 4px 6px;
  overflow-y: auto;
}

.day-list-empty {
  margin: 10px 4px;
  color: var(--text-3);
  font-size: calc(11px * var(--scale));
}

.day-list-add {
  flex: none;
  padding: 6px 8px;
  border-top: 1px solid var(--line);
}

.day-list-input {
  width: 100%;
  height: 26px;
  padding: 0 8px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(7px * var(--scale));
  background: var(--calendar-control-bg);
  color: var(--text-1);
  font-size: 11px;
}

.day-list-input:focus {
  outline: none;
  border-color: color-mix(in srgb, var(--accent) 45%, transparent);
}

/* 拖宽度的隐形边条 */
.day-list-edge {
  position: absolute;
  top: 0;
  bottom: 0;
  left: -3px;
  width: 6px;
  cursor: ew-resize;
}

.day-list.left .day-list-edge {
  left: auto;
  right: -3px;
}

/* 拖动改期确认弹窗（O-11） */
.scrim {
  position: fixed;
  inset: 0;
  z-index: 64;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgb(0 0 0 / 32%);
}

.move-dialog {
  width: min(360px, calc(100vw - 48px));
  padding: 14px 16px;
  border: 1px solid var(--line);
  border-radius: calc(10px * var(--scale));
  background: var(--raised);
  box-shadow: 0 16px 36px var(--shadow);
}

.dialog-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 10px;
}

.dialog-title {
  margin: 0;
  color: var(--text-1);
  font-size: calc(13px * var(--scale));
  font-weight: 700;
}

.dialog-close {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  border-radius: calc(5px * var(--scale));
  color: var(--text-3);
}

.dialog-close:hover {
  background: var(--hover);
  color: var(--text-1);
}

.move-line {
  margin: 0 0 6px;
  color: var(--text-2);
  font-size: calc(12px * var(--scale));
}

.move-line b {
  color: var(--text-1);
}

.move-arrow {
  margin: 0 6px;
  color: var(--accent-strong);
}

.dialog-note {
  margin: 0 0 10px;
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
}

.dialog-label {
  margin: 0 0 6px;
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.dialog-radio {
  display: block;
  margin: 0 0 4px;
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.dialog-foot {
  display: flex;
  justify-content: flex-end;
  gap: calc(8px * var(--scale));
  margin-top: 12px;
}

.btn {
  height: calc(26px * var(--scale));
  padding: 0 calc(12px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.btn.primary {
  border-color: transparent;
  background: var(--accent);
  color: var(--on-accent);
}

/* 待安排数、逾期数：纯文字（同原版），数字加粗居中 */
.pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
  white-space: nowrap;
}

.pill b {
  min-width: 28px;
  color: var(--text-1);
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  text-align: center;
}

.pill.alert b {
  color: var(--danger);
}

/* 日历文字颜色（用户自选，默认跟随透明度自适应） */
.font-color {
  position: relative;
  display: flex;
  flex: none;
  align-items: center;
}

.color-btn {
  display: grid;
  place-items: center;
  height: 26px;
  padding: 0 4px;
  border-radius: 8px;
}

.color-btn:hover {
  background: var(--hover);
}

.color-chip,
.chip {
  display: grid;
  place-items: center;
  width: 20px;
  height: 20px;
  border: 1px solid color-mix(in srgb, var(--line-strong) 70%, transparent);
  border-radius: 6px;
  color: var(--text-1);
  font-size: 11px;
  font-weight: 700;
}

.chip.on {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}

.chip.more {
  position: relative;
  overflow: hidden;
  color: var(--text-3);
  font-size: 10px;
}

.chip.more input {
  position: absolute;
  inset: 0;
  opacity: 0;
  cursor: pointer;
}

.adaptive-chip {
  background: linear-gradient(100deg, #212730 0 45%, #f4eee6 55% 100%);
}

.color-pop {
  position: absolute;
  top: calc(100% + 6px);
  right: 0;
  z-index: 40;
  padding: 8px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--raised);
  box-shadow: 0 10px 24px var(--shadow);
}

.opacity {
  display: flex;
  align-items: center;
  gap: 6px;
  color: var(--text-2);
  font-size: var(--fs-meta);
  white-space: nowrap;
  -webkit-user-select: none;
  user-select: none;
}

.opacity input {
  width: 96px;
  height: 18px;
  margin: 0;
  accent-color: var(--accent);
  cursor: pointer;
}

.value {
  min-width: 34px;
  color: var(--text-1);
  font-variant-numeric: tabular-nums;
  text-align: right;
}

/* 周视图、月视图：连在一起的一段式开关（同原版） */
.views {
  display: flex;
  align-items: center;
  gap: 2px;
  padding: calc(3px * var(--scale));
  border: 1px solid var(--line);
  border-radius: 999px;
}

.views button {
  height: 26px;
  padding: 0 calc(14px * var(--scale));
  border-radius: 999px;
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
  font-weight: 500;
}

.views button:hover {
  color: var(--text-1);
}

.views button.active {
  background: var(--surface-muted);
  color: var(--text-1);
}

.views .pin {
  display: grid;
  place-items: center;
  width: 26px;
  padding: 0;
}

.views .pin.active {
  background: var(--tint-11);
  color: var(--accent-strong);
}

/* 星期表头（同原版）：上内边距 5，左右外边距 14，上面一条分隔线，周末用主色深色版 */
.weekdays {
  display: grid;
  flex: none;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  margin: 0 14px;
  padding: 5px 0;
  border-top: 1px solid var(--line);
  color: var(--text-2);
  font-size: calc(12px * var(--scale));
  text-align: center;
}

.weekdays .weekend {
  color: var(--accent-strong);
}

/* ---- 显示日（2026-11 更新）：工具栏漏斗按钮 + 右侧下拉面板 ---- */
.day-filter {
  position: relative;
  display: flex;
  flex: none;
  align-items: center;
}

.day-btn {
  display: grid;
  place-items: center;
  width: 27px;
  height: 27px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(8px * var(--scale));
  background: var(--calendar-control-bg);
  color: var(--text-2);
}

.day-btn:hover {
  background: var(--calendar-control-hover-bg);
  color: var(--text-1);
}

/* 筛选生效时按钮点亮，提示当前不是“全部日期” */
.day-btn.on {
  border-color: color-mix(in srgb, var(--accent) 45%, transparent);
  background: var(--tint-11);
  color: var(--accent-strong);
}

.day-pop {
  position: absolute;
  top: calc(100% + 8px);
  right: 0;
  z-index: 40;
  width: 296px;
  padding: 10px;
  border: 1px solid var(--line);
  border-radius: calc(12px * var(--scale));
  background: var(--raised);
  box-shadow: 0 12px 28px var(--shadow);
}

.day-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 1px 3px 9px;
}

.day-title {
  color: var(--text-1);
  font-size: calc(13px * var(--scale));
  font-weight: 700;
}

.day-reset {
  color: var(--accent-strong);
  font-size: calc(11px * var(--scale));
}

.day-reset:hover {
  opacity: 0.8;
}

/* 选项行：图标 + 名称 + 说明，选中的行垫主色浅底并打勾 */
.day-opt {
  display: flex;
  align-items: center;
  gap: 9px;
  width: 100%;
  padding: 8px 9px;
  border-radius: calc(9px * var(--scale));
  text-align: left;
}

.day-opt:hover {
  background: var(--hover);
}

.day-opt.on {
  background: var(--tint-11);
}

.day-ico {
  flex: none;
  color: var(--text-2);
}

.day-opt.on .day-ico {
  color: var(--accent-strong);
}

.day-text {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.day-text b {
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
  font-weight: 600;
}

.day-opt.on .day-text b {
  color: var(--accent-strong);
}

.day-text i {
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
  font-style: normal;
}

.day-check {
  flex: none;
  color: var(--accent-strong);
}

/* 自定义星期的七个勾选块 */
.day-week {
  display: flex;
  gap: 5px;
  padding: 7px 2px 3px;
}

.week-chip {
  display: grid;
  place-items: center;
  width: 32px;
  height: 26px;
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.week-chip:hover {
  color: var(--text-1);
}

.week-chip.on {
  border-color: color-mix(in srgb, var(--accent) 45%, transparent);
  background: var(--tint-11);
  color: var(--accent-strong);
  font-weight: 600;
}

/* 保留开关行 */
.day-keep {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 6px;
  padding: 8px 3px 2px;
  border-top: 1px solid var(--line);
}

.day-keep .day-text i {
  font-size: calc(10px * var(--scale));
}

.switch {
  position: relative;
  flex: none;
  width: 34px;
  height: 19px;
  border-radius: 999px;
  background: var(--text-4, color-mix(in srgb, var(--text-3) 55%, transparent));
  transition: background 0.15s ease;
}

.switch.on {
  background: var(--accent);
}

.knob {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 15px;
  height: 15px;
  border-radius: 999px;
  background: #fff;
  box-shadow: 0 1px 2px var(--shadow);
  transition: left 0.15s ease;
}

.switch.on .knob {
  left: 17px;
}

.day-note {
  margin: 7px 3px 1px;
  color: var(--text-3);
  font-size: calc(10px * var(--scale));
}

/* ---- 筛选栏（漏斗按钮下方那条）：搜索 + 四个下拉 + 重置 ---- */
.filter-toggle {
  display: flex;
  flex: none;
  align-items: center;
}

.filter-bar {
  display: flex;
  flex: none;
  align-items: center;
  gap: 12px;
  margin: 0 14px;
  padding: 6px 0;
  border-bottom: 1px solid var(--line);
}

.search {
  flex: 1;
  min-width: 160px;
  max-width: 360px;
  height: 28px;
  padding: 0 10px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(8px * var(--scale));
  background: var(--calendar-control-bg);
  color: var(--text-1);
  font-size: 11px;
}

.search::placeholder {
  color: var(--text-3);
}

.search:focus {
  outline: none;
  border-color: color-mix(in srgb, var(--accent) 45%, transparent);
}

.filter-item {
  display: flex;
  flex: none;
  align-items: center;
  gap: 5px;
  color: var(--text-2);
  font-size: 11px;
  white-space: nowrap;
}

.filter-item select {
  height: 26px;
  padding: 0 6px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(7px * var(--scale));
  background: var(--calendar-control-bg);
  color: var(--text-1);
  font-size: 11px;
}

.filter-reset {
  flex: none;
  height: 26px;
  padding: 0 12px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: 999px;
  color: var(--text-2);
  font-size: 11px;
}

.filter-reset:hover {
  color: var(--accent-strong);
}

/* 日历设置（本次更新）：待办背景色 + 排序方式 */
.cal-settings {
  position: relative;
}

.cal-settings-pop {
  position: absolute;
  top: calc(100% + 6px);
  right: 0;
  z-index: 40;
  min-width: 240px;
  padding: 10px 12px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface-raised);
  box-shadow: 0 10px 26px var(--shadow);
}

.cs-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin: 0 0 8px;
}

.cs-label {
  flex: none;
  color: var(--text-2);
  font-size: 11.5px;
}

.cs-value {
  display: flex;
  justify-content: flex-end;
}

.cs-select {
  height: 26px;
  max-width: 130px;
  padding: 0 4px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 11.5px;
}

.cs-hint {
  margin: 2px 0 0;
  color: var(--text-3);
  font-size: 10.5px;
  line-height: 1.5;
}
</style>
