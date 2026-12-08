<script setup lang="ts">
import { titleToPlain } from '../lib/titleFormat'
// 四象限视图（D-09 / P 组）：主面板里的一个视图，盖住导航和输入框；“列表”按钮回到列表。
// 默认按优先级直接映射（P-04）：高→重要且紧急，中→重要不紧急，低→紧急不重要，无→不重要不紧急。
// 高级模式按「重要性 + 紧急性」组合判定。设置存在 settings.quadrant，保存后立即生效。
// 默认显示全部未完成 + 今天实际完成的（P-02、P-08：范围独立，不跟随主面板的视图）。
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { api } from '../lib/api'
import { addDays, todayString } from '../lib/date'
import type { Priority, QuadrantDoneRange, QuadrantSettings, QuadrantShow, Settings, Todo } from '../types'
import { useCollections } from '../stores/collections'
import { useSettings } from '../stores/settings'
import { useTodos } from '../stores/todos'
import { useUi } from '../stores/ui'
import Icon from './Icon.vue'

const settings = useSettings()
const collections = useCollections()
const todos = useTodos()
const ui = useUi()

const todosAll = ref<Todo[]>([])
const openSteps = ref<Set<string>>(new Set())
const settingsOpen = ref(false)
const draft = ref<QuadrantSettings | null>(null)
const dragId = ref<string | null>(null)
const dropQuadrant = ref<number | null>(null)
const unlisteners: UnlistenFn[] = []

const TODAY = todayString()

interface Quadrant {
  name: string
  icon: string
  /** 默认模式的优先级；高级模式下当作“新增待办”用的候选优先级 */
  priority: Priority
  accent: string
}

const QUADRANTS: ReadonlyArray<Quadrant> = [
  { name: '重要且紧急', icon: 'flame', priority: 1, accent: '#e8734a' },
  { name: '重要不紧急', icon: 'calendar', priority: 2, accent: '#c99a3a' },
  { name: '紧急不重要', icon: 'bolt', priority: 3, accent: '#4a7fb5' },
  { name: '不重要不紧急', icon: 'zzz', priority: 0, accent: '#5b8c5a' },
]

const PRIORITY_LABEL: Record<number, string> = { 1: '高优先级', 2: '中优先级', 3: '低优先级', 0: '无优先级' }

const config = computed(() => settings.current?.quadrant ?? null)

onMounted(async () => {
  await Promise.all([settings.load(), collections.load()])
  await load()
  unlisteners.push(await listen('todos-changed', load))
})

onUnmounted(() => unlisteners.forEach((unlisten) => unlisten()))

async function load() {
  todosAll.value = await api.todos.list('all')
}

// ---------- 筛选（P-03，做清单/优先级/显示内容/已完成范围；日期自选范围后续版本） ----------

function inDoneRange(todo: Todo): boolean {
  if (!todo.completedAt) return false
  const day = todo.completedAt.slice(0, 10)
  const range = config.value?.doneRange ?? 'today'
  if (range === 'all') return true
  if (range === 'today') return day === TODAY
  const start = weekStart(TODAY)
  if (range === 'week') return start <= day && day <= weekEnd()
  return monthStart() <= day && day <= monthEnd()
}

function weekStart(day: string): string {
  return addDays(day, -weekIndex(day))
}

function weekEnd(): string {
  return addDays(TODAY, 6 - weekIndex(TODAY))
}

function weekIndex(day: string): number {
  const d = new Date(Number(day.slice(0, 4)), Number(day.slice(5, 7)) - 1, Number(day.slice(8, 10)))
  return (d.getDay() + 6) % 7
}

function monthStart(): string {
  return TODAY.slice(0, 8) + '01'
}

function monthEnd(): string {
  const d = new Date(Number(TODAY.slice(0, 4)), Number(TODAY.slice(5, 7)), 0)
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
}

function inScope(todo: Todo): boolean {
  const cfg = config.value
  if (cfg?.listFilter && todo.listId !== cfg.listFilter) return false
  if (cfg?.priorityFilter !== null && cfg?.priorityFilter !== undefined && todo.priority !== cfg.priorityFilter) return false
  return true
}

const pending = computed(() => todosAll.value.filter((t) => !t.done && inScope(t)))
const done = computed(() => todosAll.value.filter((t) => t.done && inDoneRange(t) && inScope(t)))
const showMode = computed(() => config.value?.showMode ?? 'all')
const doneTodayCount = computed(() => todosAll.value.filter((t) => t.done && t.completedAt && t.completedAt.slice(0, 10) === TODAY).length)

/** 四象限排序（本次更新）：时间/添加时间/优先级/手动（保持当前顺序） */
function sortTodos(list: Todo[]): Todo[] {
  const mode = settings.current?.quadrantSort ?? 'time'
  if (mode === 'manual') return list
  return [...list].sort((a, b) => {
    if (mode === 'priority') return a.priority - b.priority
    if (mode === 'added') return a.createdAt < b.createdAt ? -1 : 1
    // 按时间：未完成按截止时间（时间段按结束时间算，定时的在前、全天在后），已完成按完成时间
    const keyOf = (t: Todo) => {
      if (t.done) return t.completedAt ?? ''
      const time = t.endTime || t.startTime || ''
      return `${t.dueDate ?? '9999'}|${time ? 0 : 1}|${time}`
    }
    const aKey = keyOf(a)
    const bKey = keyOf(b)
    return aKey < bKey ? -1 : aKey > bKey ? 1 : 0
  })
}

const pendingByQuadrant = computed(() => QUADRANTS.map((_, index) => sortTodos(pending.value.filter((t) => quadrantOf(t) === index))))
const doneByQuadrant = computed(() => QUADRANTS.map((_, index) => done.value.filter((t) => quadrantOf(t) === index)))

// ---------- 归类（P-04） ----------

/** 一条待办落在哪个象限（0-3）。每条只进一个象限。 */
function quadrantOf(todo: Todo): number {
  const cfg = config.value
  if (!cfg || cfg.mode === 'default') {
    const index = QUADRANTS.findIndex((q) => q.priority === todo.priority)
    return index >= 0 ? index : 3
  }
  const important = cfg.importantPriorities.includes(todo.priority)
  const urgent = isUrgent(todo)
  if (important && urgent) return 0
  if (important) return 1
  if (urgent) return 2
  return 3
}

function isUrgent(todo: Todo): boolean {
  const cfg = config.value
  if (!cfg) return false
  const arrangements = cfg.urgentArrangements
  if (todo.dueDate === null) {
    if (arrangements.includes('unscheduled')) return true
  } else {
    const end = todo.dueEndDate ?? todo.dueDate
    if (arrangements.includes('today') && todo.dueDate <= TODAY && TODAY <= end) return true
    if (arrangements.includes('week') && todo.dueDate <= weekEnd() && weekStart(TODAY) <= end) return true
    if (arrangements.includes('month') && todo.dueDate <= monthEnd() && monthStart() <= end) return true
  }
  // 截止临近：截止日在几天内也算紧急（含逾期）
  if (cfg.deadlineDays > 0 && todo.dueDate !== null) {
    const deadline = todo.dueEndDate ?? todo.dueDate
    if (deadline <= addDays(TODAY, cfg.deadlineDays)) return true
  }
  return false
}

// ---------- 行为（P-05） ----------

function toggle(todo: Todo) {
  void ui.perform(() => api.todos.setDone(todo.id, !todo.done, todo.dueDate ?? undefined))
}

function toggleStep(root: Todo, step: Todo) {
  void ui.perform(() => api.todos.setStepDone(root.id, step.id, !step.done))
}

/** 当前规则下能不能往这个象限新增（P-07） */
function canAdd(index: number): boolean {
  const cfg = config.value
  if (!cfg) return true
  if (cfg.mode === 'default') {
    if (cfg.priorityFilter !== null && cfg.priorityFilter !== undefined && cfg.priorityFilter !== QUADRANTS[index].priority) return false
    return true
  }
  const hasImportant = cfg.importantPriorities.length > 0
  const hasUrgent = cfg.urgentArrangements.length > 0 || cfg.deadlineDays > 0
  if (index === 0) return hasImportant && hasUrgent
  if (index === 1) return hasImportant
  if (index === 2) return hasUrgent
  return true
}

/** 双击标题：打开编辑待办弹窗（G-01） */
/** 已完成子任务排到同级末尾（R-06 设置） */
function orderedSteps(todo: Todo): Todo['steps'] {
  if (!settings.current?.doneStepsEnd) return todo.steps
  return [...todo.steps].sort((a, b) => Number(a.done) - Number(b.done))
}

/** 实际显示的进度（与主列表同规则） */
function displayProgress(todo: Todo): number | null {
  const auto = todo.steps.length
    ? Math.round((todo.steps.filter((s) => s.done).length / todo.steps.length) * 100)
    : null
  if (todo.progressState === 0) return null
  const value = todo.progress ?? auto
  if (todo.progressState === 1) return value ?? 0
  if ((settings.current?.progressMode ?? 'selected') === 'all' && !todo.done) return value ?? 0
  return value
}

function openEditor(todo: Todo) {
  ui.openEditor(todo)
}

function toggleSteps(id: string) {
  const next = new Set(openSteps.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  openSteps.value = next
}

/** “列表”：回到待办列表（原版的返回按钮） */
function backToList() {
  void todos.open('today')
}

/** 象限内新增（P-07）：按当前规则建一条待办，然后打开编辑弹窗补细节。
 *  标题留空，弹窗里显示“请输入标题”占位符，不预填文字 */
async function addInQuadrant(index: number) {
  const cfg = config.value
  const quadrant = QUADRANTS[index]
  const input: { title: string; priority?: Priority; dueDate?: string } = { title: '' }
  if (!cfg || cfg.mode === 'default') {
    input.priority = quadrant.priority
  } else {
    const important = cfg.importantPriorities
    const hasUrgent = cfg.urgentArrangements.length > 0 || cfg.deadlineDays > 0
    const needImportant = index === 0 || index === 1
    const needUrgent = index === 0 || index === 2
    if (needImportant && important.length) input.priority = important[0] as Priority
    if (needUrgent && hasUrgent && !cfg.urgentArrangements.includes('unscheduled')) input.dueDate = TODAY
  }
  let created: Todo | null = null
  const ok = await ui.perform(async () => {
    created = await api.todos.create(input)
  })
  if (ok && created) ui.openEditor(created)
}

// ---------- 拖动（P-06，默认模式：跨象限改优先级；高级模式的日期弹窗后续版本） ----------

function dragStart(todo: Todo, event: DragEvent) {
  dragId.value = todo.id
  event.dataTransfer?.setData('text/plain', todo.id)
  if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move'
}

// 拖动武装延迟（本次更新）：行一直 draggable 时，双击的手轻微抖动就会被当成拖动，
// 第二次点击被吞掉，dblclick 不触发（双击编辑“有时没反应”的原因）。
// 改成按住 150ms 后才武装 draggable：快速点击永远不触发拖动，按住拖动照常。
const dragArmId = ref<string | null>(null)
let armTimer = 0

function armDrag(id: string) {
  disarmDrag()
  armTimer = window.setTimeout(() => {
    dragArmId.value = id
  }, 150)
}

function disarmDrag() {
  window.clearTimeout(armTimer)
  dragArmId.value = null
}

function dragOver(index: number, event: DragEvent) {
  dropQuadrant.value = null
  if (!dragId.value) return
  event.preventDefault()
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
  dropQuadrant.value = index
}

async function drop(index: number) {
  const id = dragId.value
  dragId.value = null
  dropQuadrant.value = null
  if (!id) return
  const todo = todosAll.value.find((t) => t.id === id)
  if (!todo || todo.done) return
  const target = QUADRANTS[index]
  if (quadrantOf(todo) === index) return
  const cfg = config.value
  if (cfg && cfg.mode !== 'default') return // 高级模式的跨象限要弹日期确认，后续版本
  await ui.perform(() => api.todos.update(todo.id, { priority: target.priority }))
}

// ---------- 设置（P-03、P-04：仍要保存；恢复默认只重置当前页） ----------

async function choose(key: 'quadrantSort', value: Settings['quadrantSort']) {
  if (settings.current?.[key] === value) return
  await ui.perform(() => settings.patch({ [key]: value }))
}

function openSettings() {
  draft.value = JSON.parse(JSON.stringify(config.value ?? ({} as QuadrantSettings)))
  settingsOpen.value = true
}

async function saveSettings() {
  if (!draft.value) return
  if (await ui.perform(() => settings.patch({ quadrant: draft.value }))) {
    settingsOpen.value = false
  }
}

function closeSettings() {
  settingsOpen.value = false
}

const closeSettingsFn = closeSettings

function restoreDefaults() {
  draft.value = {
    mode: 'default',
    importantPriorities: [1, 2],
    urgentArrangements: ['today', 'week'],
    deadlineDays: 0,
    listFilter: null,
    priorityFilter: null,
    showMode: 'all',
    doneRange: 'today',
  }
}

const SHOW_OPTIONS: ReadonlyArray<{ value: QuadrantShow; label: string }> = [
  { value: 'all', label: '未完成和已完成' },
  { value: 'pending', label: '仅未完成' },
  { value: 'done', label: '仅已完成' },
]

const DONE_RANGE_OPTIONS: ReadonlyArray<{ value: QuadrantDoneRange; label: string }> = [
  { value: 'today', label: '今天完成' },
  { value: 'week', label: '本周完成' },
  { value: 'month', label: '本月完成' },
  { value: 'all', label: '全部已完成' },
]

const PRIORITY_ALL = [1, 2, 3, 0]
const ARRANGEMENTS: ReadonlyArray<{ value: string; label: string }> = [
  { value: 'today', label: '今天' },
  { value: 'week', label: '本周' },
  { value: 'month', label: '本月' },
  { value: 'unscheduled', label: '待安排' },
]

function toggleIn(list: number[], value: number) {
  const index = list.indexOf(value)
  if (index >= 0) list.splice(index, 1)
  else list.push(value)
}

function toggleInStr(list: string[], value: string) {
  const index = list.indexOf(value)
  if (index >= 0) list.splice(index, 1)
  else list.push(value)
}
</script>

<template>
  <main class="quadrant-view">
    <header class="sub">
      <span class="tick" />
      <span class="sub-count">未完成 <b>{{ pending.length }}</b></span>
      <span class="sub-count">今日已完成 <b>{{ doneTodayCount }}</b></span>
      <span class="spacer" />
      <select class="sort" :value="settings.current?.quadrantSort ?? 'time'" title="四象限排序" @change="choose('quadrantSort', ($event.target as HTMLSelectElement).value as Settings['quadrantSort'])">
        <option value="time">按时间</option>
        <option value="added">按添加时间</option>
        <option value="priority">按优先级</option>
        <option value="manual">手动排序</option>
      </select>
      <button class="pill" @click="openSettings"><Icon name="settings" :size="13" />设置</button>
      <button class="pill" title="回到待办列表" @click="backToList"><Icon name="book" :size="13" />列表</button>
    </header>

    <div class="grid">
      <section
        v-for="(quadrant, index) in QUADRANTS"
        :key="quadrant.name"
        class="box"
        :class="{ dropping: dropQuadrant === index, left: index % 2 === 0, top: index < 2 }"
        @dragover="dragOver(index, $event)"
        @drop="drop(index)"
      >
        <header class="box-head">
          <span class="box-icon" :style="{ color: quadrant.accent, background: `color-mix(in srgb, ${quadrant.accent} 14%, transparent)` }">
            <Icon :name="quadrant.icon" :size="13" />
          </span>
          <span class="box-name" :style="{ color: quadrant.accent }">{{ quadrant.name }}</span>
          <span class="spacer" />
          <button
            class="add"
            :disabled="!canAdd(index)"
            :title="canAdd(index) ? `添加到${quadrant.name}` : '当前筛选或归类规则无法新增，请调整设置'"
            @click="addInQuadrant(index)"
          >
            <Icon name="plus" :size="13" />
          </button>
        </header>

        <div class="box-body">
          <template v-if="showMode !== 'done'">
            <template v-for="todo in pendingByQuadrant[index]" :key="todo.id">
              <div
                class="todo"
                :draggable="dragArmId === todo.id"
                title="双击编辑，按住拖到其他象限"
                @mousedown="armDrag(todo.id)"
                @mouseup="disarmDrag"
                @mouseleave="disarmDrag"
                @dragend="disarmDrag"
                @dragstart="dragStart(todo, $event)"
                @dblclick="openEditor(todo)"
                @contextmenu.prevent="ui.openMenu($event, todo)"
              >
                <button
                  v-if="todo.steps.length"
                  class="chev"
                  :title="openSteps.has(todo.id) ? '收起子任务' : '展开子任务'"
                  @click="toggleSteps(todo.id)"
                  @dblclick.stop
                >
                  <Icon :name="openSteps.has(todo.id) ? 'chevron-down' : 'chevron-right'" :size="12" />
                </button>
                <span v-else class="chev" />
                <button class="circle" title="标记为完成" @click="toggle(todo)" @dblclick.stop />
                <span class="title" title="双击或按回车编辑">{{ titleToPlain(todo.title) }}</span>
                <span v-if="displayProgress(todo) !== null" class="q-progress">{{ displayProgress(todo) }}%</span>
                <span class="tags">
                  <span v-for="tag in todo.tags.slice(0, 2)" :key="tag.id" class="tag" :style="{ borderColor: tag.color, color: tag.color }">{{ tag.name }}</span>
                </span>
              </div>
              <template v-if="openSteps.has(todo.id) && todo.steps.length">
                <div v-for="step in orderedSteps(todo)" :key="step.id" class="todo step">
                  <span class="chev" />
                  <button class="circle" :class="{ checked: step.done }" :title="step.done ? '将子任务设为未完成' : '完成子任务'" @click="toggleStep(todo, step)">
                    <svg v-if="step.done" width="9" height="9" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m5.5 12.5 4.2 4.2L18.5 8" /></svg>
                  </button>
                  <span class="title" :class="{ done: step.done }">{{ step.title }}</span>
                </div>
              </template>
            </template>
          </template>

          <template v-if="showMode !== 'pending'">
            <div v-for="todo in doneByQuadrant[index]" :key="'d' + todo.id" class="todo done-row">
              <span class="chev" />
              <button class="circle checked" title="标记为未完成" @click="toggle(todo)">
                <svg width="9" height="9" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m5.5 12.5 4.2 4.2L18.5 8" /></svg>
              </button>
              <span class="title done">{{ titleToPlain(todo.title) }}</span>
            </div>
          </template>

          <p v-if="!pendingByQuadrant[index].length && (showMode === 'pending' || !doneByQuadrant[index].length)" class="empty">
            这里暂时没有任务
          </p>

        </div>
      </section>
    </div>

    <!-- 四象限设置 -->
    <div v-if="settingsOpen && draft" class="settings-scrim" @mousedown.self="closeSettingsFn">
      <div class="settings">
        <header class="settings-head">
          <span>四象限设置</span>
          <button class="sclose" @click="closeSettingsFn"><Icon name="close" :size="13" /></button>
        </header>

        <div class="settings-body">
          <p class="sec">显示范围</p>
          <div class="field">
            <label>清单</label>
            <select v-model="draft.listFilter">
              <option :value="null">所有</option>
              <option v-for="list in collections.lists" :key="list.id" :value="list.id">{{ list.name }}</option>
            </select>
          </div>
          <div class="field">
            <label>优先级</label>
            <select v-model="draft.priorityFilter">
              <option :value="null">所有</option>
              <option v-for="p in PRIORITY_ALL" :key="p" :value="p">{{ PRIORITY_LABEL[p] }}</option>
            </select>
          </div>
          <div class="field">
            <label>显示内容</label>
            <div class="choices">
              <button v-for="option in SHOW_OPTIONS" :key="option.value" class="choice" :class="{ on: draft.showMode === option.value }" @click="draft.showMode = option.value">
                {{ option.label }}
              </button>
            </div>
          </div>
          <div class="field">
            <label>已完成范围</label>
            <div class="choices">
              <button v-for="option in DONE_RANGE_OPTIONS" :key="option.value" class="choice" :class="{ on: draft.doneRange === option.value }" @click="draft.doneRange = option.value">
                {{ option.label }}
              </button>
            </div>
            <p class="hint">按实际完成日期筛选，不按安排日期。</p>
          </div>

          <p class="sec">象限归类</p>
          <div class="field">
            <label>归类模式</label>
            <div class="choices">
              <button class="choice" :class="{ on: draft.mode === 'default' }" @click="draft.mode = 'default'">默认设置</button>
              <button class="choice" :class="{ on: draft.mode === 'advanced' }" @click="draft.mode = 'advanced'">高级设置</button>
            </div>
            <p class="hint">{{ draft.mode === 'default' ? '一个优先级直接对应一个象限，简单直接' : '按「重要性 + 紧急性」组合自动判定' }}</p>
          </div>

          <template v-if="draft.mode === 'advanced'">
            <div class="field">
              <label>重要判定 · 哪些优先级算「重要」</label>
              <div class="choices">
                <button v-for="p in PRIORITY_ALL" :key="p" class="choice" :class="{ on: draft.importantPriorities.includes(p) }" @click="toggleIn(draft.importantPriorities, p)">
                  {{ PRIORITY_LABEL[p] }}
                </button>
              </div>
            </div>
            <div class="field">
              <label>紧急判定 · 哪些时间安排算「紧急」</label>
              <div class="choices">
                <button v-for="a in ARRANGEMENTS" :key="a.value" class="choice" :class="{ on: draft.urgentArrangements.includes(a.value) }" @click="toggleInStr(draft.urgentArrangements, a.value)">
                  {{ a.label }}
                </button>
              </div>
            </div>
            <div class="field">
              <label>截止临近 · 截止日在几天内也算「紧急」（含逾期）</label>
              <div class="choices">
                <button v-for="d in [0, 1, 3, 7]" :key="d" class="choice" :class="{ on: draft.deadlineDays === d }" @click="draft.deadlineDays = d">
                  {{ d === 0 ? '不启用' : `${d} 天内` }}
                </button>
              </div>
            </div>
            <p class="hint">每条待办只进入一个象限，不会修改原优先级或日期；新建待办按当前规则设置初始属性。</p>
          </template>
        </div>

        <footer class="settings-foot">
          <button class="btn" @click="restoreDefaults">恢复默认设置</button>
          <span class="spacer" />
          <button class="btn" @click="closeSettingsFn">取消</button>
          <button class="btn primary" @click="saveSettings">保存</button>
        </footer>
      </div>
    </div>
  </main>
</template>

<style scoped>
.quadrant-view {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
  padding: 0 14px 12px;
}

.sub {
  display: flex;
  flex: none;
  align-items: center;
  gap: 14px;
  height: 36px;
}

.tick {
  width: calc(3px * var(--scale));
  height: calc(12px * var(--scale));
  border-radius: 2px;
  background: var(--accent);
}

.sub-count {
  display: flex;
  align-items: center;
  gap: 5px;
  color: var(--text-2);
  font-size: calc(11.5px * var(--scale));
}

.sub-count b {
  color: var(--text-1);
  font-weight: 650;
}

.spacer {
  flex: 1;
}

.sort {
  height: calc(26px * var(--scale));
  padding: 0 calc(8px * var(--scale));
  border: 1px solid var(--line);
  border-radius: 999px;
  background: transparent;
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.sort:hover {
  background: var(--hover);
  color: var(--text-1);
}

.pill {
  display: flex;
  align-items: center;
  gap: 4px;
  height: calc(26px * var(--scale));
  padding: 0 calc(10px * var(--scale));
  border: 1px solid var(--line);
  border-radius: 999px;
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.pill:hover {
  background: var(--hover);
  color: var(--text-1);
}

.grid {
  display: grid;
  flex: 1;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  grid-template-rows: repeat(2, minmax(0, 1fr));
  min-height: 0;
  margin-top: 6px;
  border: 1px solid color-mix(in srgb, var(--line) 70%, transparent);
  border-radius: calc(10px * var(--scale));
  background: var(--surface-raised);
  overflow: hidden;
}

.box {
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
}

.box.dropping {
  background: var(--tint-10);
}

.box:not(.left) {
  border-left: 1px solid color-mix(in srgb, var(--line) 55%, transparent);
}

.box:not(.top) {
  border-top: 1px solid color-mix(in srgb, var(--line) 55%, transparent);
}

.box-head {
  display: flex;
  flex: none;
  align-items: center;
  gap: 7px;
  padding: calc(10px * var(--scale)) calc(12px * var(--scale)) 0;
}

.box-icon {
  display: grid;
  place-items: center;
  width: calc(22px * var(--scale));
  height: calc(22px * var(--scale));
  border-radius: calc(7px * var(--scale));
}

.box-name {
  font-size: calc(12px * var(--scale));
  font-weight: 650;
}

.add {
  display: grid;
  place-items: center;
  width: calc(24px * var(--scale));
  height: calc(24px * var(--scale));
  border-radius: calc(7px * var(--scale));
  color: var(--text-3);
}

.add:hover:not(:disabled) {
  background: var(--tint-10);
  color: var(--text-1);
}

.add:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.box-body {
  flex: 1;
  min-height: 0;
  padding: calc(6px * var(--scale)) calc(12px * var(--scale)) calc(10px * var(--scale));
  overflow-y: auto;
}

.todo {
  display: flex;
  align-items: center;
  gap: 6px;
  min-height: calc(28px * var(--scale));
  padding: 0 2px;
}

.todo.step {
  margin-left: calc(22px * var(--scale));
}

.chev {
  display: grid;
  place-items: center;
  flex: none;
  width: calc(16px * var(--scale));
  height: calc(16px * var(--scale));
  border-radius: 4px;
  color: var(--text-3);
}

button.chev:hover {
  background: var(--hover);
  color: var(--text-1);
}

.circle {
  display: grid;
  place-items: center;
  flex: none;
  width: calc(15px * var(--scale));
  height: calc(15px * var(--scale));
  border: 1.6px solid var(--text-3);
  border-radius: 50%;
}

.circle:hover {
  border-color: var(--accent);
}

.circle.checked {
  border-color: var(--accent);
  background: var(--accent);
}

.title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
  text-overflow: ellipsis;
  white-space: nowrap;
  cursor: default;
}

.title.done {
  color: var(--text-3);
  text-decoration: line-through;
}

.done-row .circle {
  border-color: var(--accent);
  background: var(--accent);
}

.edit {
  flex: 1;
  min-width: 0;
  height: calc(24px * var(--scale));
  padding: 0 calc(6px * var(--scale));
  border: 1px solid var(--accent);
  border-radius: calc(6px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
  outline: 0;
}

.q-progress {
  flex: none;
  padding: 0 6px;
  border-radius: 999px;
  background: var(--capsule-fill);
  color: var(--capsule-ink);
  font-size: 11px;
  line-height: 17px;
}

.tags {
  display: flex;
  flex: none;
  gap: 3px;
}

.tag {
  max-width: 64px;
  overflow: hidden;
  padding: 0 5px;
  border: 1px solid;
  border-radius: 999px;
  font-size: calc(9px * var(--scale));
  line-height: calc(15px * var(--scale));
  text-overflow: ellipsis;
  white-space: nowrap;
}

.empty {
  display: flex;
  align-items: center;
  justify-content: center;
  height: calc(120px * var(--scale));
  margin: 0;
  color: var(--text-3);
  font-size: calc(11.5px * var(--scale));
}




.add-send:disabled {
  color: var(--text-3);
}

.settings-scrim {
  position: absolute;
  inset: 0;
  z-index: 50;
  background: rgb(0 0 0 / 32%);
}

.settings {
  position: absolute;
  top: 50%;
  left: 50%;
  width: min(460px, calc(100% - 32px));
  max-height: calc(100% - 48px);
  display: flex;
  flex-direction: column;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--surface-raised);
  box-shadow: 0 20px 56px var(--shadow);
  transform: translate(-50%, -50%);
}

.settings-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12px 16px 8px;
  font-size: 13px;
  font-weight: 650;
}

.sclose {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  border-radius: 6px;
  color: var(--text-3);
}

.sclose:hover {
  background: var(--hover);
  color: var(--text-1);
}

.settings-body {
  flex: 1;
  min-height: 0;
  padding: 0 16px;
  overflow-y: auto;
}

.sec {
  margin: 14px 0 6px;
  color: var(--accent-strong);
  font-size: 11.5px;
  font-weight: 650;
}

.field {
  margin-bottom: 12px;
}

.field > label {
  display: block;
  margin-bottom: 4px;
  color: var(--text-2);
  font-size: 11.5px;
}

.field select {
  height: 28px;
  padding: 0 8px;
  border: 1px solid var(--input-border);
  border-radius: 8px;
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 12px;
}

.choices {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.choice {
  height: 26px;
  padding: 0 10px;
  border: 1px solid var(--line);
  border-radius: 999px;
  color: var(--text-2);
  font-size: 11.5px;
}

.choice:hover {
  background: var(--hover);
}

.choice.on {
  border-color: var(--accent);
  background: var(--tint-16);
  color: var(--accent-strong);
  font-weight: 600;
}

.hint {
  margin: 6px 0 0;
  color: var(--text-3);
  font-size: 10.5px;
  line-height: 1.5;
}

.settings-foot {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 12px 16px;
}

.btn {
  height: 28px;
  padding: 0 12px;
  border: 1px solid var(--line);
  border-radius: 8px;
  color: var(--text-1);
  font-size: 12px;
}

.btn:hover {
  background: var(--hover);
}

.btn.primary {
  background: var(--accent);
  border-color: var(--accent);
  color: #ffffff;
}

.btn.primary:hover {
  background: color-mix(in srgb, var(--accent) 88%, #000000);
}
</style>
