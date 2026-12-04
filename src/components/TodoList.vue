<script setup lang="ts">
// 待办列表（TD-08）：未完成（置顶的排最前）和已完成两段，都可以折叠。
import { computed, ref } from 'vue'
import { api } from '../lib/api'
import type { Step, Todo } from '../types'
import { useSettings } from '../stores/settings'
import { useTodos } from '../stores/todos'
import { useUi } from '../stores/ui'
import CatFace from './CatFace.vue'
import Icon from './Icon.vue'
import TodoRow from './TodoRow.vue'

const todos = useTodos()
const settings = useSettings()
const ui = useUi()

const pendingOpen = ref(true)
const doneOpen = ref(true)

// TD-10：未完成（置顶的排最前，编号连续）和已完成分别从 1 开始编号
const open = computed(() => [...todos.pinned, ...todos.pending])
const numberedOpen = computed(() => open.value.map((todo, index) => ({ todo, number: String(index + 1) })))
const numberedDone = computed(() => todos.done.map((todo, index) => ({ todo, number: String(index + 1) })))

const empty = computed(() => todos.loaded && todos.items.length === 0)

// ON-04：各个视图没有待办时的说明（文字同原版）
const EMPTY_TITLE: Partial<Record<string, string>> = {
  today: '还没有待办',
  week: '本周暂无待办',
  month: '本月暂无待办',
  unscheduled: '没有待安排事项',
  list: '还没有待办',
}
const EMPTY_NOTE: Partial<Record<string, string>> = {
  today: '从上方写下一件要做的事',
  unscheduled: '暂时没想好日期的事情，可以先记在这里',
  list: '从上方写下一件要做的事',
}
const emptyTitle = computed(() => EMPTY_TITLE[todos.view] ?? '还没有待办')
const emptyNote = computed(() => EMPTY_NOTE[todos.view] ?? '')

// 拖动排序（F-05）：只在同一完成状态、置顶状态之间拖；每种排序方式还有各自的限制，
// 提示文字和原版一样。已完成按完成时间排，不参与拖动。
const dragId = ref<string | null>(null)
const dropId = ref<string | null>(null)

const byId = computed(() => new Map(todos.items.map((todo) => [todo.id, todo])))

function dragStart(event: DragEvent, todo: Todo) {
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
  const drag = dragId.value ? byId.value.get(dragId.value) : null
  if (!drag || todo.done || drag.pinned !== todo.pinned) return
  event.preventDefault()
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
  // 悬停在拖动的这条自己上（含它的子任务区）：允许悬停不显禁用，落下去=无操作
  if (drag.id === todo.id) return
  dropId.value = todo.id
}

async function drop(event: DragEvent, target: Todo) {
  event.preventDefault()
  const id = dragId.value
  const drag = id ? byId.value.get(id) : null
  dragId.value = null
  dropId.value = null
  if (!id || !drag || drag.id === target.id || drag.pinned !== target.pinned || target.done) return
  const mode = settings.current?.sortMode ?? 'added-desc'
  if (mode === 'added-asc' && !drag.pinned) return // 正排按添加时间，拖不了
  if (mode === 'priority' && drag.priority !== target.priority) {
    ui.notify('按优先级排序时，只能调整相同优先级的待办')
    return
  }
  if (mode === 'due' && (drag.dueDate !== target.dueDate || (drag.startTime ?? '') !== (target.startTime ?? ''))) {
    ui.notify('按安排时间排序时，只能调整时间相同的待办；调整日期请跨日期拖动')
    return
  }
  if (mode === 'deadline') {
    const key = (t: Todo) => `${t.dueDate ?? ''}|${t.endTime || t.startTime || ''}`
    if (key(drag) !== key(target)) {
      ui.notify('按截止时间排序时，只能调整截止时间相同的待办')
      return
    }
  }
  const pool = drag.pinned ? todos.pinned : todos.pending
  const ids = pool.filter((todo) => !todo.done).map((todo) => todo.id)
  const from = ids.indexOf(drag.id)
  const to = ids.indexOf(target.id)
  if (from < 0 || to < 0) return
  ids.splice(to, 0, ...ids.splice(from, 1))
  await ui.perform(() => todos.reorder(ids))
}

/** 未完成区的空白处也可落下（本次更新）：拖到未完成区末尾 */
function pendingDragOver(event: DragEvent) {
  if (!dragId.value) return
  event.preventDefault()
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
}

async function pendingDrop() {
  const id = dragId.value
  if (!id) return
  const drag = byId.value.get(id)
  if (!drag || drag.done) return
  dragId.value = null
  dropId.value = null
  const ids = todos.pending.filter((t) => !t.done).map((t) => t.id)
  if (!ids.includes(id)) return
  ids.splice(ids.indexOf(id), 1)
  ids.push(id)
  await ui.perform(() => todos.reorder(ids))
}

/** 子任务排序落库（本次更新） */
async function onStepsUpdate(parentId: string, steps: Step[]) {
  await ui.perform(async () => {
    await api.todos.update(parentId, { steps })
    await todos.load()
  })
}

/** 清除已完成（F-13）：把已完成的待办移到回收站，确认后执行，可从回收站恢复 */
async function clearDone() {
  const done = todos.done
  if (!done.length) return
  const ok = await ui.ask({
    title: '清除已完成',
    text: `将 ${done.length} 条已完成事项移到回收站，继续？`,
    confirmLabel: '清除',
    danger: true,
  })
  if (!ok) return
  await ui.perform(async () => {
    for (const todo of done) await todos.trash(todo)
  })
  ui.notify(`已将 ${done.length} 条已完成事项移到回收站，可在回收站恢复`)
}
</script>

<template>
  <main class="list">
    <template v-if="!empty">
      <section @dragover="pendingDragOver" @drop="pendingDrop">
        <header class="section">
          <button class="fold" :title="pendingOpen ? '收起未完成' : '展开未完成'" @click="pendingOpen = !pendingOpen">
            <Icon :name="pendingOpen ? 'chevron-down' : 'chevron-right'" :size="12" />
          </button>
          <span class="section-title">未完成</span>
          <span class="count">{{ open.length }}</span>
        </header>
        <template v-if="pendingOpen">
          <TodoRow
            v-for="row in numberedOpen"
            :key="row.todo.id"
            :todo="row.todo"
            :number="settings.numbering ? row.number : null"
            :drop-before="dropId === row.todo.id"
            :dragging="dragId === row.todo.id"
            @dragstart="dragStart($event, row.todo)"
            @dragover="dragOver($event, row.todo)"
            @drop="drop($event, row.todo)"
            @dragend="dragId = null; dropId = null"
          @steps-update="onStepsUpdate"
          />
        </template>
      </section>

      <section>
        <header class="section">
          <button class="fold" :title="doneOpen ? '收起已完成' : '展开已完成'" @click="doneOpen = !doneOpen">
            <Icon :name="doneOpen ? 'chevron-down' : 'chevron-right'" :size="12" />
          </button>
          <span class="section-title">已完成</span>
          <span class="count">{{ todos.done.length }}</span>
          <button
            v-if="todos.done.length"
            class="clear-done"
            title="将已完成的移到回收站"
            @click="clearDone"
          >
            清除已完成
          </button>
        </header>
        <template v-if="doneOpen">
          <TodoRow v-for="row in numberedDone" :key="row.todo.id" :todo="row.todo" :number="settings.numbering ? row.number : null" />
        </template>
      </section>
    </template>

    <!-- CT-09：没有待办时配疑惑的猫 -->
    <div v-else class="empty">
      <CatFace expr="puzzled" :size="104" />
      <p class="empty-title">{{ emptyTitle }}</p>
      <p v-if="emptyNote" class="empty-note">{{ emptyNote }}</p>
    </div>
  </main>
</template>

<style scoped>
.list {
  flex: 1;
  min-height: 0;
  padding: 6px 14px 12px;
  overflow-y: auto;
  overflow-x: hidden;
}

/* 分区标题（同原版）：整行高 34，内边距上 6 右 8 下 6；字 12 号次级色 */
.section {
  display: flex;
  align-items: center;
  gap: 4px;
  min-height: 34px;
  padding: 6px 8px 6px 0;
}

.fold {
  display: grid;
  place-items: center start;
  width: 12px;
  height: 22px;
  border-radius: 4px;
  color: var(--text-3);
}

.fold:hover {
  background: var(--hover);
}

.section-title {
  font-size: calc(12px * var(--scale));
  font-weight: 650;
  color: var(--text-2);
}

.count {
  display: inline-grid;
  place-items: center;
  min-width: 20px;
  height: 18px;
  padding: 0 6px;
  border-radius: 9px;
  background: var(--surface-muted);
  color: var(--text-3);
  font-size: calc(10px * var(--scale));
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}

.empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
  padding: 56px 24px 0;
  text-align: center;
}

.empty-title {
  margin: 10px 0 0;
  color: var(--text-2);
  font-size: calc(13px * var(--scale));
  font-weight: 600;
}

.empty-note {
  margin: 0;
  color: var(--text-3);
  font-size: calc(12px * var(--scale));
  line-height: 1.6;
  -webkit-user-select: text;
  user-select: text;
}
</style>
