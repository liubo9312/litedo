<script setup lang="ts">
// 周视图（CL-02）：七列，每列顶部是日期，下面是当天的待办。
// 显示日筛选：隐藏的日期整列移除，剩下的列均分宽度（保留开关会让有安排的列回来）。
import { computed } from 'vue'
import type { Todo } from '../types'
import { todayString } from '../lib/date'
import { api } from '../lib/api'
import { lunarMark } from '../lib/lunar'
import { useCalendar } from '../stores/calendar'
import { useUi } from '../stores/ui'
import CalTask from './CalTask.vue'
import CalChip from './CalChip.vue'
import Icon from '../components/Icon.vue'

const props = defineProps<{
  /** 这天要不要隐藏（CalendarApp 按显示日筛选和保留开关算好） */
  hidden: (day: string) => boolean
}>()

const emit = defineEmits<{ dropDay: [day: string, event: DragEvent]; dblclickDay: [day: string, event: MouseEvent] }>()

const cal = useCalendar()
const ui = useUi()

// 紧凑显示模式（本次更新）：周视图跟月视图一样用色块
const compact = computed(() => cal.displayMode === 'compact')

const visibleDays = computed(() => cal.days.filter((day) => !props.hidden(day)))

/** ＋ 新增当天待办（本次更新）：先建一条带该日期的待办，再打开编辑弹窗补细节。
 *  标题留空，弹窗里显示“请输入标题”占位符，不预填文字 */
async function addOn(day: string, event: MouseEvent) {
  let created: Todo | null = null
  const ok = await ui.perform(async () => {
    created = await api.todos.create({ title: '', dueDate: day })
  })
  if (ok && created) ui.openEditor(created)
}
const today = todayString()

// 星期几的真实名字（周日开始时第一列就是周日）
const DAY_NAMES = ['周日', '周一', '周二', '周三', '周四', '周五', '周六']

function labelOf(day: string) {
  const d = new Date(Number(day.slice(0, 4)), Number(day.slice(5, 7)) - 1, Number(day.slice(8, 10)))
  return DAY_NAMES[d.getDay()]
}

function dateOf(day: string) {
  return Number(day.slice(8, 10))
}

function isWeekend(day: string) {
  const d = new Date(Number(day.slice(0, 4)), Number(day.slice(5, 7)) - 1, Number(day.slice(8, 10)))
  return d.getDay() === 0 || d.getDay() === 6
}
</script>

<template>
  <div class="week" :style="{ gridTemplateColumns: `repeat(${visibleDays.length}, minmax(0, 1fr))` }">
    <section
      v-for="day in visibleDays"
      :key="day"
      :data-day="day"
      class="column"
      :class="{ today: day === today, picked: cal.selected === day, weekend: isWeekend(day) }"
      @click="cal.toggleSelected(day)"
      @dragover.prevent
      @drop="emit('dropDay', day, $event)"
      @dblclick="emit('dblclickDay', day, $event)"
    >
      <header class="head" :class="{ compact }">
        <span class="weekday" :class="{ weekend: isWeekend(day) }">{{ labelOf(day) }}</span>
        <span class="date">{{ dateOf(day) }}</span>
        <span class="lunar" :class="{ festival: lunarMark(day).festival, today: day === today }">{{ lunarMark(day).text }}</span>
        <span class="spacer" />
        <button class="day-add" :title="`添加 ${day} 待办`" @click.stop="addOn(day, $event)"><Icon name="plus" :size="12" /></button>
      </header>
      <div class="tasks" :class="{ compact }">
        <template v-if="!compact">
          <CalTask v-for="todo in cal.tasksOf(day)" :key="todo.id + todo.dueDate" :todo="todo" :day="day" />
        </template>
        <template v-else>
          <CalChip v-for="todo in cal.tasksOf(day)" :key="'c' + todo.id + todo.dueDate" :todo="todo" :day="day" />
        </template>
      </div>
    </section>
  </div>
</template>

<style scoped>
.week {
  display: grid;
  flex: 1;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  min-height: 0;
  margin: 0 14px 6px;
  border-top: 1px solid var(--line);
  border-left: 1px solid color-mix(in srgb, var(--line) 65%, transparent);
}

.column {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  background: transparent;
  border-right: 1px solid color-mix(in srgb, var(--line) 65%, transparent);
  border-bottom: 1px solid color-mix(in srgb, var(--line) 65%, transparent);
}

.column:hover {
  background: color-mix(in srgb, var(--accent) 5%, transparent);
}

.column.picked {
  background: color-mix(in srgb, var(--accent) 12%, transparent);
}

.column.today {
  background: color-mix(in srgb, var(--accent) 3%, transparent);
}

.column.today.picked {
  background: color-mix(in srgb, var(--accent) 8%, transparent);
}

.head {
  display: flex;
  flex: none;
  align-items: center;
  gap: 6px;
  padding: 4px 5px;
  color: var(--text-2);
  font-size: 12px;
}

/* 农历日 / 节日名（同原版月视图）：10.5 号；节日加粗，今天的节日用主色 */
.lunar {
  color: var(--text-3);
  font-size: 10.5px;
  white-space: nowrap;
}

.lunar.festival {
  color: var(--text-1);
  font-weight: 700;
}

.lunar.festival.today {
  color: var(--accent-strong);
}

.head .spacer {
  flex: 1;
}

.day-add {
  display: grid;
  place-items: center;
  width: 18px;
  height: 18px;
  border-radius: 5px;
  color: var(--text-3);
  opacity: 0;
  transition: opacity 0.12s ease;
}

.day-add:hover {
  background: var(--hover);
  color: var(--accent-strong);
}

.column:hover .day-add,
.head:focus-within .day-add {
  opacity: 1;
}

.weekday.weekend {
  color: var(--accent-strong);
}

/* 日期数字（同原版）：25 × 25、500 字重、次级文字色、直角 */
.date {
  display: inline-grid;
  place-items: center;
  min-width: 25px;
  height: 25px;
  padding: 0 3px;
  color: var(--text-2);
  font-size: 12px;
  font-weight: 500;
}

.today .date {
  background: var(--accent);
  color: var(--on-accent);
}

.tasks {
  flex: 1;
  min-height: 0;
  padding: 4px 2px;
  overflow-y: auto;
}
.tasks.compact {
  /* tasks 本来不是 flex，gap 不生效（色块挨着的根因） */
  display: flex;
  flex-direction: column;
  gap: 5px;
  padding: 6px 6px 8px;
  align-items: stretch;
}

/* 周视图空间宽裕，色块加高一点、离日期头和彼此都留出呼吸感 */
.tasks.compact .chip {
  min-height: 20px;
  padding: 3px 7px;
  gap: 6px;
}

.tasks.compact .chip-circle {
  width: 13px;
  height: 13px;
}

.head.compact {
  padding-top: 2px;
  padding-bottom: 2px;
}
</style>
