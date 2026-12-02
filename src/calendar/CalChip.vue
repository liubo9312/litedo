<script setup lang="ts">
// 紧凑模式的待办色块（本次更新，月/周视图共用）：状态内置配色、小完成圈、点击进编辑。
// 配色不开放自定义：已完成灰 / 逾期红 / 时间段蓝 / 今天到期橙 / 普通青绿。
import { computed } from 'vue'
import type { Todo } from '../types'
import { titleToPlain } from '../lib/titleFormat'
import { todayString } from '../lib/date'
import { useCalendar } from '../stores/calendar'
import { useUi } from '../stores/ui'

const props = defineProps<{ todo: Todo; day?: string }>()

const cal = useCalendar()
const ui = useUi()

/** 拖动改期（同 CalTask 的 O-11）：放进身份和来源日期 */
function onDragStart(event: DragEvent) {
  event.dataTransfer?.setData('text/plain', JSON.stringify({ id: props.todo.id, day: props.day }))
  if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move'
}

/** 拖到同一天的另一条待办上（本次更新）：在该天内部调整先后顺序 */
function onChipDragOver(event: DragEvent) {
  if (!props.day) return
  const raw = event.dataTransfer?.getData('text/plain')
  if (!raw) return
  try {
    const payload = JSON.parse(raw)
    if (payload.day !== props.day || payload.id === props.todo.id || props.todo.done) return
    event.preventDefault()
    event.stopPropagation()
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
  } catch {
    /* 拖的不是本应用的待办，交给格子 */
  }
}

function onChipDrop(event: DragEvent) {
  if (!props.day) return
  const raw = event.dataTransfer?.getData('text/plain')
  if (!raw) return
  try {
    const payload = JSON.parse(raw)
    if (payload.day !== props.day || payload.id === props.todo.id || props.todo.done) return
    event.preventDefault()
    event.stopPropagation()
    void cal.reorderWithinDay(props.day, payload.id, props.todo.id)
  } catch {
    /* 非本应用的拖动 */
  }
}

const bg = computed(() => {
  const today = todayString()
  if (props.todo.done) return '#a8adb3'
  const start = props.todo.dueDate
  const end = props.todo.dueEndDate ?? props.todo.dueDate
  if (start && (end ?? start) < today) return '#e05a6d'
  if (start && props.todo.startTime) return '#5a8fd0'
  if (start === today) return '#e8a23c'
  return '#57b39a'
})

const titleText = computed(() => `${props.todo.startTime ? `${props.todo.startTime} ` : ''}${titleToPlain(props.todo.title)}`)
</script>

<template>
  <div
    class="chip"
    :class="{ done: todo.done }"
    :style="{ background: bg }"
    :title="titleText"
    draggable="true"
    @dragstart="onDragStart"
    @dragover.stop="onChipDragOver"
    @drop.stop="onChipDrop"
    @click.stop="ui.openEditor(todo)"
  >
    <button
      class="chip-circle"
      :class="{ checked: todo.done }"
      :title="todo.done ? '标为未完成' : '标为已完成'"
      @click.stop="cal.toggleDone(todo)"
    >
      <svg v-if="todo.done" width="8" height="8" viewBox="0 0 24 24" fill="none" stroke="#3f8f79" stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m5.5 12.5 4.2 4.2L18.5 8" /></svg>
    </button>
    <span v-if="todo.startTime" class="chip-time">{{ todo.startTime }}</span>
    <span class="chip-label">{{ titleToPlain(todo.title) }}</span>
  </div>
</template>

<style scoped>
.chip {
  display: flex;
  align-items: center;
  gap: 4px;
  flex: none;
  min-width: 0;
  padding: 2px 5px;
  border-radius: 4px;
  text-align: left;
  cursor: pointer;
}

.chip:hover {
  filter: brightness(0.95);
}

/* 完成圈：白色描边，勾选后白底青勾（底色是状态色块） */
.chip-circle {
  display: grid;
  place-items: center;
  flex: none;
  width: 12px;
  height: 12px;
  border: 1.4px solid rgb(255 255 255 / 85%);
  border-radius: 50%;
}

.chip-circle:hover {
  background: rgb(255 255 255 / 30%);
}

.chip-circle.checked {
  background: #ffffff;
  border-color: #ffffff;
}

.chip-time {
  flex: none;
  color: rgb(255 255 255 / 78%);
  font-size: 9.5px;
  line-height: 15px;
}

.chip-label {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: #ffffff;
  font-size: 11px;
  line-height: 15px;
  font-weight: 500;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.chip.done {
  opacity: 0.55;
}

.chip.done .chip-label {
  text-decoration: line-through;
}
</style>
