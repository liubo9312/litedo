<script setup lang="ts">
// 本月视图（TD-03 重构）：整月小日历 + 待办列表（原版行为）。
// 点某一天筛选当天的待办，再点同一天取消；“今天”按钮回到当月并选中今天；日历可收起。
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useSettings } from '../stores/settings'
import { listen } from '@tauri-apps/api/event'
import { api } from '../lib/api'
import { addDays, addMonths, daysInMonth, monthEnd, monthStart, parseDate, todayString, weekdayIndex } from '../lib/date'
import type { Step, Todo } from '../types'
import { useUi } from '../stores/ui'
import Icon from './Icon.vue'
import TodoRow from './TodoRow.vue'

const ui = useUi()
const anchor = ref(todayString())
const selected = ref<string | null>(null)
const collapsed = ref(false)
const todos = ref<Todo[]>([])

/** 一周从周日开始吗（R-05，跟着设置走） */
const sunStart = computed(() => settings.current?.weekStart === 'sun')
const settings = useSettings()
let unlisten: (() => void) | undefined

const first = computed(() => monthStart(anchor.value))
const last = computed(() => monthEnd(anchor.value))
const monthLabel = computed(() => `${anchor.value.slice(0, 4)}年${Number(anchor.value.slice(5, 7))}月`)

/** 月历前的占位天数（周一开始） */
const leading = computed(() => weekdayIndex(first.value, sunStart.value))

const gridRows = computed(() => Math.ceil((leading.value + daysInMonth(anchor.value)) / 7))

/** 整张格子：本月的日子 + 相邻月补位的日子（淡显、不可点） */
const cells = computed(() => {
  const total = gridRows.value * 7
  return Array.from({ length: total }, (_, i) => {
    const date = addDays(first.value, i - leading.value)
    return { date, outside: date < first.value || date > last.value }
  })
})

/** 待办覆盖某天：自己的日期，或任意子任务的日期落在当天（本次更新） */
function covers(todo: Todo, day: string): boolean {
  if (todo.dueDate !== null && todo.dueDate <= day && day <= (todo.dueEndDate ?? todo.dueDate)) return true
  return todo.steps.some((s) => s.dueDate !== null && s.dueDate <= day)
}

function todosOfDay(day: string): Todo[] {
  return todos.value.filter((t) => covers(t, day))
}

const shown = computed(() => (selected.value ? todosOfDay(selected.value) : todos.value))

async function load() {
  todos.value = await api.todos.range(first.value, last.value)
}

// ---- 拖拽排序（本次更新）：可见列表内手动调整先后（只允许未完成、同置顶状态之间拖）----
const dragId = ref<string | null>(null)
const dropId = ref<string | null>(null)

function dragStart(todo: Todo, event: DragEvent) {
  if (todo.done) {
    event.preventDefault()
    return
  }
  dragId.value = todo.id
  event.dataTransfer?.setData('text/plain', todo.id)
  if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move'
}

function dragOver(event: DragEvent, todo: Todo) {
  dropId.value = null
  const drag = dragId.value ? todos.value.find((t) => t.id === dragId.value) : null
  if (!drag || drag.pinned !== todo.pinned || todo.done) return
  const self = drag.id === todo.id
  // 自己（含自己的子任务区）也允许悬停，不显禁用图标；落下去=无操作
  event.preventDefault()
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
  if (!self) dropId.value = todo.id
}

async function drop(todo: Todo, event: DragEvent) {
  event.preventDefault()
  const id = dragId.value
  dragId.value = null
  dropId.value = null
  if (!id || id === todo.id || todo.done) return
  const ids = shown.value.filter((t) => !t.done).map((t) => t.id)
  const from = ids.indexOf(id)
  const to = ids.indexOf(todo.id)
  if (from < 0 || to < 0) return
  ids.splice(to, 0, ...ids.splice(from, 1))
  await ui.perform(() => api.todos.reorder(ids))
}

function shift(months: number) {
  anchor.value = addMonths(anchor.value, months)
  selected.value = null
}

function pick(day: string) {
  selected.value = selected.value === day ? null : day
}

/** 列表空白处也可落下（本次更新）：拖到列表末尾 */
function listDragOver(event: DragEvent) {
  if (!dragId.value) return
  event.preventDefault()
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
}

async function listDrop(event: DragEvent) {
  if (event.defaultPrevented || !dragId.value) return
  const id = dragId.value
  dragId.value = null
  dropId.value = null
  const ids = shown.value.filter((t) => !t.done).map((t) => t.id)
  if (!ids.includes(id)) return
  ids.splice(ids.indexOf(id), 1)
  ids.push(id)
  await ui.perform(() => api.todos.reorder(ids))
}

/** 子任务排序落库（本次更新） */
async function onStepsUpdate(parentId: string, steps: Step[]) {
  await ui.perform(async () => {
    await api.todos.update(parentId, { steps })
    await load()
  })
}

/** 点年月：回到整月（原版 D-04） */
function showWholeMonth() {
  selected.value = null
}

function backToToday() {
  anchor.value = todayString()
  selected.value = todayString()
}

onMounted(async () => {
  await load()
  unlisten = await listen('todos-changed', load)
})

onUnmounted(() => {
  unlisten?.()
})
</script>

<template>
  <main class="month">
    <header class="head">
      <div class="nav">
        <button class="nav-btn" title="上一月" @click="shift(-1)"><Icon name="chevron-left" :size="14" /></button>
        <button class="range" title="回到整月" @click="showWholeMonth">{{ monthLabel }}</button>
        <button class="nav-btn" title="下一月" @click="shift(1)"><Icon name="chevron-right" :size="14" /></button>
        <button class="back" title="定位并选中今天" @click="backToToday">今天</button>
      </div>
      <button class="toggle" :title="collapsed ? '展开日历' : '收起日历'" @click="collapsed = !collapsed">
        <Icon :name="collapsed ? 'chevron-down' : 'chevron-up'" :size="14" />
      </button>
    </header>

    <div v-if="!collapsed" class="grid" :style="{ gridTemplateRows: `repeat(${gridRows}, minmax(0, 1fr))` }">
      <button
        v-for="(cell, i) in cells"
        :key="cell.date"
        class="cell"
        :class="{
          outside: cell.outside,
          weekend: !cell.outside && [5, 6].includes(parseDate(cell.date).getDay()),
          today: cell.date === todayString(),
          picked: cell.date === selected,
        }"
        :disabled="cell.outside"
        @click="pick(cell.date)"
      >
        {{ Number(cell.date.slice(8, 10)) }}
      </button>
    </div>

    <div class="list-head">
      <span v-if="selected" class="filter">{{ Number(selected.slice(5, 7)) }}月{{ Number(selected.slice(8, 10)) }}日的待办</span>
      <span v-else class="filter">全部待办</span>
      <span class="count">{{ shown.length }}</span>
    </div>

    <div class="list" @dragover="listDragOver" @drop="listDrop">
      <TodoRow
        v-for="(t, index) in shown"
        :key="t.id"
        :todo="t"
        :number="String(index + 1)"
        :drop-before="dropId === t.id"
        :dragging="dragId === t.id"
        @dragstart="dragStart(t, $event)"
        @dragover="dragOver($event, t)"
        @drop="drop(t, $event)"
        @dragend="dragId = null; dropId = null"
        @steps-update="onStepsUpdate"
      />
      <p v-if="!shown.length" class="empty">这个范围没有待办</p>
    </div>
  </main>
</template>

<style scoped>
.month {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
  padding: 0 14px 12px;
  overflow-y: auto;
}

.head {
  display: flex;
  flex: none;
  align-items: center;
  gap: 10px;
  height: 40px;
}

.nav {
  display: flex;
  align-items: center;
  gap: 3px;
}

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

.range {
  padding: 0 calc(6px * var(--scale));
  border-radius: calc(6px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
  font-weight: 500;
  white-space: nowrap;
}

.range:hover {
  background: var(--calendar-control-hover-bg);
  color: var(--text-1);
}

.back {
  height: 27px;
  padding: 0 calc(10px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(8px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.back:hover {
  color: var(--text-1);
}

.toggle {
  margin-left: auto;
  display: grid;
  place-items: center;
  width: 27px;
  height: 27px;
  border-radius: calc(8px * var(--scale));
  color: var(--text-2);
}

.toggle:hover {
  background: var(--hover);
  color: var(--text-1);
}

/* 小日历：直角格子，今天主色淡底，选中主色 12%（同日历视图的格档） */
.grid {
  display: grid;
  flex: none;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  gap: 2px;
  margin-top: 2px;
}

.cell {
  display: grid;
  place-items: center;
  min-height: 34px;
  border: 0;
  border-radius: calc(6px * var(--scale));
  background: transparent;
  color: var(--text-2);
  font-size: calc(12px * var(--scale));
  cursor: pointer;
}

.cell:hover:not(:disabled) {
  background: color-mix(in srgb, var(--accent) 5%, transparent);
}

.cell.today {
  background: color-mix(in srgb, var(--accent) 3%, transparent);
}

.cell.picked {
  background: color-mix(in srgb, var(--accent) 12%, transparent);
}

.cell.today.picked {
  background: color-mix(in srgb, var(--accent) 8%, transparent);
}

/* 周末数字用主色深色版（同日历视图的日期格） */
.cell.weekend {
  color: var(--accent-strong);
}

/* 相邻月补位的日子：淡显，不可点 */
.cell.outside {
  background: transparent;
  color: var(--text-3);
  opacity: 0.55;
  cursor: default;
}

.list-head {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  margin-top: 10px;
  min-height: 28px;
}

.filter {
  color: var(--text-2);
  font-size: calc(12px * var(--scale));
  font-weight: 650;
}

.count {
  color: var(--text-3);
  font-size: calc(11px * var(--scale));
}

.list {
  flex: 1;
  min-height: 0;
}

.empty {
  margin: 18px 0 0;
  color: var(--text-3);
  font-size: calc(11px * var(--scale));
}
</style>
