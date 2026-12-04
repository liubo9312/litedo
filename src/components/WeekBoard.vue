<script setup lang="ts">
// 本周视图（TD-03 重构）：按日期分段看这一周（原版行为）。
// ‹ › 换周；“回本周”回到当前周；每天一段，段内可直接添加；
// “归纳”把这一周的文字版周报复制到剪贴板（TD-31 简化版）。
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { api } from '../lib/api'
import { addDays, parseDate, startOfWeek, todayString, toDateString, WEEKDAY_LABELS, weekdayIndex } from '../lib/date'
import type { Step, Todo } from '../types'
import { useUi } from '../stores/ui'
import { useSettings } from '../stores/settings'
import Icon from './Icon.vue'
import TodoRow from './TodoRow.vue'

const ui = useUi()
const settings = useSettings()

/** 一周从周日开始吗（R-05，跟着设置走） */
const sunStart = computed(() => settings.current?.weekStart === 'sun')


const anchor = ref(todayString())
const todos = ref<Todo[]>([])
const addingDay = ref<string | null>(null)
const newText = ref('')
let unlisten: (() => void) | undefined

const start = computed(() => startOfWeek(anchor.value, sunStart.value))
const days = computed(() => Array.from({ length: 7 }, (_, i) => addDays(start.value, i)))
const end = computed(() => days.value[6])
const isCurrentWeek = computed(() => start.value === startOfWeek(todayString(), sunStart.value))

const rangeLabel = computed(() => {
  const a = start.value
  const b = end.value
  const ma = Number(a.slice(5, 7))
  const da = Number(a.slice(8, 10))
  const mb = Number(b.slice(5, 7))
  const db = Number(b.slice(8, 10))
  return ma === mb ? `${ma}月${da}日 — ${db}日` : `${ma}月${da}日 — ${mb}月${db}日`
})

/** 待办覆盖某天：自己的日期，或任意子任务的日期落在当天（本次更新：子任务独立日期） */
function coversDay(t: Todo, day: string): boolean {
  if (t.dueDate !== null && t.dueDate <= day && day <= (t.dueEndDate ?? t.dueDate)) return true
  return t.steps.some((s) => s.dueDate !== null && s.dueDate <= day)
}

function byDay(day: string): Todo[] {
  return todos.value.filter((t) => coversDay(t, day))
}

function dayTitle(day: string): string {
  const d = parseDate(day)
  return `${['周日', '周一', '周二', '周三', '周四', '周五', '周六'][d.getDay()]} ${Number(day.slice(5, 7))}.${Number(day.slice(8, 10))}`
}

function isToday(day: string): boolean {
  return day === todayString()
}

async function load() {
  todos.value = await api.todos.range(start.value, end.value)
}

// ---- 拖拽（本次更新）：同一天内 = 排序；拖到另一天 = 改期到那天 ----
const dragId = ref<string | null>(null)
const dropId = ref<string | null>(null)
const dragDay = ref<string | null>(null)

function dragStart(day: string, todo: Todo, event: DragEvent) {
  if (todo.done) {
    event.preventDefault()
    return
  }
  dragId.value = todo.id
  dragDay.value = day
  event.dataTransfer?.setData('text/plain', todo.id)
  if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move'
}

function dragOver(event: DragEvent, day: string, todo: Todo) {
  dropId.value = null
  const drag = dragId.value ? todos.value.find((t) => t.id === dragId.value) : null
  if (!drag || drag.pinned !== todo.pinned || todo.done) return
  const self = drag.id === todo.id && dragDay.value === day
  // 同一天：按当前排序方式的限制微调先后；跨天 = 改期到目标天（本次更新，不限制）
  if (dragDay.value === day && !self) {
    const mode = settings.current?.sortMode ?? 'added-desc'
    if (mode === 'added-asc' && !drag.pinned) return
    if (mode === 'priority' && drag.priority !== todo.priority) return
    if (mode === 'due' && (drag.dueDate !== todo.dueDate || (drag.startTime ?? '') !== (todo.startTime ?? ''))) return
    if (mode === 'deadline') {
      const key = (t: Todo) => `${t.dueDate ?? ''}|${t.endTime || t.startTime || ''}`
      if (key(drag) !== key(todo)) return
    }
  }
  // 自己（含自己的子任务区）也允许悬停，不显禁用图标；落下去=无操作
  event.preventDefault()
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
  if (!self) dropId.value = todo.id
}

async function drop(day: string, todo: Todo, event: DragEvent) {
  event.preventDefault()
  const id = dragId.value
  const fromDay = dragDay.value
  dragId.value = null
  dropId.value = null
  dragDay.value = null
  if (!id || todo.done) return
  if (fromDay === day) {
    // 同一天：调整先后顺序
    if (id === todo.id) return
    const ids = byDay(day).filter((t) => !t.done).map((t) => t.id)
    const from = ids.indexOf(id)
    const to = ids.indexOf(todo.id)
    if (from < 0 || to < 0) return
    ids.splice(to, 0, ...ids.splice(from, 1))
    await ui.perform(() => api.todos.reorder(ids))
  } else {
    // 拖到另一天 = 改期到那天（本次更新）
    await ui.perform(async () => {
      await api.todos.update(id, { dueDate: day })
      await load()
    })
    ui.notify(`已改期到 ${Number(day.slice(5, 7))}月${Number(day.slice(8, 10))}日`)
  }
}

/** 段内空白处也可落下（本次更新）：拖动经过行间空隙不再显示禁用图标 */
function dayDragOver(event: DragEvent) {
  if (!dragId.value) return
  event.preventDefault()
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
}

/** 落在同一天段的空白处：同天 = 保持原位，跨天 = 改期到那天 */
async function dayDrop(event: DragEvent, day: string) {
  if (event.defaultPrevented || !dragId.value) return
  const id = dragId.value
  const fromDay = dragDay.value
  dragId.value = null
  dropId.value = null
  dragDay.value = null
  if (fromDay === day) return
  await ui.perform(async () => {
    await api.todos.update(id, { dueDate: day })
    await load()
  })
  ui.notify(`已改期到 ${Number(day.slice(5, 7))}月${Number(day.slice(8, 10))}日`)
}

function shift(weeks: number) {
  anchor.value = addDays(anchor.value, weeks * 7)
}

async function backToThisWeek() {
  anchor.value = todayString()
}

async function addTodo(day: string) {
  const title = newText.value.trim()
  if (!title) return
  await api.todos.create({ title, dueDate: day })
  newText.value = ''
  addingDay.value = null
  await load()
}

/** 子任务排序落库（本次更新） */
async function onStepsUpdate(parentId: string, steps: Step[]) {
  await ui.perform(async () => {
    await api.todos.update(parentId, { steps })
    await load()
  })
}

/** 本周归纳（TD-31 简化版）：生成文字版周报并复制到剪贴板 */
async function copyWeekReport() {
  const lines: string[] = [`本周待办归纳（${rangeLabel.value}）`]
  for (const day of days.value) {
    const list = byDay(day)
    lines.push('')
        lines.push(`【${['周日', '周一', '周二', '周三', '周四', '周五', '周六'][parseDate(day).getDay()]} ${Number(day.slice(5, 7))}.${Number(day.slice(8, 10))}${isToday(day) ? ' · 今天' : ''}】`)
    if (!list.length) lines.push('（无）')
    for (const t of list) lines.push(`${t.done ? '✓' : '·'} ${t.title}${t.done ? '' : t.progress !== null ? `（${t.progress}%）` : ''}`)
  }
  await navigator.clipboard.writeText(lines.join('\n'))
  ui.notify('本周归纳已复制，可粘贴到文档或聊天中')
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
  <main class="week">
    <header class="head" data-tauri-drag-region>
      <div class="nav">
        <button class="nav-btn" title="上一周" @click="shift(-1)"><Icon name="chevron-left" :size="14" /></button>
        <span class="range" data-tauri-drag-region>{{ rangeLabel }}</span>
        <button class="nav-btn" title="下一周" @click="shift(1)"><Icon name="chevron-right" :size="14" /></button>
        <button v-if="!isCurrentWeek" class="back" @click="backToThisWeek">回本周</button>
      </div>
      <button class="report" title="复制本周文字版周报" @click="copyWeekReport">归纳</button>
    </header>

    <section
      v-for="day in days"
      :key="day"
      class="day"
      :class="{ today: isToday(day) }"
      @dragover="dayDragOver($event)"
      @drop="dayDrop($event, day)"
    >
      <header class="day-head">
        <span class="day-label" :class="{ weekend: [5, 6].includes(parseDate(day).getDay()) }">{{ dayTitle(day) }}</span>
        <span v-if="isToday(day)" class="today-chip">今天</span>
        <span class="spacer" />
        <button class="day-add" :title="`添加${Number(day.slice(5, 7))}月${Number(day.slice(8, 10))}日待办`" @click="addingDay = addingDay === day ? null : day">
          <Icon name="plus" :size="14" />
        </button>
      </header>
      <form v-if="addingDay === day" class="day-new" @submit.prevent="addTodo(day)">
        <input v-model="newText" class="day-input" :placeholder="`添加${Number(day.slice(5, 7))}月${Number(day.slice(8, 10))}日待办`" maxlength="200" />
        <button class="day-send" type="submit" :disabled="!newText.trim()"><Icon name="send" :size="14" /></button>
      </form>
      <div v-if="byDay(day).length" class="day-todos">
        <TodoRow
          v-for="(t, index) in byDay(day)"
          :key="t.id"
          :todo="t"
          :number="String(index + 1)"
          :drop-before="dropId === t.id"
          :dragging="dragId === t.id"
          @dragstart="dragStart(day, t, $event)"
          @dragover="dragOver($event, day, t)"
          @drop="drop(day, t, $event)"
          @dragend="dragId = null; dropId = null; dragDay = null"
          @steps-update="onStepsUpdate"
        />
      </div>
      <p v-else class="day-empty">这一天没有安排</p>
    </section>
  </main>
</template>

<style scoped>
.week {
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
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
  font-weight: 500;
  white-space: nowrap;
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

.report {
  margin-left: auto;
  height: 27px;
  padding: 0 calc(10px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(8px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.report:hover {
  color: var(--accent-strong);
  border-color: var(--accent);
}

.day {
  margin-top: 10px;
}

.day-head {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 28px;
}

.day-label {
  color: var(--text-1);
  font-size: calc(12.5px * var(--scale));
  font-weight: 650;
}

.day-label.weekend {
  color: var(--accent-strong);
}

.today-chip {
  padding: 1px calc(6px * var(--scale));
  border-radius: 999px;
  background: var(--tint-16);
  color: var(--accent-strong);
  font-size: calc(10px * var(--scale));
}

.spacer {
  flex: 1;
}

.day-add {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  border-radius: calc(6px * var(--scale));
  color: var(--text-3);
}

.day-add:hover {
  background: var(--hover);
  color: var(--accent-strong);
}

.day-new {
  display: flex;
  align-items: center;
  gap: calc(4px * var(--scale));
  margin: 2px 0 4px calc(16px * var(--scale));
  padding: 0 2px 0 calc(8px * var(--scale));
  border: 1px solid var(--input-border);
  border-radius: var(--r-control);
  background: var(--surface-input);
}

.day-input {
  flex: 1;
  min-width: 0;
  height: 26px;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
}

.day-send {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  border-radius: calc(6px * var(--scale));
  color: var(--accent-strong);
}

.day-send:disabled {
  color: var(--text-3);
  cursor: default;
}

.day-todos {
  margin-left: 0;
}

.day-empty {
  margin: 2px 0 0 calc(16px * var(--scale));
  color: var(--text-3);
  font-size: calc(11px * var(--scale));
}

.today .day-label {
  color: var(--accent-strong);
}
</style>
