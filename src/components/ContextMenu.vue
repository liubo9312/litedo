<script setup lang="ts">
// 待办的右键菜单（TD-17、H-01 到 H-03）：换页结构同原版（点带箭头的项换成下一页，
// 页首“返回上一级”）。删除走确认对话框（原版：确认后移到回收站，无撤销）。
import { computed, nextTick, ref, watch } from 'vue'
import { addDays, todayString } from '../lib/date'
import { api } from '../lib/api'
import type { Priority, Tag } from '../types'
import { useCollections } from '../stores/collections'
import { useTodos } from '../stores/todos'
import { useUi } from '../stores/ui'
import DateTimePickDialog from './DateTimePickDialog.vue'
import Icon from './Icon.vue'

const ui = useUi()
const todos = useTodos()
const collections = useCollections()

const menuEl = ref<HTMLElement | null>(null)
const left = ref(0)
const top = ref(0)

/** 当前所在页：root 根页；其余为换页后的子页 */
const page = ref<'root' | 'priority' | 'list' | 'tags' | 'completedAt' | 'stepDue'>('root')
/** 删除确认（原版：确认后移到回收站；子任务为永久删除） */
const confirming = ref<'todo' | 'step' | null>(null)
const tagQuery = ref('')
const customDate = ref(todayString())
const stepDueDate = ref(todayString())
// 原版风格日期弹窗（'' 关闭 / 'due' 安排日期 / 'done' 完成时间）
const dateDlg = ref<'' | 'due' | 'done'>('')
const tags = ref<Tag[]>([])

const todo = computed(() => ui.menu?.todo ?? null)
const rootId = computed(() => ui.menu?.rootId ?? null)
const isStep = computed(() => rootId.value !== null)

/** 这行待办的所有标签 id */
const tagIds = computed(() => new Set(todo.value?.tags.map((t) => t.id) ?? []))
/** 过滤后的可选标签（排除已挂的） */
const availableTags = computed(() =>
  tags.value.filter((t) => !tagIds.value.has(t.id) && (!tagQuery.value || t.name.includes(tagQuery.value))),
)

const currentList = computed(() => collections.lists.find((l) => l.id === todo.value?.listId) ?? null)

const priorityLabel = (value: Priority) =>
  ({
    0: '无优先级 · 按列表顺序',
    1: '高优先级 · 优先处理',
    2: '中优先级 · 适时处理',
    3: '低优先级 · 有空处理',
  })[value] ?? ''

const backLabel = computed(
  () => ({ root: '', priority: '优先级', list: '所属清单', tags: '标签', completedAt: '修改完成时间', stepDue: '安排日期' })[page.value] ?? '',
)

async function place() {
  const anchor = ui.menu
  if (!anchor) return
  left.value = anchor.x
  top.value = anchor.y
  await nextTick()
  const node = menuEl.value
  if (!node) return
  // 左边界以面板为准：菜单是面板内容的右键菜单，不压到页签栏上
  const panel = document.querySelector('.panel')
  const minX = panel ? panel.getBoundingClientRect().left + 4 : 4
  left.value = Math.max(minX, Math.min(anchor.x, window.innerWidth - node.offsetWidth - 4))
  top.value = Math.max(4, Math.min(anchor.y, window.innerHeight - node.offsetHeight - 4))
}

watch([() => ui.menu, page], () => {
  if (!ui.menu) {
    page.value = 'root'
    confirming.value = null
    tagQuery.value = ''
    return
  }
  if (page.value === 'tags') loadTags()
  place()
})

function close() {
  ui.closeMenu()
  confirming.value = null
}

async function loadTags() {
  try {
    tags.value = await api.tags.list()
  } catch {
    tags.value = []
  }
}

function run(action: () => Promise<unknown>, toast?: string) {
  ui.perform(async () => {
    await action()
    if (toast) ui.notify(toast)
  })
  ui.closeMenu()
  confirming.value = null
}

/** 设为今天：子任务改自己的日期（后端支持），父待办走通用的日期补丁 */
function onDuePickConfirm(payload: { date: string | null }) {
  applyStepDue(payload.date)
}

function onDonePickConfirm(payload: { date: string | null }) {
  if (payload.date) customDate.value = payload.date
  dateDlg.value = ''
}

/** 安排日期（H-03）：子任务改自己的 dueDate，普通待办走通用补丁 */
function applyStepDue(day: string | null) {
  const t = todo.value
  if (!t) return
  const rid = rootId.value
  if (isStep.value && rid) run(() => todos.setStepDueDate(rid, t.id, day), day ? `已安排到 ${day}` : '已移到待安排')
  else run(() => todos.update(t, { dueDate: day }), day ? `已安排到 ${day}` : '已移到待安排')
  close()
}

function setToday() {
  const t = todo.value
  if (!t) return
  if (isStep.value && rootId.value) run(() => todos.setStepToday(rootId.value, t.id), '已设为今天')
  else run(() => todos.update(t, { dueDate: todayString() }), '已设为今天')
}

function openPage(next: 'priority' | 'list' | 'tags' | 'completedAt' | 'stepDue') {
  if (next === 'stepDue') stepDueDate.value = todayString()
  if (next === 'completedAt') customDate.value = todayString()
  page.value = next
}

/** 当前是否显示进度胶囊：强制关闭=否；强制开启或（自动且设过进度/有子任务）=是 */
const showsProgress = computed(() => {
  const t = todo.value
  if (!t) return false
  if (t.progressState === 0) return false
  if (t.progressState === 1) return true
  return t.progress !== null || t.steps.length > 0
})

/** 开启/关闭进度（本次更新）：显示状态强制开/关；子任务改父待办的 steps_json */
async function toggleProgress() {
  const t = todo.value
  if (!t) return
  const show = t.progressState === 0
  close()
  if (!rootId.value) {
    await run(() => todos.update(t, { progressState: show ? 1 : 0 }), show ? '已开启进度显示' : '已关闭进度显示')
    return
  }
  await run(async () => {
    const all = await (await import('../lib/api')).api.todos.list('all')
    const parent = all.find((x) => x.id === rootId.value)
    if (!parent) return
    const steps = parent.steps.map((s) => (s.id === t.id ? { ...s, progressState: show ? 1 : 0 } : s))
    await (await import('../lib/api')).api.todos.update(rootId.value, { steps })
  }, show ? '已开启进度显示' : '已关闭进度显示')
}

/** 编辑详情（G-01）：打开编辑待办弹窗 */
function openEditDetail() {
  const t = todo.value
  if (!t) return
  close()
  ui.openEditor(t, rootId.value ?? undefined)
}

/** 定位（H-10）：切到这条待办所在的清单或今天视图，然后把行滚到中间 */
async function locate() {
  const t = todo.value
  if (!t) return
  close()
  if (t.listId && todos.view !== 'list') await todos.open('list', t.listId)
  else if (todos.view === 'trash' || todos.view === 'list') await todos.open('today')
  await nextTick()
  const row = document.querySelector(`.row[data-id="${t.id}"]`)
  if (row) {
    row.scrollIntoView({ block: 'center' })
    row.animate([{ backgroundColor: 'var(--tint-26)' }, { backgroundColor: 'transparent' }], { duration: 900 })
  }
}

/** 创建副本（H-09） */
async function duplicate() {
  const t = todo.value
  if (!t) return
  run(() => todos.duplicate(t), '已创建副本')
}

/** 修改完成时间（H-07） */
async function saveCompletedAt() {
  const t = todo.value
  if (!t) return
  run(() => todos.setCompletedAt(t, customDate.value))
}

/** 所属清单（K-08）：选中即归入，再点一次解除 */
async function pickList(listId: string | null) {
  const t = todo.value
  if (!t) return
  const next = t.listId === listId ? null : listId
  run(() => todos.update(t, { listId: next }))
}

/** 标签（TD-23）：点一下挂上/摘下 */
async function toggleTag(tag: Tag) {
  const t = todo.value
  if (!t) return
  const attached = tagIds.value.has(tag.id)
  const next = attached ? t.tags.filter((x) => x.id !== tag.id).map((x) => x.id) : [...t.tags.map((x) => x.id), tag.id]
  run(() => todos.update(t, { tagIds: next }))
}

/** 新建标签并挂到这条待办上 */
async function createTag() {
  const name = tagQuery.value.trim()
  if (!name || !todo.value) return
  run(async () => {
    const tag = await api.tags.create(name)
    const next = [...todo.value!.tags.map((x) => x.id), tag.id]
    await todos.update(todo.value!, { tagIds: next })
    tagQuery.value = ''
    await loadTags()
  })
}

/** 删除：父待办先确认（回收站），子任务永久删除 */
function askDelete() {
  confirming.value = isStep.value ? 'step' : 'todo'
}

async function confirmDelete() {
  const mode = confirming.value
  const t = todo.value
  const root = rootId.value
  confirming.value = null
  ui.closeMenu()
  if (!t) return
  if (mode === 'step' && root) {
    await ui.perform(() => todos.removeStep(root, t.id))
  } else {
    await ui.perform(() => todos.remove(t))
  }
}

const stepCount = computed(() => todo.value?.steps.length ?? 0)
</script>

<template>
  <!-- 删除确认（原版：确认后移到回收站，可在回收站恢复；子任务为永久删除） -->
  <template v-if="confirming">
    <div class="backdrop" @mousedown="confirming = null" />
    <div class="dialog" role="alertdialog">
      <p class="dialog-title">{{ confirming === 'step' ? '删除子任务？' : '删除待办？' }}</p>
      <p class="dialog-text">
        <template v-if="confirming === 'step'">
          「{{ todo?.title }}」及其下级任务将被删除，此操作无法撤销。
        </template>
        <template v-else-if="stepCount">
          「{{ todo?.title }}」及其 {{ stepCount }} 个子任务将移到回收站，可在回收站恢复。
        </template>
        <template v-else>「{{ todo?.title }}」将移到回收站，可在回收站恢复。</template>
      </p>
      <div class="dialog-actions">
        <button class="dialog-btn" @click="confirming = null">取消</button>
        <button class="dialog-btn danger" @click="confirmDelete">删除</button>
      </div>
    </div>
  </template>

  <template v-else-if="ui.menu">
    <div class="backdrop" @mousedown="close" @contextmenu.prevent="close" />
    <div ref="menuEl" class="menu" :style="{ left: `${left}px`, top: `${top}px` }" role="menu" @contextmenu.stop.prevent>
      <!-- 换页后的页首：返回上一级（同原版） -->
      <button v-if="page !== 'root'" class="menu-back" @click="page = 'root'">
        <Icon name="chevron-left" :size="14" />返回上一级，{{ backLabel }}
      </button>

      <!-- 根页 -->
      <template v-if="page === 'root'">
        <button class="menu-item" role="menuitem" @click="run(() => (isStep ? todos.setStepDone(rootId!, todo!.id, !todo!.done) : todos.setDone(todo!, !todo!.done)))">
          <span class="menu-icon"><Icon :name="todo?.done ? 'restore' : 'check'" /></span>
          {{ todo?.done ? '恢复为未完成' : '标为已完成' }}
        </button>
        <button class="menu-item" role="menuitem" @click="setToday">
          设为今天
        </button>
        <button v-if="!isStep && todo?.dueDate" class="menu-item" role="menuitem" @click="run(() => todos.update(todo!, { dueDate: null }), '已移到待安排')">
          移到待安排
        </button>
        <button v-if="todo?.done" class="menu-item has-arrow" role="menuitem" @click="openPage('completedAt')">
          修改完成时间
          <span class="menu-arrow"><Icon name="chevron-right" :size="13" /></span>
        </button>
        <button v-if="isStep && todo?.dueDate" class="menu-item" role="menuitem" @click="applyStepDue(null)">移到待安排</button>
        <button class="menu-item has-arrow" role="menuitem" @click="openPage('stepDue')">
          安排日期
          <span class="menu-arrow"><Icon name="chevron-right" :size="13" /></span>
        </button>
        <button class="menu-item" role="menuitem" @click="openEditDetail">编辑详情</button>
        <button class="menu-item" role="menuitem" @click="toggleProgress">{{ showsProgress ? '关闭进度' : '开启进度' }}</button>
        <button class="menu-item" role="menuitem" disabled title="后续版本提供">设置提醒</button>
        <button v-if="!isStep" class="menu-item" role="menuitem" disabled title="后续版本提供">重复</button>
        <button v-if="!isStep" class="menu-item has-arrow" role="menuitem" @click="openPage('priority')">
          优先级
          <span class="menu-arrow"><Icon name="chevron-right" :size="13" /></span>
        </button>
        <button v-if="!isStep" class="menu-item has-arrow" role="menuitem" @click="openPage('list')">
          所属清单
          <span class="menu-arrow"><Icon name="chevron-right" :size="13" /></span>
        </button>
        <button v-if="!isStep" class="menu-item has-arrow" role="menuitem" @click="openPage('tags')">
          标签
          <span class="menu-arrow"><Icon name="chevron-right" :size="13" /></span>
        </button>
        <button v-if="!isStep" class="menu-item" role="menuitem" @click="duplicate">创建副本</button>
        <button v-if="!isStep" class="menu-item" role="menuitem" @click="locate">定位</button>
        <button v-if="!isStep" class="menu-item" role="menuitem" @click="run(() => todos.setPinned(todo!, !todo!.pinned))">
          {{ todo?.pinned ? '取消置顶' : '置顶' }}
        </button>
        <div class="menu-sep" />
        <button class="menu-item danger" role="menuitem" @click="askDelete">删除</button>
      </template>

      <!-- 安排日期（H-03，普通待办与子任务通用） -->
      <template v-if="page === 'stepDue'">
        <p class="menu-group">安排日期</p>
        <button class="menu-item" role="menuitem" @click="applyStepDue(todayString())">今天</button>
        <button class="menu-item" role="menuitem" @click="applyStepDue(addDays(todayString(), 1))">明天</button>
        <button class="menu-item" role="menuitem" @click="applyStepDue(addDays(todayString(), 2))">后天</button>
        <button class="menu-item" role="menuitem" @click="applyStepDue(null)">移到待安排</button>
        <button class="menu-item" role="menuitem" @click="dateDlg = 'due'">选择日期…</button>
      </template>

      <!-- 优先级 -->
      <template v-else-if="page === 'priority'">
        <button
          v-for="(item, index) in [1, 2, 3, 0]"
          :key="item"
          class="menu-item"
          :class="{ picked: todo?.priority === item }"
          role="menuitem"
          @click="run(() => todos.setPriority(todo!, item as Priority))"
        >
          <span class="menu-icon"><span v-if="index < 3" class="dot" :class="['', 'high', 'medium', 'low'][item]" /></span>
          {{ priorityLabel(item as Priority) }}
        </button>
      </template>

      <!-- 所属清单 -->
      <template v-else-if="page === 'list'">
        <button class="menu-item" :class="{ picked: !todo?.listId }" role="menuitem" @click="pickList(null)">
          <span class="menu-icon"><Icon v-if="!todo?.listId" name="check" /></span>
          无清单
        </button>
        <button
          v-for="list in collections.lists"
          :key="list.id"
          class="menu-item"
          :class="{ picked: todo?.listId === list.id }"
          role="menuitem"
          @click="pickList(list.id)"
        >
          <span class="menu-icon"><Icon v-if="todo?.listId === list.id" name="check" /></span>
          <span class="item-label">{{ list.name }}</span>
        </button>
        <p v-if="!collections.lists.length" class="menu-hint">还没有清单，可从主面板的清单入口新建</p>
      </template>

      <!-- 标签 -->
      <template v-else-if="page === 'tags'">
        <button
          v-for="tag in todo?.tags ?? []"
          :key="tag.id"
          class="menu-item picked"
          role="menuitem"
          :title="'移除标签：' + tag.name"
          @click="toggleTag(tag)"
        >
          <span class="menu-icon"><Icon name="check" /></span>
          <span class="chip" :style="{ color: tag.color, borderColor: tag.color }">{{ tag.name }}</span>
          <span class="menu-hint">点击移除</span>
        </button>
        <div v-if="availableTags.length" class="menu-sep" />
        <button v-for="tag in availableTags" :key="'add-' + tag.id" class="menu-item" role="menuitem" @click="toggleTag(tag)">
          <span class="menu-icon"><Icon name="plus" /></span>
          <span class="chip" :style="{ color: tag.color, borderColor: tag.color }">{{ tag.name }}</span>
        </button>
        <form class="tag-new" @submit.prevent="createTag">
          <input v-model="tagQuery" class="tag-input" placeholder="搜索或新建标签" maxlength="20" />
          <button v-if="tagQuery.trim()" class="tag-add" type="submit" title="新建并挂上">
            <Icon name="plus" :size="14" />
          </button>
        </form>
        <p v-if="!tags.length && !todo?.tags.length" class="menu-hint">还没有标签，在下方输入名称新建</p>
      </template>

      <!-- 修改完成时间 -->
      <template v-else-if="page === 'completedAt'">
        <button class="menu-item" :class="{ picked: customDate === todayString() }" role="menuitem" @click="customDate = todayString()">
          今天
        </button>
        <button
          class="menu-item"
          :class="{ picked: customDate === addDays(todayString(), -1) }"
          role="menuitem"
          @click="customDate = addDays(todayString(), -1)"
        >
          昨天
        </button>
        <label v-if="customDate && customDate !== todayString() && customDate !== addDays(todayString(), -1)" class="menu-hint">已选：{{ customDate }}</label>
        <button class="menu-item" role="menuitem" @click="dateDlg = 'done'">选择日期…</button>
        <button class="menu-item primary" role="menuitem" @click="saveCompletedAt">保存</button>
        <p class="menu-hint">只修正完成记录，不影响安排日期</p>
      </template>
    </div>
  </template>

  <!-- 原版风格日期弹窗（本次更新） -->
  <DateTimePickDialog
    v-if="dateDlg === 'due'"
    mode="date"
    title="安排日期"
    :initial-date="stepDueDate"
    @confirm="onDuePickConfirm"
    @close="dateDlg = ''"
  />
  <DateTimePickDialog
    v-if="dateDlg === 'done'"
    mode="date"
    title="修改完成时间"
    :initial-date="customDate"
    @confirm="onDonePickConfirm"
    @close="dateDlg = ''"
  />
</template>

<style scoped>
.backdrop {
  position: fixed;
  inset: 0;
  z-index: 70;
}

.menu {
  position: fixed;
  z-index: 71;
  width: calc(190px * var(--scale));
  max-height: calc(100vh - 16px);
  padding: calc(5px * var(--scale));
  overflow: hidden auto;
  overscroll-behavior: contain;
  border: 1px solid var(--line);
  border-radius: calc(11px * var(--scale));
  background: var(--surface-raised);
  box-shadow: 0 calc(12px * var(--scale)) calc(30px * var(--scale)) var(--shadow);
}

/* 换页后的页首（同原版）：钉在顶部，带下分隔线 */
.menu-back {
  position: sticky;
  top: calc(-5px * var(--scale));
  display: flex;
  align-items: center;
  gap: calc(7px * var(--scale));
  margin: calc(-2px * var(--scale)) calc(-1px * var(--scale)) calc(4px * var(--scale));
  padding: calc(6px * var(--scale)) calc(8px * var(--scale));
  border-bottom: 1px solid var(--line);
  border-radius: calc(7px * var(--scale)) calc(7px * var(--scale)) 0 0;
  background: var(--surface-raised);
  color: var(--text-2);
  font-size: calc(12px * var(--scale));
  text-align: left;
}

.menu-back:hover {
  color: var(--text-1);
}

.menu-item {
  position: relative;
  justify-content: flex-start;
}

.menu-item.disabled,
.menu-item:disabled {
  color: var(--text-3);
  cursor: default;
  opacity: 0.55;
}

.menu-item.danger {
  color: var(--danger);
}

.menu-item.danger:hover {
  background: var(--danger-tint);
  color: var(--danger);
}

.menu-item.primary {
  color: var(--accent-strong);
  font-weight: 600;
}

/* 图标列（同原版：定宽居中，淡色） */
.menu-icon {
  display: grid;
  place-items: center;
  width: calc(18px * var(--scale));
  flex: none;
  color: var(--text-3);
}

.menu-arrow {
  margin-left: auto;
  display: grid;
  place-items: center;
  color: var(--text-3);
}

.item-label {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.menu-hint {
  padding: calc(5px * var(--scale)) calc(8px * var(--scale));
  color: var(--text-3);
  font-size: calc(11px * var(--scale));
  white-space: normal;
}

.picked {
  background: var(--tint-16);
  color: var(--accent-strong);
}

.picked .menu-icon {
  color: var(--accent-strong);
}

.dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
}

.dot.high {
  background: var(--danger);
}

.dot.medium {
  background: var(--warn);
}

.dot.low {
  background: var(--ok);
}

.chip {
  max-width: calc(88px * var(--scale));
  padding: 1px calc(6px * var(--scale));
  border: 1px solid;
  border-radius: 999px;
  font-size: calc(10.5px * var(--scale));
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.tag-new {
  display: flex;
  align-items: center;
  gap: calc(4px * var(--scale));
  margin-top: calc(4px * var(--scale));
  padding: 0 2px 0 calc(8px * var(--scale));
  border: 1px solid var(--input-border);
  border-radius: var(--r-control);
  background: var(--surface-input);
}

.tag-new:focus-within {
  border-color: color-mix(in srgb, var(--accent) 55%, transparent);
}

.tag-input {
  flex: 1;
  min-width: 0;
  height: 26px;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
}

.tag-input::placeholder {
  color: var(--composer-placeholder);
}

.tag-add {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  border-radius: calc(6px * var(--scale));
  color: var(--accent-strong);
}

.menu-field {
  display: flex;
  align-items: center;
  gap: calc(6px * var(--scale));
  padding: calc(6px * var(--scale)) calc(10px * var(--scale));
  color: var(--text-2);
  font-size: calc(12px * var(--scale));
}

.date-input {
  flex: 1;
  min-width: 0;
  padding: 2px calc(6px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(6px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font: inherit;
}

/* 删除确认（居中的小对话框，同原版文案） */
.dialog {
  position: fixed;
  left: 50%;
  top: 40%;
  z-index: 72;
  width: min(calc(340px * var(--scale)), calc(100vw - 32px));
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
  overflow-wrap: anywhere;
  -webkit-user-select: text;
  user-select: text;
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
  background: var(--danger);
  border-color: var(--danger);
  color: #ffffff;
}

.dialog-btn.danger:hover {
  background: color-mix(in srgb, var(--danger) 88%, #000000);
}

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