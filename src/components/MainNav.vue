<script setup lang="ts">
// 主导航（TD-01）：今天、本周、本月、待安排、清单，右边是四象限。
// 清单下拉里可以固定到侧边（K-03）、编辑（K-01）、删除（K-07，要先确认）。
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { TodoList, TodoView } from '../types'
import { api } from '../lib/api'
import { useCollections } from '../stores/collections'
import { useTodos } from '../stores/todos'
import { useSettings } from '../stores/settings'
import { useUi } from '../stores/ui'
import Icon from './Icon.vue'
import ListEditDialog from './ListEditDialog.vue'
import Popover from './Popover.vue'

const todos = useTodos()
const settings = useSettings()

// 导航右键（D-08）：隐藏某个导航项；恢复默认导航
const ctxTab = ref<string | null>(null)
const ctxPos = ref({ x: 0, y: 0 })

const hiddenTabs = computed(() => new Set(settings.current?.navHidden ?? []))

function showCtx(tab: string, event: MouseEvent) {
  event.preventDefault()
  ctxTab.value = tab
  ctxPos.value = { x: event.clientX, y: event.clientY }
}

// 点在菜单外时收起右键菜单（不然会挡住后面的页签点击）
function onDocMousedown(event: MouseEvent) {
  if (!ctxTab.value) return
  const target = event.target as HTMLElement
  if (!target.closest('.nav-ctx')) ctxTab.value = null
}

onMounted(async () => {
  document.addEventListener('mousedown', onDocMousedown)
})
onUnmounted(() => document.removeEventListener('mousedown', onDocMousedown))

function hideTab(tab: string) {
  const hidden = new Set(settings.current?.navHidden ?? [])
  hidden.add(tab)
  if (todos.view === tab) todos.open('today')
  void ui.perform(() => settings.patch({ navHidden: [...hidden] }))
}

function restoreNav() {
  ctxTab.value = null
  void ui.perform(() => settings.patch({ navHidden: [] }))
}

function tabLabel(id: string): string {
  return (tabs.find((t) => t.id === id)?.label ?? id)
}

// 导航上的提示（D-07）：待安排的条数，监听待办变化刷新
const unscheduledCount = ref(0)
let unlisten: (() => void) | undefined
onMounted(async () => {
  const { listen } = await import('@tauri-apps/api/event')
  const refresh = async () => {
    try {
      const counts = await api.calendar.counts()
      unscheduledCount.value = counts.unscheduled
    } catch {
      /* 下轮再取 */
    }
  }
  await refresh()
  unlisten = await listen('todos-changed', () => void refresh())
})
onUnmounted(() => unlisten?.())
const collections = useCollections()
const ui = useUi()

const tabs: ReadonlyArray<{ id: TodoView; label: string }> = [
  { id: 'today', label: '今天' },
  { id: 'week', label: '本周' },
  { id: 'month', label: '本月' },
  { id: 'unscheduled', label: '待安排' },
]

const listOpen = ref(false)
const anchor = ref<DOMRect | null>(null)
/** 正在编辑的清单；null 表示新建，undefined 表示弹窗关着 */
const editing = ref<TodoList | null | undefined>(undefined)

const currentList = computed(() => collections.lists.find((list) => list.id === todos.listId) ?? null)

function toggleLists(event: MouseEvent) {
  if (listOpen.value) {
    listOpen.value = false
    return
  }
  anchor.value = (event.currentTarget as HTMLElement).getBoundingClientRect()
  listOpen.value = true
}

async function openList(list: TodoList) {
  await todos.open('list', list.id)
  listOpen.value = false
}

async function togglePinned(list: TodoList) {
  await ui.perform(() => collections.setListPinned(list.id, !list.pinned))
}

async function removeList(list: TodoList) {
  // K-07：先问一句，提示待办会保留并解除归属
  const count = await api.lists.todoCount(list.id)
  const ok = await ui.ask({
    title: `删除清单“${list.name}”？`,
    text: count > 0 ? `其中 ${count} 条待办将保留并解除清单归属。不删待办、子任务和标签。` : '这个清单是空的，删除后不可恢复。',
    confirmLabel: '删除',
    danger: true,
  })
  if (!ok) return
  if (!(await ui.perform(() => collections.removeList(list.id)))) return
  ui.notify(`已删除清单“${list.name}”，里面的待办改为不属于任何清单`)
  if (todos.listId === list.id) await todos.open('today')
  listOpen.value = false
}

function openCreate() {
  editing.value = null
}

function openEdit(list: TodoList) {
  editing.value = list
}

/** 新建成功：建好就直接进入这个清单，面板收起，不挡着输入框 */
async function onCreated(name: string) {
  listOpen.value = false
  editing.value = undefined
  const created = collections.lists.find((list) => list.name === name)
  if (created) await todos.open('list', created.id)
}

function closeDialog() {
  editing.value = undefined
}
</script>

<template>
  <nav class="nav">
    <button
      v-for="tab in tabs"
      v-show="!hiddenTabs.has(tab.id)"
      :key="tab.id"
      class="tab"
      :class="{ active: todos.view === tab.id }"
      @click="todos.open(tab.id)"
      @contextmenu="showCtx(tab.id, $event)"
    >
      {{ tab.label }}
      <span v-if="tab.id === 'unscheduled' && unscheduledCount" class="nav-badge">{{ unscheduledCount }}</span>
    </button>

    <button class="tab" :class="{ active: todos.view === 'list' }" title="按清单查看" @click="toggleLists">
      {{ currentList ? currentList.name : '清单' }}
      <Icon name="chevron-down" :size="14" />
    </button>

    <span class="spacer" />

    <button class="quadrant" :class="{ active: todos.view === 'quadrant' }" title="打开四象限" @click="todos.open('quadrant')">
      <Icon name="grid" :size="13" />
      四象限
    </button>

    <div
      v-if="ctxTab"
      class="nav-ctx"
      :style="{ left: ctxPos.x + 'px', top: ctxPos.y + 'px' }"
      tabindex="-1"
      @blur="ctxTab = null"
    >
      <button class="nav-ctx-item" @click="hideTab(ctxTab); ctxTab = null">隐藏「{{ tabLabel(ctxTab) }}」</button>
      <button v-if="hiddenTabs.size" class="nav-ctx-item" @click="restoreNav">恢复默认导航</button>
    </div>

    <Popover v-if="listOpen && anchor" :anchor="anchor" align="left" :width="216" @close="listOpen = false">
      <template v-if="collections.lists.length">
        <div
          v-for="list in collections.lists"
          :key="list.id"
          class="menu-item"
          :class="{ picked: list.id === todos.listId }"
          role="button"
          @click="openList(list)"
        >
          <span v-if="list.color" class="dot" :style="{ background: list.color }" />
          <span class="name">{{ list.name }}</span>
          <span
            v-if="list.id === todos.listId && todos.items.length"
            class="count"
          >{{ todos.items.length }}</span>
          <!-- 固定按钮在编辑按钮左边（K-03） -->
          <span
            class="op pin"
            :class="{ on: list.pinned }"
            :title="list.pinned ? '取消固定到侧边' : '固定到侧边'"
            @click.stop="togglePinned(list)"
          >
            <Icon name="pin" :size="13" />
          </span>
          <span class="op" title="编辑清单" @click.stop="openEdit(list)">
            <Icon name="edit" :size="13" />
          </span>
          <span class="op remove" title="删除清单" @click.stop="removeList(list)">
            <Icon name="close" :size="13" />
          </span>
        </div>
        <div class="menu-sep" />
      </template>
      <div v-else class="hint">还没有清单</div>
      <button class="create" @click="openCreate">
        <Icon name="plus" :size="14" />
        新建清单
      </button>
    </Popover>

    <ListEditDialog v-if="editing !== undefined" :list="editing" @close="closeDialog" @created="onCreated" />
  </nav>
</template>

<style scoped>
.nav {
  position: relative;
  display: flex;
  flex: none;
  align-items: center;
  gap: 2px;
  margin-top: calc(12px * var(--scale));
  padding: 0 var(--pad-x);
}

.tab {
  display: flex;
  align-items: center;
  gap: 2px;
  padding: calc(6px * var(--scale)) calc(12px * var(--scale));
  border-radius: 999px;
  color: var(--fc-nav);
  font-size: var(--fs);
  font-weight: 550;
  white-space: nowrap;
  transition: background-color 0.12s ease;
}

.tab:hover {
  background: var(--hover);
}

.tab.active {
  background: color-mix(in srgb, var(--accent) 16%, var(--surface-panel));
  color: var(--accent-strong);
  font-weight: 700;
}

.spacer {
  flex: 1;
  min-width: 0;
}

.quadrant {
  display: flex;
  align-items: center;
  gap: calc(4px * var(--scale));
  height: calc(29px * var(--scale));
  padding: 0 calc(11px * var(--scale));
  border: 1px solid var(--tint-34);
  border-radius: 999px;
  color: var(--accent-strong);
  font-size: calc(11px * var(--scale));
  font-weight: 500;
  line-height: 1;
  white-space: nowrap;
}

.quadrant:not(:disabled):hover {
  background: var(--tint-10);
}

.quadrant.active {
  background: color-mix(in srgb, var(--accent) 16%, var(--surface-panel));
  color: var(--accent-strong);
  font-weight: 700;
}

.menu-item {
  cursor: pointer;
}

.menu-item .name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.menu-item.picked {
  background: var(--tint-16);
  color: var(--accent-strong);
}

.dot {
  flex: none;
  width: calc(8px * var(--scale));
  height: calc(8px * var(--scale));
  border-radius: 50%;
}

.nav-badge {
  flex: none;
  min-width: 16px;
  height: 15px;
  padding: 0 4px;
  border-radius: 999px;
  background: var(--accent);
  color: var(--on-accent);
  font-size: 10px;
  font-weight: 600;
  line-height: 15px;
  text-align: center;
}

.count {
  flex: none;
  color: var(--text-3);
  font-size: calc(11px * var(--scale));
}

/* 固定、编辑、删除三个小按钮，悬浮时才显出来（同原版的小操作键） */
.op {
  display: grid;
  place-items: center;
  flex: none;
  width: 20px;
  height: 20px;
  margin-left: 2px;
  border-radius: 5px;
  color: var(--text-3);
  visibility: hidden;
}

.menu-item:hover .op,
.menu-item.picked .op {
  visibility: visible;
}

.op:hover {
  background: var(--hover);
  color: var(--text-1);
}

.op.pin.on {
  color: var(--accent-strong);
  visibility: visible;
}

.op.remove:hover {
  background: var(--danger-tint);
  color: var(--danger);
}

.hint {
  padding: 6px 10px;
  color: var(--text-3);
  white-space: normal;
}

.create {
  display: flex;
  align-items: center;
  gap: calc(6px * var(--scale));
  width: calc(100% - 4px);
  height: calc(30px * var(--scale));
  margin: 2px;
  padding: 0 calc(8px * var(--scale));
  border-radius: calc(7px * var(--scale));
  color: var(--accent-strong);
  font-size: var(--fs);
}

.create:hover {
  background: var(--tint-10);
}

.nav-ctx {
  position: fixed;
  z-index: 70;
  min-width: 150px;
  padding: 4px;
  border: 1px solid var(--line);
  border-radius: calc(8px * var(--scale));
  background: var(--raised);
  box-shadow: 0 10px 24px var(--shadow);
}

.nav-ctx-item {
  display: block;
  width: 100%;
  padding: calc(6px * var(--scale)) calc(10px * var(--scale));
  border-radius: calc(6px * var(--scale));
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
  text-align: left;
}

.nav-ctx-item:hover {
  background: var(--hover);
}

/* 子任务日期输入（H-03） */
.step-date {
  height: 24px;
  padding: 0 6px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(6px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 11px;
}
</style>