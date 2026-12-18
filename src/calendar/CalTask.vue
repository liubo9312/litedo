<script setup lang="ts">
import { titleToPlain } from '../lib/titleFormat'
import { useUi } from '../stores/ui'
import { draggingChip, setDraggingChip } from './dragState'
// 日历格子里的一条待办（CL-02、CL-04）：完成圈、优先级色点、标题、时间。
// 格子里不显示提醒图标，悬浮时能看到（CL-08）。
// 时间显示规则（O-04）：时间点在标题右侧；当天时间段在标题下方左对齐；跨日时段只在第一天显示开始时分。
import { computed, ref } from 'vue'
import type { Todo } from '../types'
import { useCalendar } from '../stores/calendar'
import { useCollections } from '../stores/collections'
import { useTodoColor } from '../lib/todoColor'
import { timeOf } from '../lib/date'

const props = defineProps<{ todo: Todo; compact?: boolean; day?: string }>()

const cal = useCalendar()
const ui = useUi()
const collections = useCollections()

// 小圆点跟着"待办颜色"设置走：默认清单色，无清单色时用优先级色（同色块）
const colorOf = useTodoColor(() => cal.colorMode)
const dotColor = computed<string | null>(() => {
  if (props.todo.priority) return colorOf(props.todo)
  if (cal.colorMode === 'list' && props.todo.listId) {
    if (collections.lists.find((list) => list.id === props.todo.listId)?.color) return colorOf(props.todo)
  }
  return null
})

// 拖动武装延迟（同 QuadrantView 的修复）：draggable 常驻时，双击的手抖 1~2px 就被当成拖动，
// 第二次点击被吞、dblclick 不触发——日历里"双击编辑有时没反应"的根因。
// 改成按住 150ms 才武装 draggable：快速点击/双击永不触发拖动，按住再拖照常。
const dragArmed = ref(false)
let armTimer = 0

function armDrag() {
  disarmDrag()
  armTimer = window.setTimeout(() => (dragArmed.value = true), 150)
}

function disarmDrag() {
  window.clearTimeout(armTimer)
  dragArmed.value = false
}
const remindTime = () => timeOf(props.todo.remindAt)

/** 拖到同一天的另一条待办上（本次更新）：在该天内部调整先后顺序。
 *  注意 dragover 阶段读不到 dataTransfer（恒为空），身份从 dragState 模块变量拿。 */
function onChipDragOver(event: DragEvent) {
  if (!props.day || props.todo.done) return
  // dragover 阶段 getData() 恒为空（安全限制），但 types 可读：用它确认是本应用的待办拖动
  const types = event.dataTransfer?.types
  if (!types || !types.includes('application/x-litedo-todo')) return
  const drag = draggingChip()
  if (drag && drag.id === props.todo.id) {
    // 悬停在拖动的这条自己上：允许，不显禁用，落下去=无操作
    event.preventDefault()
    event.stopPropagation()
    return
  }
  if (drag && drag.day !== props.day) return // 跨天：不拦，交给格子改日期
  event.preventDefault()
  event.stopPropagation()
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
}

function onChipDrop(event: DragEvent) {
  if (!props.day || props.todo.done) return
  // drop 阶段 dataTransfer 可读；优先模块变量，兜底解析
  let drag = draggingChip()
  if (!drag) {
    try {
      const raw = event.dataTransfer?.getData('application/x-litedo-todo')
      if (raw) drag = JSON.parse(raw)
    } catch {
      return
    }
  }
  if (!drag || drag.day !== props.day || drag.id === props.todo.id) return
  event.preventDefault()
  event.stopPropagation()
  void cal.reorderWithinDay(props.day, drag.id, props.todo.id)
}

/** 拖动改期（O-11）：把这条待办的身份和来源日期放进拖拽数据，同时记进模块变量 */
function onDragStart(event: DragEvent) {
  if (!props.day) {
    event.preventDefault()
    return
  }
  event.dataTransfer?.setData(
    'application/x-litedo-todo',
    JSON.stringify({ id: props.todo.id, day: props.day, repeatRule: props.todo.repeatRule ?? '', remindAt: props.todo.remindAt ?? '', title: props.todo.title }),
  )
  event.dataTransfer!.effectAllowed = 'move'
  setDraggingChip({ id: props.todo.id, day: props.day })
}

/** 标题下方的时间文字（O-04）：当天时间段显示起止，跨日只在第一天显示开始时分 */
const timeBelow = computed(() => {
  if (props.compact || !props.todo.startTime) return ''
  const spanned = !!props.todo.dueEndDate && props.todo.dueEndDate !== props.todo.dueDate
  if (spanned) {
    // 跨日时段：只在第一天显示开始时分
    if (props.day && props.day !== props.todo.dueDate) return ''
    return props.todo.endTime ? `${props.todo.startTime} - ${props.todo.endTime}` : `开始 ${props.todo.startTime}`
  }
  // 当天时间段：起止放标题下方
  if (props.todo.endTime) return `${props.todo.startTime} - ${props.todo.endTime}`
  return ''
})
</script>

<template>
  <div
    class="task"
    :class="{ done: todo.done, compact }"
    :draggable="dragArmed"
    :title="remindTime() ? `${todo.title} · 提醒 ${remindTime()}` : todo.title"
    @mousedown="armDrag"
    @mouseup="disarmDrag"
    @mouseleave="disarmDrag"
    @dragstart="onDragStart"
    @dragover.stop="onChipDragOver"
    @drop.stop="onChipDrop"
    @dragend.stop="setDraggingChip(null); disarmDrag()"
    @dblclick.stop="ui.openEditor(todo)"
    @contextmenu.prevent.stop="ui.openMenu($event, todo)"
  >
    <button class="circle" :class="{ checked: todo.done }" :title="todo.done ? '标为未完成' : '标为已完成'" @click.stop="cal.toggleDone(todo)">
      <svg v-if="todo.done" width="9" height="9" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="m5.5 12.5 4.2 4.2L18.5 8" />
      </svg>
    </button>
    <span v-if="dotColor" class="dot" :style="{ background: dotColor }" />
    <div class="body">
      <span class="title">{{ titleToPlain(todo.title) }}</span>
      <span v-if="!timeBelow && todo.startTime && !compact" class="time">{{ todo.startTime }}</span>
      <span v-if="timeBelow" class="time-below">{{ timeBelow }}</span>
    </div>
  </div>
</template>

<style scoped>
.task {
  display: flex;
  align-items: flex-start;
  gap: 5px;
  min-width: 0;
  padding: 1px 4px;
  border-radius: 5px;
  /* 格子里的文字不随界面字号缩放（同原版）：标题 11.5、时间 10.5，比工具栏小一号 */
  line-height: 17px;
}

.task:hover {
  background: var(--hover);
}

.circle {
  flex: none;
  display: grid;
  place-items: center;
  width: 14px;
  height: 14px;
  margin-top: 1.5px;
  border: 1.5px solid var(--line-strong);
  border-radius: 50%;
  background: transparent;
}

.circle.checked {
  border-color: var(--completed-check);
  background: var(--completed-check);
}

.dot {
  flex: none;
  width: 6px;
  height: 6px;
  margin-top: 5.5px;
  border-radius: 50%;
}

/* 标题行 + 下方时间行的容器（O-04） */
.body {
  display: flex;
  flex: 1 1 auto;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 0 6px;
  min-width: 0;
}

.title {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  color: var(--text-1);
  font-size: 11.5px;
  font-weight: 400;
  line-height: inherit;
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  overflow-wrap: anywhere;
}

.title {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  color: var(--text-1);
  font-size: 11.5px;
  font-weight: 400;
  line-height: inherit;
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  overflow-wrap: anywhere;
}

.done .title {
  color: var(--completed-text);
  text-decoration: line-through;
}

.time-below {
  flex-basis: 100%;
  color: var(--text-3);
  font-size: 10.5px;
  line-height: 1.4;
}

.time {
  flex: none;
  margin-left: auto;
  color: var(--text-2);
  font-size: 10.5px;
  line-height: inherit;
}
</style>
