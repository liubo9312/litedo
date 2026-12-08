<script setup lang="ts">
// 逾期任务的“每天询问”弹窗（F-06）。打开待办面板时每天弹一次；
// 勾选的普通任务改到今天，没勾的明确保留（不再每天问，重新改期后恢复）；
// 可以顺便记住以后逾期怎么处理。关掉窗口只是暂不处理，当天不再问。
import { computed, onMounted, ref } from 'vue'
import { usePanelTeleport } from '../lib/panelTeleport'
import { api } from '../lib/api'
import { todayString } from '../lib/date'
import type { Todo } from '../types'
import { useSettings } from '../stores/settings'
import { useTodos } from '../stores/todos'
import { useUi } from '../stores/ui'

const emit = defineEmits<{ close: [] }>()
const { target: tpTarget } = usePanelTeleport()

const settings = useSettings()
const todos = useTodos()
const ui = useUi()

const items = ref<Todo[]>([])
const checked = ref<Set<string>>(new Set())
const remember = ref<'ask' | 'show' | 'hide'>('ask')
const busy = ref(false)

const count = computed(() => items.value.length)

onMounted(async () => {
  items.value = await api.todos.overdueAsk()
  checked.value = new Set(items.value.map((t) => t.id))
})

/** 记住以后的逾期处理方式（原版“以后逾期任务的处理方式”） */
const REMEMBER_OPTIONS = [
  { value: 'ask', label: '保持每天询问' },
  { value: 'show', label: '在今天列表显示' },
  { value: 'hide', label: '在今天列表不显示' },
] as const

function toggle(id: string) {
  const next = new Set(checked.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  checked.value = next
}

async function moveToToday() {
  busy.value = true
  try {
    const today = todayString()
    for (const todo of items.value) {
      if (checked.value.has(todo.id)) {
        // 勾选的改到今天；跨日的把结束日期也带上，免得时段被截断
        const patch: Record<string, unknown> = { dueDate: today }
        if (todo.dueEndDate) patch.dueEndDate = todo.dueEndDate
        await api.todos.update(todo.id, patch)
      } else {
        // 没勾的明确保留：不再每天问
        await api.todos.setOverdueKept(todo.id, true)
      }
    }
    if (remember.value !== 'ask') await settings.patch({ overdueMode: remember.value })
    if (checked.value.size) {
      ui.notify(`已把 ${checked.value.size} 条逾期待办改到今天`)
    }
    await todos.load()
    emit('close')
  } finally {
    busy.value = false
  }
}

/** 只关掉：当天不再问，什么也不改（原版“关闭窗口仅暂不处理”） */
async function dismiss() {
  await settings.patch({ overdueAskedOn: todayString() })
  emit('close')
}
</script>

<template>
  <!-- 挂进面板：只在面板范围内，不压页签栏（见 App.vue 的 #litedo-panel） -->
  <Teleport :to="tpTarget">
  <div class="dialog">
    <p class="dialog-title">逾期任务</p>
    <p class="dialog-text">下面是逾期还没完成的待办。勾选的改到今天，没勾的留在原日期，以后不再每天问。</p>

    <div v-if="count" class="tasks">
      <label v-for="todo in items" :key="todo.id" class="task">
        <input type="checkbox" :checked="checked.has(todo.id)" @change="toggle(todo.id)" />
        <span class="title">{{ todo.title }}</span>
        <span class="due">{{ Number(todo.dueDate!.slice(5, 7)) }}月{{ Number(todo.dueDate!.slice(8, 10)) }}日</span>
      </label>
    </div>
    <p v-else class="none">暂无逾期未完成待办。</p>

    <label v-if="count" class="remember">
      <span>以后逾期任务的处理方式</span>
      <select v-model="remember">
        <option v-for="option in REMEMBER_OPTIONS" :key="option.value" :value="option.value">{{ option.label }}</option>
      </select>
    </label>
    <p class="note">保留的任务仍可从原日期、日历和检索找到。</p>

    <div class="dialog-actions">
      <button class="dialog-btn" :disabled="busy" @click="dismiss">暂不处理</button>
      <button v-if="count" class="dialog-btn danger" :disabled="busy" @click="moveToToday">改到今天</button>
    </div>
  </div>
  </Teleport>
</template>

<style scoped>
.tasks {
  max-height: calc(220px * var(--scale));
  margin-top: calc(10px * var(--scale));
  overflow-y: auto;
}

.task {
  display: flex;
  align-items: center;
  gap: calc(8px * var(--scale));
  min-height: calc(30px * var(--scale));
  padding: 0 calc(4px * var(--scale));
  border-radius: calc(7px * var(--scale));
  cursor: pointer;
}

.task:hover {
  background: var(--hover);
}

.task input {
  flex: none;
  width: calc(14px * var(--scale));
  height: calc(14px * var(--scale));
  accent-color: var(--accent);
}

.task .title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: var(--text-1);
  font-size: calc(12.5px * var(--scale));
  text-overflow: ellipsis;
  white-space: nowrap;
}

.task .due {
  flex: none;
  color: var(--danger);
  font-size: calc(11px * var(--scale));
}

.none {
  margin: calc(10px * var(--scale)) 0 0;
  color: var(--text-3);
  font-size: calc(12px * var(--scale));
}

.remember {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: calc(10px * var(--scale));
  margin-top: calc(12px * var(--scale));
  color: var(--text-2);
  font-size: calc(11.5px * var(--scale));
}

.remember select {
  height: calc(26px * var(--scale));
  padding: 0 calc(6px * var(--scale));
  border: 1px solid var(--input-border);
  border-radius: var(--r-control);
  background: var(--surface-input);
  color: var(--text-1);
  font-size: calc(11.5px * var(--scale));
}

.note {
  margin: calc(6px * var(--scale)) 0 0;
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
  line-height: 1.5;
}

.dialog {
  position: absolute;
  left: 50%;
  top: 40%;
  z-index: 72;
  width: min(calc(360px * var(--scale)), calc(100% - 32px));
  padding: calc(14px * var(--scale)) calc(18px * var(--scale)) calc(12px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(11px * var(--scale));
  background: var(--surface-raised);
  box-shadow: 0 calc(20px * var(--scale)) calc(56px * var(--scale)) var(--shadow);
  transform: translate(-50%, -50%);
}

.dialog-title {
  margin: 0 0 calc(8px * var(--scale));
  color: var(--text-1);
  font-size: calc(13.5px * var(--scale));
  font-weight: 600;
}

.dialog-text {
  margin: 0;
  color: var(--text-2);
  font-size: calc(12.5px * var(--scale));
  line-height: 1.6;
}

.dialog-actions {
  display: flex;
  justify-content: flex-end;
  gap: calc(8px * var(--scale));
  margin-top: calc(14px * var(--scale));
}

.dialog-btn {
  height: calc(28px * var(--scale));
  padding: 0 calc(12px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-1);
  font-size: calc(12.5px * var(--scale));
}

.dialog-btn:hover {
  background: var(--hover);
}

.dialog-btn.danger {
  background: var(--accent);
  border-color: var(--accent);
  color: #ffffff;
}

.dialog-btn.danger:hover {
  background: color-mix(in srgb, var(--accent) 88%, #000000);
}

.dialog-btn:disabled {
  opacity: 0.55;
  cursor: default;
}
</style>
