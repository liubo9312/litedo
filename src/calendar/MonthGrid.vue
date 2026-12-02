<script setup lang="ts">
// 月视图（CL-03）：整月的格子。点某一天筛选当天，再点同一天取消。
// 选中只在当前格子上标出来（同原版），别的格子不加任何遮罩。
// 显示日筛选：被隐藏且没安排的日期渲染成空占位格，七列结构不动。
import { computed } from 'vue'
import { monthStart, todayString } from '../lib/date'
import { api } from '../lib/api'
import { lunarMark } from '../lib/lunar'
import type { Todo } from '../types'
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

// 紧凑显示模式（本次更新）：原版风格，色块铺满格子，密度更高，点色块直接进编辑
const compact = computed(() => cal.displayMode === 'compact')

/** ＋ 新增当天待办（本次更新）：先建一条带该日期的待办，再打开编辑弹窗补细节。
 *  标题留空，弹窗里显示“请输入标题”占位符，不预填文字 */
async function addOn(day: string, event: MouseEvent) {
  event.stopPropagation()
  let created: Todo | null = null
  const ok = await ui.perform(async () => {
    created = await api.todos.create({ title: '', dueDate: day })
  })
  if (ok && created) ui.openEditor(created)
}

const rows = computed(() => cal.days.length / 7)
const firstOfMonth = computed(() => monthStart(cal.anchor))
const today = todayString()

function isOutside(day: string) {
  return monthStart(day) !== firstOfMonth.value
}

function dateOf(day: string) {
  return Number(day.slice(8, 10))
}

function isWeekend(day: string) {
  const index = (new Date(day + 'T00:00:00').getDay() + 6) % 7
  return index >= 5
}

/** 是节日（非纯农历日）：节日名加粗；今天的节日用主色 */
function isFestival(day: string) {
  return lunarMark(day).festival
}

function isGhost(day: string) {
  return props.hidden(day)
}
</script>

<template>
  <div class="grid" :class="{ compact }" :style="{ gridTemplateRows: `repeat(${rows}, minmax(0, 1fr))` }">
    <div
      v-for="day in cal.days"
      :key="day"
      :data-day="day"
      class="cell"
      :class="{
        ghost: isGhost(day),
        outside: isOutside(day),
        today: day === today,
        picked: cal.selected === day,
        weekend: isWeekend(day),
      }"
      @click="isGhost(day) ? undefined : cal.toggleSelected(day)"
      @dragover.prevent
      @drop="isGhost(day) ? undefined : emit('dropDay', day, $event)"
      @dblclick="emit('dblclickDay', day, $event)"
    >
      <template v-if="!isGhost(day)">
        <div class="cell-head">
          <span class="num">{{ dateOf(day) }}</span>
          <span class="lunar" :class="{ festival: isFestival(day), today: day === today }">{{ lunarMark(day).text }}</span>
          <span class="spacer" />
          <button class="day-add" :title="`添加 ${day} 待办`" @click="addOn(day, $event)"><Icon name="plus" :size="12" /></button>
        </div>
        <div v-if="!compact" class="cell-tasks">
          <CalTask v-for="todo in cal.tasksOf(day)" :key="todo.id + todo.dueDate" :todo="todo" :day="day" />
        </div>
        <div v-else class="cell-chips">
          <CalChip v-for="todo in cal.tasksOf(day)" :key="todo.id + todo.dueDate" :todo="todo" :day="day" />
        </div>
      </template>
    </div>
  </div>
</template>

<style scoped>
.grid {
  display: grid;
  flex: 1;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  min-height: 0;
  margin: 0 6px 6px;
  border-top: 1px solid var(--line);
  border-left: 1px solid var(--line);
}

/* 格子的底色分档（同原版）：今天主色 3%，悬浮 5%，选中 12%，今天且选中 8%，非本月浅灰 */
.cell {
  position: relative;
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  background: transparent;
  border-right: 1px solid color-mix(in srgb, var(--line) 65%, transparent);
  border-bottom: 1px solid color-mix(in srgb, var(--line) 65%, transparent);
  cursor: default;
}

.cell:hover {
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

.cell.outside {
  /* 非本月的格子垫浅灰，但跟着面板透明度一起变透（同原版） */
  background: color-mix(in srgb, var(--subtle) calc(var(--panel-opacity) * 100%), transparent);
}

/* 被显示日筛选藏掉的格子：只留边框线撑住七列结构，日期和内容都不显示 */
.cell.ghost {
  background: color-mix(in srgb, var(--subtle) calc(var(--panel-opacity) * 60%), transparent);
  cursor: default;
}

.cell-head {
  display: flex;
  flex: none;
  align-items: center;
  gap: 5px;
  padding: 3px 5px 4px;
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

.cell:hover .day-add,
.cell-head:focus-within .day-add {
  opacity: 1;
}

.spacer {
  flex: 1;
}

/* 日期数字（同原版）：25 × 25、500 字重、次级文字色、直角；字号固定不随界面字号缩放 */
.num {
  display: inline-grid;
  place-items: center;
  min-width: 25px;
  height: 25px;
  padding: 0 3px;
  color: var(--text-2);
  font-size: 12px;
  font-weight: 500;
}

.outside .num {
  color: var(--text-3);
  font-weight: 400;
}

.today .num {
  background: var(--accent);
  color: var(--on-accent);
}

/* 农历日 / 节日名（同原版）：10.5 号次级色；节日加粗，今天的节日用主色 */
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

.cell-tasks {
  flex: 1;
  min-height: 0;
  padding: 0 0 4px;
  overflow-y: auto;
}

/* ---- 紧凑模式（本次更新）：小日期头 + 色块铺排，密度同原版 ---- */
.compact .cell-head {
  gap: 3px;
  padding: 2px 4px 1px;
}

.compact .num {
  min-width: 18px;
  height: 18px;
  font-size: 11px;
  font-weight: 600;
}

.compact .lunar {
  font-size: 9.5px;
}

.compact .day-add {
  width: 16px;
  height: 16px;
}

.cell-chips {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 0 3px 3px;
  overflow-y: auto;
}

</style>
