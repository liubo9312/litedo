<script setup lang="ts">
import { titleToPlain } from '../lib/titleFormat'
// 消息中心（B-05）：铃铛点开的浮层。列出到点还没处理的待办提醒；
// 每条可以再提醒（10 分钟/30 分钟/1 小时/明天此时）、忽略、打开（定位到待办）、完成。
// 没有消息时是睡着的猫（CT-12）。
import { computed, onMounted, ref } from 'vue'
import { api } from '../lib/api'
import type { RemindItem, Step, TodoView } from '../types'
import { useTodos } from '../stores/todos'
import { useUi } from '../stores/ui'
import CatFace from './CatFace.vue'
import Icon from './Icon.vue'

const emit = defineEmits<{ close: [] }>()

const todos = useTodos()
const ui = useUi()

const items = ref<RemindItem[]>([])
const snoozeOpen = ref<string | null>(null) // 正在展开“再提醒”菜单的那条

/** 展开键：待办=待办 id+子任务 id；记录=便签 id+记录 id，互不冲突 */
function itemKey(item: RemindItem): string {
  return item.todoId + (item.stepId ?? '') + (item.recordId ?? '')
}
const busy = ref(false)

const SNOOZES = [
  { label: '10分钟后', minutes: 10 },
  { label: '30分钟后', minutes: 30 },
  { label: '1小时后', minutes: 60 },
  { label: '明天此时', minutes: 60 * 24 },
] as const

onMounted(load)

async function load() {
  items.value = await api.todos.remindersDue()
  // 本次更新：消息中心的增减立即同步铃铛角标（不等下一轮 60 秒轮询）
  ui.badge = items.value.length
}

/** 原定的提醒时间：今天显示时刻，跨天带上日期 */
function originalTime(item: RemindItem): string {
  if (!item.remindAt) return ''
  const today = new Date()
  const pad = (n: number) => String(n).padStart(2, '0')
  const todayStr = `${today.getFullYear()}-${pad(today.getMonth() + 1)}-${pad(today.getDate())}`
  const day = item.remindAt.slice(0, 10)
  const time = item.remindAt.slice(11, 16)
  return day === todayStr ? time : `${Number(day.slice(5, 7))}月${Number(day.slice(8, 10))}日 ${time}`
}

/** 把某个时刻往后的分钟数换成新的提醒时刻 */
function nextAt(minutes: number): string {
  const target = new Date(Date.now() + minutes * 60_000)
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${target.getFullYear()}-${pad(target.getMonth() + 1)}-${pad(target.getDate())} ${pad(target.getHours())}:${pad(target.getMinutes())}`
}

async function dismiss(item: RemindItem) {
  busy.value = true
  try {
    await ui.perform(() => api.todos.dismissReminder(item.todoId, item.remindAt, item.stepId, item.recordId ?? null))
    await load()
  } finally {
    busy.value = false
  }
}

async function snooze(item: RemindItem, minutes: number) {
  busy.value = true
  try {
    await ui.perform(() => api.todos.snoozeReminder(item.todoId, nextAt(minutes), item.stepId, item.recordId ?? null, item.remindAt))
    snoozeOpen.value = null
    await load()
    ui.notify('提醒已往后推')
  } finally {
    busy.value = false
  }
}

/** 完成：顶层待办直接勾完成；子任务把它勾成已完成 */
async function complete(item: RemindItem) {
  busy.value = true
  try {
    if (item.stepId) {
      const all = await api.todos.list('all' as TodoView)
      const parent = all.find((t) => t.id === item.todoId)
      if (parent) {
        const flip = (steps: Step[]): Step[] =>
          steps.map((s) =>
            s.id === item.stepId
              ? { ...s, done: true, autoDone: s.autoDone }
              : { ...s, children: flip(s.children) },
          )
        await api.todos.update(item.todoId, { steps: flip(parent.steps) })
      }
    } else {
      await api.todos.setDone(item.todoId, true)
    }
    await load()
    await todos.load()
  } finally {
    busy.value = false
  }
}

/** “打开”：定位到这条待办（子任务提醒定位到其父待办） */
async function locate(item: RemindItem) {
  emit('close')
  try {
    const all = await api.todos.list('all' as TodoView)
    const parent = all.find((t) => t.id === item.todoId)
    if (parent) {
      ui.openEditor(parent, item.stepId ?? undefined)
      return
    }
  } catch {
    /* 回退到定位 */
  }
  const todo = todos.items.find((t) => t.id === item.todoId)
  if (todo) void todos.locate(todo)
}

const heading = computed(() => `${items.value.length} 条提醒`)
</script>

<template>
  <div class="bell-panel">
    <template v-if="items.length">
      <p class="head">{{ heading }}</p>
      <div class="list">
        <div v-for="item in items" :key="item.todoId + (item.stepId ?? '') + (item.recordId ?? '')" class="msg">
          <p class="msg-title" :title="titleToPlain(item.title)">{{ titleToPlain(item.title) }}</p>
          <p class="msg-time">原定提醒时间：{{ originalTime(item) }}</p>
          <div class="msg-actions">
            <button class="msg-btn" :disabled="busy" @click="snoozeOpen = itemKey(item) === snoozeOpen ? null : itemKey(item)">
              再提醒
            </button>
            <button class="msg-btn" :disabled="busy" @click="dismiss(item)">忽略</button>
            <button class="msg-btn" :disabled="busy" @click="locate(item)">打开</button>
            <button v-if="!item.recordId" class="msg-btn primary" :disabled="busy" @click="complete(item)">完成</button>
            <button v-else class="msg-btn primary" :disabled="busy" @click="locate(item)">打开</button>
          </div>
          <div v-if="snoozeOpen === itemKey(item)" class="snooze-inline">
            <button
              v-for="option in SNOOZES"
              :key="option.minutes"
              class="snooze-item"
              :disabled="busy"
              @click="snooze(item, option.minutes)"
            >
              {{ option.label }}
            </button>
          </div>
        </div>
      </div>
      <button class="close-all" @click="emit('close')">
        关闭提醒中心
        <Icon name="close" :size="12" />
      </button>
    </template>

    <!-- CT-12：暂无消息时配睡着的猫 -->
    <div v-else class="bell-empty">
      <CatFace expr="sleep" :size="84" />
      <span>暂无消息</span>
    </div>
  </div>
</template>

<style scoped>
.bell-panel {
  display: flex;
  flex-direction: column;
  min-height: 0;
}

.head {
  margin: 0;
  padding: calc(6px * var(--scale)) calc(10px * var(--scale)) calc(2px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
  font-weight: 650;
}

.list {
  max-height: calc(300px * var(--scale));
  padding: 0 calc(6px * var(--scale));
  overflow-y: auto;
}

.msg {
  padding: calc(8px * var(--scale)) calc(4px * var(--scale));
  border-bottom: 1px solid color-mix(in srgb, var(--line) 65%, transparent);
}

.msg-title {
  margin: 0;
  overflow: hidden;
  color: var(--text-1);
  font-size: calc(12.5px * var(--scale));
  font-weight: 550;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.msg-time {
  margin: calc(2px * var(--scale)) 0 0;
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
}

.msg-actions {
  display: flex;
  align-items: center;
  gap: calc(4px * var(--scale));
  margin-top: calc(6px * var(--scale));
}

.msg-btn {
  height: calc(22px * var(--scale));
  padding: 0 calc(8px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(6px * var(--scale));
  color: var(--text-2);
  font-size: calc(10.5px * var(--scale));
}

.msg-btn:hover {
  background: var(--hover);
  color: var(--text-1);
}

.msg-btn.primary {
  background: var(--accent);
  border-color: var(--accent);
  color: var(--on-accent);
}

.msg-btn.primary:hover {
  background: color-mix(in srgb, var(--accent) 88%, #000000);
}

/* 就地展开（本次更新）：不再用下拉浮层，避免被消息面板的滚动区裁剪 */
.snooze-inline {
  display: flex;
  flex-wrap: wrap;
  gap: calc(4px * var(--scale));
  margin-top: calc(6px * var(--scale));
}

.snooze-item {
  flex: 1 1 calc(50% - 4px);
  min-height: calc(26px * var(--scale));
  padding: 0 calc(6px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(6px * var(--scale));
  color: var(--text-1);
  font-size: calc(11px * var(--scale));
  white-space: nowrap;
  text-align: center;
}

.snooze-item:hover {
  background: var(--hover);
}

.snooze-item:hover {
  background: var(--hover);
}

.close-all {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: calc(4px * var(--scale));
  height: calc(30px * var(--scale));
  margin-top: auto;
  border-top: 1px solid color-mix(in srgb, var(--line) 65%, transparent);
  color: var(--text-3);
  font-size: calc(11px * var(--scale));
}

.close-all:hover {
  color: var(--text-1);
}
</style>
