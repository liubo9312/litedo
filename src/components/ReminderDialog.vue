<script setup lang="ts">
// 到点提醒弹窗（本次更新，对齐原版）：提醒到点时弹出，可「更多」打开待办、
// 「稍后10分钟」推迟、「知道了」先收起（30 分钟后会再提醒，直到在消息中心处理）。
import { titleToPlain } from '../lib/titleFormat'
import { usePanelTeleport } from '../lib/panelTeleport'
import { api } from '../lib/api'
import { useUi } from '../stores/ui'
import type { RemindItem, TodoView } from '../types'

const props = defineProps<{ item: RemindItem }>()
const { target: tpTarget, ready: tpReady } = usePanelTeleport()
const emit = defineEmits<{ done: [handled: boolean] }>()

const ui = useUi()

/** 更多：打开这条提醒对应的待办编辑窗（子任务提醒会打开其父待办的子任务编辑） */
async function more() {
  emit('done', false)
  // 记录提醒：更多 = 跳到所在便签
  if (props.item.recordId && props.item.noteId) {
    ui.noteId = props.item.noteId
    return
  }
  try {
    const todos = await api.todos.list('all' as TodoView)
    const parent = todos.find((t) => t.id === props.item.todoId)
    if (parent) ui.openEditor(parent, props.item.stepId ?? undefined)
  } catch {
    /* 打不开就算了 */
  }
}

/** 稍后10分钟：把提醒时刻推后 10 分钟 */
async function snooze10() {
  const target = new Date(Date.now() + 10 * 60_000)
  const pad = (n: number) => String(n).padStart(2, '0')
  const at = `${target.getFullYear()}-${pad(target.getMonth() + 1)}-${pad(target.getDate())} ${pad(target.getHours())}:${pad(target.getMinutes())}`
  await api.todos.snoozeReminder(props.item.todoId, at, props.item.stepId, props.item.recordId ?? null, props.item.remindAt)
  emit('done', true)
}

/** 知道了：先收起，30 分钟后会再提醒（对齐原版的周期提醒） */
function ack() {
  emit('done', false)
}
</script>

<template>
  <!-- 挂进面板：弹窗只在面板范围内显示，不压到页签栏（见 App.vue 的 #litedo-panel） -->
  <Teleport v-if="tpReady" :to="tpTarget">
    <div class="rd-scrim" @click.self="ack">
      <div class="rd-card">
        <p class="rd-title"><span class="rd-ic">❕</span>待办提醒</p>
        <p class="rd-body" :title="titleToPlain(item.title)">{{ titleToPlain(item.title) }}</p>
        <div class="rd-foot">
          <button class="rd-btn" @click="more">更多</button>
          <button class="rd-btn" @click="snooze10">稍后10分钟</button>
          <button class="rd-btn primary" @click="ack">知道了</button>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.rd-scrim {
  position: absolute;
  inset: 0;
  z-index: 96;
  display: flex;
  align-items: flex-end;
  justify-content: center;
  padding: 0 16px 18px;
  background: rgb(0 0 0 / 20%);
}

.rd-card {
  width: min(480px, calc(100% - 32px));
  padding: 12px 16px;
  border: 1px solid var(--line);
  border-radius: calc(12px * var(--scale));
  background: var(--surface-raised);
  box-shadow: 0 12px 32px rgb(0 0 0 / 25%);
}

.rd-title {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0 0 4px;
  color: var(--danger);
  font-size: calc(12px * var(--scale));
  font-weight: 700;
}

.rd-ic {
  font-style: normal;
}

.rd-body {
  margin: 0;
  overflow: hidden;
  color: var(--text-1);
  font-size: calc(13px * var(--scale));
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rd-foot {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 12px;
}

.rd-btn {
  height: 28px;
  padding: 0 12px;
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-2);
  font-size: calc(11.5px * var(--scale));
}

.rd-btn:hover {
  background: var(--hover);
  color: var(--text-1);
}

.rd-btn.primary {
  background: var(--accent);
  border-color: var(--accent);
  color: var(--on-accent);
}

.rd-btn.primary:hover {
  background: color-mix(in srgb, var(--accent) 88%, #000000);
}
</style>
