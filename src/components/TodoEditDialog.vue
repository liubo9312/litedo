<script setup lang="ts">
// 编辑待办弹窗（G-01）：右键“编辑详情”、双击标题、四象限 ＋ 都打开它。
// 弹层照原版：优先级带说明和勾选；安排日期/提醒用原版风格整页日历弹窗（DateTimePickDialog，
// 农历/节气/节日 + 区间两次点选 + 提醒含时分步进）；重复是选项列表（自定义可设起止范围）；
// 标签带搜索和“管理标签”入口。
// 改动自动保存（底部“已保存 HH:mm:ss”），Ctrl+5 手动保存；底部还显示创建时间。
// 编辑子任务时：标题变“编辑子任务”，显示“来自：父待办名”，所属清单跟随父待办不可选。
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { api, messageOf } from '../lib/api'
import { todayString } from '../lib/date'
import { isLegalWorkday } from '../lib/holidays'
import { PALETTE } from '../lib/palette'
import type { Step, Todo } from '../types'
import { useCollections } from '../stores/collections'
import { useUi } from '../stores/ui'
import { usePanelTeleport } from '../lib/panelTeleport'
import { titleToPlain } from '../lib/titleFormat'
import DateTimePickDialog from './DateTimePickDialog.vue'
import Icon from './Icon.vue'

const props = defineProps<{ todo: Todo; parentId?: string | null }>()
const emit = defineEmits<{ close: [] }>()

const collections = useCollections()
const ui = useUi()
const { target: tpTarget, ready: tpReady } = usePanelTeleport()

const todo = ref<Todo>(JSON.parse(JSON.stringify(props.todo)))
// E-10：标题带格式时，编辑框里显示纯文本；没动过文字就保留原格式
let rawTitleHtml = todo.value.title
todo.value.title = titleToPlain(todo.value.title)
const savedAt = ref('')
const saving = ref(false)
const newStep = ref('')
const popup = ref<'priority' | 'list' | 'repeat' | 'tags' | null>(null)
const popStyle = ref<Record<string, string>>({})

/** 编辑的是子任务（存在父待办的 steps_json 里）：保存走父待办，所属清单跟随父待办 */
const isStep = computed(() => !!props.parentId)
const parentName = ref('')

const dueEndDate = computed({
  get: () => todo.value.dueEndDate ?? '',
  set: (value: string) => {
    todo.value.dueEndDate = value || null
    queueSave()
  },
})
const dueDate = computed({
  get: () => todo.value.dueDate ?? '',
  set: (value: string) => {
    todo.value.dueDate = value || null
    queueSave()
  },
})

const repeatRule = ref(todo.value.repeatRule ?? '')
const REPEAT_OPTIONS: ReadonlyArray<{ value: string; label: string; hint: string; soon?: boolean }> = [
  { value: '', label: '不重复', hint: '当前待办不再生成下一条' },
  { value: 'daily', label: '每天', hint: '每天在相同安排日期生成下一条' },
  { value: 'weekly-workday', label: '每周工作日', hint: '周一至周五重复，不随节假日调休' },
  { value: 'legal-workday', label: '法定工作日', hint: '跳过法定休息，包含调休补班；未收录年份按照一至周五' },
  { value: 'weekly', label: '每周', hint: '每周在相同星期几重复' },
  { value: 'monthly', label: '每月', hint: '每月在相同日期重复' },
  { value: 'custom', label: '自定义', hint: '后续版本提供：指定日期范围，或按月份、星期和月日一期重复', soon: true },
]

const tagSearch = ref('')

let saveTimer: number | undefined
let seq = 1

const PRIORITY_OPTIONS: ReadonlyArray<{ value: 0 | 1 | 2 | 3; label: string; hint: string; color: string }> = [
  { value: 1, label: '高', hint: '优先处理', color: '#e05a5a' },
  { value: 2, label: '中', hint: '适时处理', color: '#d4a843' },
  { value: 3, label: '低', hint: '有空处理', color: '#4a7fb5' },
  { value: 0, label: '无', hint: '按列表顺序', color: '#e05a5a' },
]
const PRIORITY_COLOR: Record<number, string> = { 1: '#e05a5a', 2: '#d4a843', 3: '#4a7fb5', 0: '#e05a5a' }
const PRIORITY_SHORT: Record<number, string> = { 1: '高', 2: '中', 3: '低', 0: '无' }

const listName = computed(() => collections.lists.find((l) => l.id === todo.value.listId)?.name ?? '无')

/** 卡片上显示的安排日期（区间显示 起止） */
const dueLabel = computed(() => (dueEndDate.value && dueEndDate.value !== dueDate.value ? `${dueDate.value.slice(5)}~${dueEndDate.value.slice(5)}` : dueDate.value))

// ---------- 原版风格日期/时间弹窗（DateTimePickDialog）----------
const dueDlgOpen = ref(false)
const remindDlgOpen = ref(false)
// 自定义重复的起止日期选择（'' 关闭 / 'start' / 'end'）
const customDateDlg = ref<'' | 'start' | 'end'>('')

function onCustomDateConfirm(payload: { date: string | null }) {
  if (customDateDlg.value === 'start' && payload.date) customDraft.value.start = payload.date
  if (customDateDlg.value === 'end' && payload.date) customDraft.value.end = payload.date
  customDateDlg.value = ''
}

function onDueConfirm(payload: { date: string | null; endDate: string | null }) {
  todo.value.dueDate = payload.date
  todo.value.dueEndDate = payload.endDate
  queueSave()
}

function onDueClear() {
  todo.value.dueDate = null
  todo.value.dueEndDate = null
  queueSave()
}

function onRemindConfirm(payload: { date: string | null; time: string | null }) {
  todo.value.remindAt = payload.date && payload.time ? `${payload.date} ${payload.time}` : payload.date ? `${payload.date} 09:00` : null
  queueSave()
}

function onRemindClear() {
  todo.value.remindAt = null
  queueSave()
}

function tagOn(tagId: string): boolean {
  return todo.value.tags.some((t) => t.id === tagId)
}

const listSearch = ref('')
const listsFiltered = computed(() => {
  const q = listSearch.value.trim()
  return q ? collections.lists.filter((l) => l.name.includes(q)) : collections.lists
})

const tagsFiltered = computed(() => {
  const q = tagSearch.value.trim()
  return q ? collections.tags.filter((t) => t.name.includes(q)) : collections.tags
})

async function addTag() {
  const name = tagSearch.value.trim()
  if (!name) return
  const tag = await api.tags.create(name)
  tagSearch.value = ''
  await collections.load()
  toggleTag(tag.id)
}

/** 快捷新建清单：照标签区的路子，搜索框里输入名字直接建（色板轮着给色），建完自动选给当前待办 */
async function addList() {
  const name = listSearch.value.trim()
  if (!name) return
  const color = PALETTE[collections.lists.length % PALETTE.length]
  const ok = await ui.perform(() => collections.createList(name, color))
  if (!ok) return
  listSearch.value = ''
  ui.notify(`已创建清单“${name}”`)
  // 重名由后端拦，能走到这里名字必唯一；load() 已刷新，按名找回新清单
  const created = collections.lists.find((l) => l.name === name)
  if (created) setList(created.id)
}

function toggleTag(tagId: string) {
  const ids = todo.value.tags.map((t) => t.id)
  const index = ids.indexOf(tagId)
  if (index >= 0) ids.splice(index, 1)
  else ids.push(tagId)
  queueSave({ tagIds: ids })
}

function openManager() {
  void api.tagsWindow.toggle()
}

// ---------- 保存 ----------

async function saveNow() {
  window.clearTimeout(saveTimer)
  if (saving.value) return
  saving.value = true
  try {
    if (isStep.value) {
      await saveStep()
      savedAt.value = timeMark(new Date())
      return
    }
    // 标题文字没变 → 保留原格式（E-10）
    if (titleToPlain(todo.value.title) === titleToPlain(rawTitleHtml)) todo.value.title = rawTitleHtml
    const fresh = await api.todos.update(todo.value.id, {
      title: todo.value.title,
      notes: todo.value.notes,
      steps: todo.value.steps,
      dueDate: todo.value.dueDate,
      dueEndDate: todo.value.dueEndDate,
      remindAt: todo.value.remindAt,
      repeatRule: todo.value.repeatRule,
      priority: todo.value.priority,
      listId: todo.value.listId,
    })
    todo.value = fresh
    savedAt.value = timeMark(new Date())
  } catch (error) {
    ui.notify(messageOf(error))
  } finally {
    saving.value = false
  }
}

function queueSave(extra?: Partial<{ tagIds: string[] }>) {
  if (extra?.tagIds) {
    void applyPatch({ tagIds: extra.tagIds })
  }
  window.clearTimeout(saveTimer)
  // 子任务立即保存：一次替换父待办的整份 steps，防抖反而容易丢改动
  if (isStep.value) {
    void saveNow()
    return
  }
  saveTimer = window.setTimeout(saveNow, 600)
}

async function applyPatch(patch: Record<string, unknown>) {
  try {
    if (isStep.value) {
      await saveStep()
    } else {
      todo.value = await api.todos.update(todo.value.id, patch)
    }
    savedAt.value = timeMark(new Date())
  } catch (error) {
    ui.notify(messageOf(error))
  }
}

/** 子任务保存：把字段写回父待办的 steps_json（按子任务 id 替换） */
async function saveStep() {
  const all = await api.todos.list('all')
  const parent = all.find((t) => t.id === props.parentId)
  if (!parent) return
  const replace = (steps: Todo['steps']): Todo['steps'] =>
    steps.map((s) => (s.id === todo.value.id ? { ...s, ...stepFields() } : { ...s, children: replace(s.children) }))
  await api.todos.update(props.parentId!, { steps: replace(parent.steps) })
}

/** 子任务上可编辑的字段 */
function stepFields() {
  return {
    title: todo.value.title,
    notes: todo.value.notes,
    dueDate: todo.value.dueDate ?? undefined,
    remindAt: todo.value.remindAt ?? undefined,
    progress: todo.value.progress ?? undefined,
    progressState: todo.value.progressState ?? undefined,
  }
}

function timeMark(d: Date): string {
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`
}

function onKeydown(event: KeyboardEvent) {
  if (event.ctrlKey && event.key === '5') {
    event.preventDefault()
    void saveNow()
  }
  if (event.key === 'Escape') {
    event.stopPropagation()
    void saveNow()
    emit('close')
  }
}

onMounted(async () => {
  window.addEventListener('keydown', onKeydown, true)
  if (isStep.value && props.parentId) {
    try {
      const all = await api.todos.list('all')
      parentName.value = all.find((t) => t.id === props.parentId)?.title ?? ''
    } catch {
      parentName.value = ''
    }
  }
})

onUnmounted(() => {
  window.removeEventListener('keydown', onKeydown, true)
  window.clearTimeout(saveTimer)
  if (!saving.value) void saveNow()
})

// ---------- 子任务 ----------

function addStep() {
  const title = newStep.value.trim()
  if (!title) return
  const step: Step = { id: `s${Date.now()}-${seq++}`, title, done: false, children: [] }
  todo.value.steps.push(step)
  newStep.value = ''
  queueSave()
}

function removeStep(step: Step) {
  todo.value.steps = todo.value.steps.filter((s) => s.id !== step.id)
  queueSave()
}

function toggleStep(step: Step) {
  step.done = !step.done
  queueSave()
}

// ---------- 卡片动作 ----------

/** 弹层统一入口：fixed 定位锚在卡片上方，不会被滚动容器裁掉 */
function openPop(name: 'priority' | 'repeat' | 'tags', event: MouseEvent) {
  if (popup.value === name) {
    popup.value = null
    return
  }
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
  const width = name === 'priority' ? 190 : 280
  // 水平居中在整个编辑弹窗上（与原版一致）；夹在面板范围内（弹层挂在面板里，不能超出面板被裁掉）
  const dlg = (event.currentTarget as HTMLElement).closest('.dialog')
  const dlgRect = dlg ? dlg.getBoundingClientRect() : null
  const panel = document.querySelector('.panel')
  const panelRect = panel ? panel.getBoundingClientRect() : null
  const cx = dlgRect ? dlgRect.left + dlgRect.width / 2 : rect.left + rect.width / 2
  const minLeft = panelRect ? panelRect.left + 8 : 8
  const maxLeft = panelRect ? panelRect.right - width - 8 : window.innerWidth - width - 8
  const left = Math.max(minLeft, Math.min(cx - width / 2, maxLeft))
  const baseLeft = left - (panelRect ? panelRect.left : 0)
  const panelH = panelRect ? panelRect.height : window.innerHeight
  const panelTop = panelRect ? panelRect.top : 0
  // 优先向上展开（卡片上方空间够时）；不够则向下，都不超出面板
  const popH = 260
  const above = rect.top - panelTop
  const style: Record<string, string> = { left: `${baseLeft}px`, width: `${width}px` }
  if (above >= popH + 8) {
    style.bottom = `${panelH - (rect.top - panelTop) + 6}px`
  } else {
    style.top = `${Math.min(rect.bottom - panelTop + 6, Math.max(panelH - popH - 8, 8))}px`
  }
  popStyle.value = style
  popup.value = name
}

function setPriority(priority: 0 | 1 | 2 | 3) {
  todo.value.priority = priority
  queueSave()
  popup.value = null
}

function setList(listId: string | null) {
  todo.value.listId = listId
  queueSave()
  popup.value = null
}

function pickRepeat(rule: string) {
  repeatRule.value = rule
  // 选了自定义：展开表单，草稿从已有规则还原
  if (rule === 'custom') {
    customOpen.value = true
    if (repeatRule.value.startsWith('{')) {
      try {
        const parsed = JSON.parse(repeatRule.value)
        customDraft.value = {
          mode: parsed.mode ?? 'weekday',
          weekdays: parsed.weekdays ?? [],
          monthDay: parsed.monthDay ?? 15,
          lastDay: parsed.lastDay ?? false,
          weeks: parsed.weeks ?? 1,
          skipRest: parsed.skipRest ?? false,
          start: parsed.start ?? todo.value.dueDate ?? todayString(),
          end: parsed.end ?? '',
        }
      } catch {
        /* 坏 JSON 用默认草稿 */
      }
    } else {
      customDraft.value = { ...customDraft.value, start: todo.value.dueDate ?? todayString() }
    }
  } else {
    customOpen.value = false
  }
}

function confirmRepeat() {
  todo.value.repeatRule = repeatRule.value
  queueSave()
  popup.value = null
}

// ---- 自定义重复（J-02）：按星期 / 按月日期 / 每隔几周 + 起止范围 + 跳过法定休息日 ----

const customOpen = ref(false)
const customDraft = ref({
  mode: 'weekday',
  weekdays: [] as number[],
  monthDay: 15,
  lastDay: false,
  weeks: 1,
  skipRest: false,
  start: todayString(),
  end: '',
})

function toggleCustomWeekday(day: number) {
  const list = customDraft.value.weekdays
  customDraft.value.weekdays = list.includes(day) ? list.filter((d) => d !== day) : [...list, day].sort((a, b) => a - b)
}

/** 自定义规则在 day 这天是否出现（和后端 repeat.rs 的 occurs_custom 同一套逻辑） */
function customOccurs(day: string): boolean {
  const draft = customDraft.value
  const start = draft.start > (todo.value.dueDate ?? '') ? draft.start : todo.value.dueDate ?? draft.start
  if (day < start) return false
  if (draft.end && day > draft.end) return false
  if (draft.skipRest && !isLegalWorkday(day)) return false
  if (draft.mode === 'weekday') return draft.weekdays.includes(((new Date(`${day}T00:00:00`).getDay() + 6) % 7) + 1)
  if (draft.mode === 'monthDay') {
    const date = new Date(`${day}T00:00:00`)
    if (draft.lastDay) return date.getDate() === new Date(date.getFullYear(), date.getMonth() + 1, 0).getDate()
    return date.getDate() === draft.monthDay
  }
  // 每隔几周：从起点所在周的周一起算
  const date = new Date(`${day}T00:00:00`)
  const monday = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate() - ((d.getDay() + 6) % 7))
  const diff = Math.round((monday(date).getTime() - monday(new Date(`${start}T00:00:00`)).getTime()) / (7 * 86400000))
  return diff % Math.max(1, draft.weeks) === 0 && draft.weekdays.includes(((date.getDay() + 6) % 7) + 1)
}

/** 接下来的日期预览：从今天（不早于起点）往后找 5 次 */
function customPreview(): string[] {
  const out: string[] = []
  const begin = new Date(`${todayString()}T00:00:00`)
  const fromStart = new Date(`${customDraft.value.start}T00:00:00`)
  let day = begin > fromStart ? begin : fromStart
  const limit = new Date(day.getTime() + 400 * 86400000)
  while (day <= limit && out.length < 5) {
    const text = `${day.getFullYear()}-${String(day.getMonth() + 1).padStart(2, '0')}-${String(day.getDate()).padStart(2, '0')}`
    if (customOccurs(text)) out.push(text)
    day.setDate(day.getDate() + 1)
  }
  return out
}

function confirmCustom() {
  const draft = customDraft.value
  if (draft.mode === 'weekday' && !draft.weekdays.length) {
    ui.notify('按星期至少勾选一天')
    return
  }
  if (draft.mode === 'monthDay' && !draft.lastDay && !(draft.monthDay >= 1 && draft.monthDay <= 31)) {
    ui.notify('月日期要在 1 到 31 之间')
    return
  }
  if (draft.mode === 'everyWeeks' && !draft.weekdays.length) {
    ui.notify('每隔几周也要勾选星期')
    return
  }
  const rule = {
    kind: 'custom',
    mode: draft.mode,
    weekdays: [...draft.weekdays].sort((a, b) => a - b),
    monthDay: draft.mode === 'monthDay' ? draft.monthDay : null,
    lastDay: draft.mode === 'monthDay' ? draft.lastDay : false,
    weeks: draft.mode === 'everyWeeks' ? Math.max(1, draft.weeks) : 1,
    skipRest: draft.skipRest,
    start: draft.start,
    end: draft.end || null,
  }
  repeatRule.value = JSON.stringify(rule)
  customOpen.value = false
  confirmRepeat()
}


</script>

<template>
  <!-- 挂进面板：弹窗只在面板范围内，不压页签栏（见 App.vue 的 #litedo-panel） -->
  <Teleport v-if="tpReady" :to="tpTarget">
  <div class="scrim" @mousedown.self="ui.closeEditor()">
    <div class="dialog">
      <header class="head">
        <div>
          <p class="title">{{ isStep ? '编辑子任务' : '编辑待办' }}</p>
          <p v-if="isStep && parentName" class="from">来自：{{ parentName }}</p>
          <p v-else class="sub">编辑内容自动保存，也可通过 Ctrl+5 手动保存</p>
        </div>
        <button class="close" title="关闭" @click="ui.closeEditor()"><Icon name="close" :size="14" /></button>
      </header>

      <div class="body">
        <div class="field">
          <div class="field-head">
            <label>标题</label>
            <span class="counter">{{ todo.title.length }}/100</span>
          </div>
          <input v-model="todo.title" class="text" placeholder="请输入标题" maxlength="100" @input="queueSave()" />
        </div>

        <div class="field">
          <div class="field-head">
            <label>子任务</label>
            <span class="counter">{{ todo.steps.length }}/0</span>
          </div>
          <div v-for="step in todo.steps" :key="step.id" class="step-row">
            <button class="step-circle" :class="{ checked: step.done }" @click="toggleStep(step)">
              <svg v-if="step.done" width="9" height="9" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m5.5 12.5 4.2 4.2L18.5 8" /></svg>
            </button>
            <span class="step-title" :class="{ done: step.done }">{{ step.title }}</span>
            <button class="step-remove" title="删除子任务" @click="removeStep(step)"><Icon name="close" :size="12" /></button>
          </div>
          <div class="step-add">
            <input v-model="newStep" class="text" placeholder="添加一个子任务，回车确认" maxlength="100" @keydown.enter.prevent="addStep" />
            <button class="add-btn" :disabled="!newStep.trim()" @click="addStep">添加</button>
          </div>
        </div>

        <div v-if="!isStep" class="field">
          <div class="field-head">
            <label>详细备注</label>
            <span class="counter">{{ todo.notes.length }}/5000</span>
          </div>
          <textarea v-model="todo.notes" class="notes" placeholder="补充必要的信息..." maxlength="5000" @input="queueSave()" />
        </div>

        <div class="cards">
          <!-- 优先级 -->
          <div class="card">
            <p class="card-label"><Icon name="pin" :size="12" />优先级</p>
            <button class="card-value" @click="openPop('priority', $event)">
              <span v-if="todo.priority" class="dot" :style="{ background: PRIORITY_COLOR[todo.priority] }" />
              {{ PRIORITY_SHORT[todo.priority] }}
            </button>
            <div v-if="popup === 'priority'" class="pop up" :style="popStyle">
              <button v-for="option in PRIORITY_OPTIONS" :key="option.value" class="pop-item" :class="{ on: todo.priority === option.value }" @click="setPriority(option.value)">
                <span class="dot" :style="{ background: option.color }" />
                <span class="pop-name">{{ option.label }}</span>
                <span class="pop-hint">{{ option.hint }}</span>
                <Icon v-if="todo.priority === option.value" name="check" :size="13" class="pop-check" />
              </button>
            </div>
          </div>

          <!-- 安排日期 -->
          <div class="card">
            <p class="card-label"><Icon name="calendar" :size="12" />安排日期</p>
            <button class="card-value" @click="dueDlgOpen = true">{{ todo.dueDate ? dueLabel : '待安排' }}</button>
          </div>

          <!-- 提醒 -->
          <div class="card">
            <p class="card-label"><Icon name="bell" :size="12" />提醒</p>
            <button class="card-value" @click="remindDlgOpen = true">{{ todo.remindAt ? todo.remindAt.slice(11, 16) : '未设置' }}</button>
          </div>

          <!-- 重复 -->
          <div class="card">
            <p class="card-label"><Icon name="restore" :size="12" />重复</p>
            <button class="card-value" @click="openPop('repeat', $event)">{{ REPEAT_OPTIONS.find(o => o.value === repeatRule)?.label ?? (repeatRule.startsWith('{') ? '自定义' : '不重复') }}</button>
            <div v-if="popup === 'repeat'" class="pop up wide" :style="popStyle">
              <button v-for="option in REPEAT_OPTIONS" :key="option.value" class="pop-item" :class="{ on: repeatRule === option.value || (option.value === 'custom' && repeatRule.startsWith('{')) }" @click="pickRepeat(option.value)">
                <span class="pop-name">{{ option.label }}</span>
                <span class="pop-hint">{{ option.value === 'custom' ? '按星期、按月日期、每隔几周，可设起止范围' : option.hint }}</span>
                <Icon v-if="repeatRule === option.value || (option.value === 'custom' && repeatRule.startsWith('{'))" name="check" :size="13" class="pop-check" />
              </button>

              <!-- 自定义子表单（J-02） -->
              <div v-if="customOpen" class="custom-form">
                <div class="custom-line">
                  <span class="custom-label">方式</span>
                  <select v-model="customDraft.mode" class="custom-select">
                    <option value="weekday">按星期</option>
                    <option value="monthDay">按月日期</option>
                    <option value="everyWeeks">每隔几周</option>
                  </select>
                </div>
                <div v-if="customDraft.mode !== 'monthDay'" class="custom-line">
                  <span class="custom-label">星期</span>
                  <div class="custom-week">
                    <button
                      v-for="(label, index) in ['一', '二', '三', '四', '五', '六', '日']"
                      :key="label"
                      class="week-chip"
                      :class="{ on: customDraft.weekdays.includes(index + 1) }"
                      @click="toggleCustomWeekday(index + 1)"
                    >
                      {{ label }}
                    </button>
                  </div>
                </div>
                <div v-if="customDraft.mode === 'monthDay'" class="custom-line">
                  <span class="custom-label">月日</span>
                  <input v-model.number="customDraft.monthDay" type="number" min="1" max="31" class="custom-num" />
                  <label class="custom-check"><input v-model="customDraft.lastDay" type="checkbox" />每月最后一天</label>
                </div>
                <div v-if="customDraft.mode === 'everyWeeks'" class="custom-line">
                  <span class="custom-label">每隔</span>
                  <input v-model.number="customDraft.weeks" type="number" min="1" max="12" class="custom-num" />
                  <span class="custom-label">周</span>
                </div>
                <div class="custom-line">
                  <span class="custom-label">起止</span>
                  <button class="custom-date" @click="customDateDlg = 'start'">{{ customDraft.start || '开始日期' }}</button>
                  <button class="custom-date" @click="customDateDlg = 'end'">{{ customDraft.end || '结束日期' }}</button>
                </div>
                <label class="custom-check"><input v-model="customDraft.skipRest" type="checkbox" />跳过法定休息日</label>
                <div v-if="customPreview().length" class="custom-preview">接下来：{{ customPreview().join('、') }}</div>
                <div class="pop-foot">
                  <button class="btn" @click="customOpen = false; repeatRule = todo.repeatRule ?? ''">取消</button>
                  <button class="btn primary" @click="confirmCustom">确定</button>
                </div>
              </div>

              <div v-if="!customOpen" class="pop-foot">
                <button class="btn" @click="popup = null">取消</button>
                <button class="btn primary" @click="confirmRepeat">确定</button>
              </div>
            </div>
          </div>

          <!-- 标签 -->
          <div class="card wide">
            <p class="card-label"><Icon name="hanger" :size="12" />标签</p>
            <button class="card-value" :class="{ 'as-text': todo.tags.length }" @click="openPop('tags', $event)">
              <template v-if="todo.tags.length">
                <span v-for="(tag, i) in todo.tags" :key="tag.id" class="tag-chip">{{ tag.name }}<template v-if="i < todo.tags.length - 1"> · </template></span>
              </template>
              <template v-else>未设置</template>
            </button>
            <!-- 标签选择：原版方式，直接在卡片下方展开（不是弹层） -->
            <div v-if="popup === 'tags'" class="card-inline">
              <div class="tag-search">
                <input v-model="tagSearch" placeholder="搜索或新建标签" />
                <button class="add-mini" :disabled="!tagSearch.trim()" @click="addTag">添加</button>
              </div>
              <div class="tag-pop-list">
                <button v-for="tag in tagsFiltered" :key="tag.id" class="pop-item" @click="toggleTag(tag.id)">
                  <span class="tag-dot" :style="{ background: tag.color }" />
                  <span class="tag-name">{{ tag.name }}</span>
                  <span class="choice-dot" :class="{ on: tagOn(tag.id) }"><Icon v-if="tagOn(tag.id)" name="check" :size="11" /></span>
                </button>
                <p v-if="!tagsFiltered.length" class="pop-empty">还没有标签，可在上方添加</p>
              </div>
              <button class="manage-link" @click="openManager">管理标签</button>
            </div>
          </div>

          <!-- 所属清单 -->
          <div class="card wide">
            <p class="card-label"><Icon name="book" :size="12" />所属清单<template v-if="isStep">（跟随父待办）</template></p>
            <button class="card-value" :disabled="isStep" @click="!isStep && (popup = popup === 'list' ? null : 'list')">{{ isStep ? '无' : listName }}</button>
            <!-- 所属清单：原版方式，直接在卡片下方展开（不是弹层） -->
            <div v-if="popup === 'list' && !isStep" class="card-inline">
              <div class="tag-search">
                <input v-model="listSearch" placeholder="搜索或新建清单" @keydown.enter.prevent="addList" />
                <button class="add-mini" :disabled="!listSearch.trim()" @click="addList">添加</button>
              </div>
              <div class="tag-pop-list">
                <button class="pop-item" @click="setList(null)">
                  <span class="tag-dot" style="background: transparent" />
                  <span class="tag-name">无清单</span>
                  <span class="choice-dot" :class="{ on: !todo.listId }"><Icon v-if="!todo.listId" name="check" :size="11" /></span>
                </button>
                <button v-for="l in listsFiltered" :key="l.id" class="pop-item" @click="setList(l.id)">
                  <span class="tag-dot" :style="{ background: l.color }" />
                  <span class="tag-name">{{ l.name }}</span>
                  <span class="choice-dot" :class="{ on: todo.listId === l.id }"><Icon v-if="todo.listId === l.id" name="check" :size="11" /></span>
                </button>
                <p v-if="!listsFiltered.length" class="pop-empty">没有匹配的清单，可在上方创建</p>
              </div>
            </div>
          </div>
        </div>
      </div>

      <footer class="foot">
        <span v-if="savedAt">已保存 {{ savedAt }}</span>
        <span v-else-if="saving">保存中…</span>
        <span>创建时间 {{ todo.createdAt.slice(0, 16).replace('T', ' ') }}</span>
        <span v-if="todo.completedAt">完成时间 {{ todo.completedAt.slice(0, 16).replace('T', ' ') }}</span>
      </footer>
    </div>
  </div>

  <!-- 原版风格日期/时间选择弹窗（本次更新） -->
  <DateTimePickDialog
    v-if="dueDlgOpen"
    mode="date"
    range
    title="安排日期"
    :initial-date="todo.dueDate"
    :initial-end-date="todo.dueEndDate"
    @confirm="onDueConfirm"
    @clear="onDueClear"
    @close="dueDlgOpen = false"
  />
  <DateTimePickDialog
    v-if="remindDlgOpen"
    mode="datetime"
    title="设置提醒"
    :initial-date="todo.remindAt?.slice(0, 10) ?? ''"
    :initial-time="todo.remindAt?.slice(11, 16) ?? ''"
    @confirm="onRemindConfirm"
    @clear="onRemindClear"
    @close="remindDlgOpen = false"
  />
  <DateTimePickDialog
    v-if="customDateDlg"
    :key="customDateDlg"
    mode="date"
    :title="customDateDlg === 'start' ? '选择开始日期' : '选择结束日期'"
    :initial-date="customDateDlg === 'start' ? customDraft.start : customDraft.end"
    @confirm="onCustomDateConfirm"
    @close="customDateDlg = ''"
  />
  </Teleport>
</template>

<style scoped>
.scrim {
  position: absolute;
  inset: 0;
  z-index: 64;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgb(0 0 0 / 32%);
}

/* 不用 transform 居中：transform 会把内部 fixed 弹层的坐标系劫持到弹窗上，导致弹层跑偏 */
.dialog {
  position: relative;
  display: flex;
  flex-direction: column;
  width: min(520px, calc(100% - 32px));
  max-height: calc(100% - 48px);
  border: 1px solid var(--line);
  border-radius: calc(12px * var(--scale));
  background: var(--surface-raised);
  box-shadow: 0 calc(20px * var(--scale)) calc(56px * var(--scale)) var(--shadow);
}

.head {
  display: flex;
  flex: none;
  align-items: flex-start;
  justify-content: space-between;
  padding: calc(14px * var(--scale)) calc(16px * var(--scale)) calc(4px * var(--scale));
}

.title {
  margin: 0;
  color: var(--text-1);
  font-size: calc(14px * var(--scale));
  font-weight: 700;
}

.from {
  margin: calc(4px * var(--scale)) 0 0;
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
}

.sub {
  margin: calc(4px * var(--scale)) 0 0;
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
}

.close {
  display: grid;
  place-items: center;
  width: calc(26px * var(--scale));
  height: calc(26px * var(--scale));
  border-radius: calc(7px * var(--scale));
  color: var(--text-3);
}

.close:hover {
  background: var(--hover);
  color: var(--text-1);
}

.body {
  flex: 1;
  min-height: 0;
  padding: calc(6px * var(--scale)) calc(16px * var(--scale));
  overflow-y: auto;
}

.field {
  margin-bottom: calc(12px * var(--scale));
}

.field-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: calc(5px * var(--scale));
}

.field-head label {
  color: var(--text-2);
  font-size: calc(11.5px * var(--scale));
  font-weight: 550;
}

.counter {
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
}

.text,
.notes {
  width: 100%;
  padding: calc(7px * var(--scale)) calc(10px * var(--scale));
  border: 1px solid var(--input-border);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: calc(12.5px * var(--scale));
}

.text:focus,
.notes:focus {
  outline: 0;
  border-color: var(--accent);
}

.notes {
  min-height: calc(96px * var(--scale));
  resize: vertical;
  line-height: 1.6;
}

.step-row {
  display: flex;
  align-items: center;
  gap: calc(7px * var(--scale));
  min-height: calc(28px * var(--scale));
}

.step-circle {
  display: grid;
  place-items: center;
  flex: none;
  width: calc(14px * var(--scale));
  height: calc(14px * var(--scale));
  border: 1.5px solid var(--text-3);
  border-radius: 50%;
}

.step-circle.checked {
  border-color: var(--accent);
  background: var(--accent);
}

.step-title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
  text-overflow: ellipsis;
  white-space: nowrap;
}

.step-title.done {
  color: var(--text-3);
  text-decoration: line-through;
}

.step-remove {
  display: grid;
  place-items: center;
  width: calc(20px * var(--scale));
  height: calc(20px * var(--scale));
  border-radius: calc(5px * var(--scale));
  color: var(--text-3);
}

.step-remove:hover {
  background: var(--danger-tint);
  color: var(--danger);
}

.step-add {
  display: flex;
  align-items: center;
  gap: calc(6px * var(--scale));
}

.add-btn {
  flex: none;
  height: calc(26px * var(--scale));
  padding: 0 calc(10px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.add-btn:hover:not(:disabled) {
  background: var(--hover);
  color: var(--text-1);
}

.add-btn:disabled {
  opacity: 0.45;
}

/* 属性卡 */
.cards {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: calc(8px * var(--scale));
}

.card {
  position: relative;
  padding: calc(7px * var(--scale)) calc(9px * var(--scale));
  border: 1px solid color-mix(in srgb, var(--line) 80%, transparent);
  border-radius: calc(9px * var(--scale));
  cursor: pointer;
}

.card.wide {
  grid-column: span 2;
}

.card:hover {
  border-color: var(--accent);
}

.card-label {
  display: flex;
  align-items: center;
  gap: calc(4px * var(--scale));
  margin: 0 0 calc(3px * var(--scale));
  color: var(--text-3);
  font-size: calc(10px * var(--scale));
}

.card-value {
  display: flex;
  align-items: center;
  gap: calc(4px * var(--scale));
  width: 100%;
  overflow: hidden;
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
  font-weight: 550;
  text-align: left;
}

.card-value:disabled {
  color: var(--text-1);
  cursor: default;
}

.dot {
  flex: none;
  width: calc(7px * var(--scale));
  height: calc(7px * var(--scale));
  border-radius: 50%;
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

/* 弹层（原版样式：出现在卡片上方，选中行高亮 + 勾选） */
.pop {
  position: absolute;
  z-index: 30;
  min-width: calc(190px * var(--scale));
  padding: calc(4px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(10px * var(--scale));
  background: var(--raised);
  box-shadow: 0 calc(10px * var(--scale)) calc(24px * var(--scale)) var(--shadow);
}

.pop.wide {
  width: min(280px, calc(100vw - 80px));
}

.pop-item {
  display: flex;
  align-items: center;
  gap: calc(6px * var(--scale));
  width: 100%;
  min-height: calc(34px * var(--scale));
  padding: calc(4px * var(--scale)) calc(8px * var(--scale));
  border-radius: calc(7px * var(--scale));
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
  text-align: left;
}

.pop-item:hover {
  background: var(--hover);
}

.pop-item.on {
  background: var(--tint-16);
}

/* 未开放的自定义重复：灰置、不可点 */
.pop-item:disabled {
  color: var(--text-3);
  cursor: default;
}

.pop-item:disabled:hover {
  background: none;
}

.pop-name {
  font-weight: 600;
}

.pop-hint {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
  text-overflow: ellipsis;
  white-space: nowrap;
}

.pop-check {
  color: var(--accent-strong);
}

.pop-foot {
  display: flex;
  justify-content: flex-end;
  gap: calc(8px * var(--scale));
  margin-top: calc(6px * var(--scale));
}

/* 自定义重复表单（J-02） */
.custom-form {
  margin-top: calc(6px * var(--scale));
  padding: calc(8px * var(--scale));
  border-top: 1px solid var(--line);
}

.custom-line {
  display: flex;
  align-items: center;
  gap: calc(6px * var(--scale));
  margin-bottom: calc(6px * var(--scale));
}

.custom-label {
  flex: none;
  width: calc(30px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.custom-select,
.custom-num,
.custom-date {
  height: calc(24px * var(--scale));
  padding: 0 calc(4px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(6px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: calc(11px * var(--scale));
}

.custom-select {
  flex: 1;
}

.custom-num {
  width: calc(46px * var(--scale));
}

.custom-date {
  flex: 1;
  min-width: 0;
  cursor: pointer;
  text-align: left;
  overflow: hidden;
  white-space: nowrap;
}

.custom-week {
  display: flex;
  gap: calc(4px * var(--scale));
}

.week-chip {
  display: grid;
  place-items: center;
  width: calc(24px * var(--scale));
  height: calc(24px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(6px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.week-chip.on {
  border-color: color-mix(in srgb, var(--accent) 45%, transparent);
  background: var(--tint-11);
  color: var(--accent-strong);
}

.custom-check {
  display: flex;
  align-items: center;
  gap: calc(4px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.custom-preview {
  margin-top: calc(4px * var(--scale));
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
  line-height: 1.5;
}

.btn {
  height: calc(26px * var(--scale));
  padding: 0 calc(12px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-1);
  font-size: calc(11.5px * var(--scale));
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

/* 日历弹层（安排日期/提醒共用） */
.cal {
  margin-bottom: calc(6px * var(--scale));
}

.cal-head {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: calc(8px * var(--scale));
  margin-bottom: calc(4px * var(--scale));
}

.cal-month {
  min-width: calc(80px * var(--scale));
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
  font-weight: 650;
  text-align: center;
}

.cal-nav {
  display: grid;
  place-items: center;
  width: calc(20px * var(--scale));
  height: calc(20px * var(--scale));
  border-radius: calc(5px * var(--scale));
  color: var(--text-2);
}

.cal-nav:hover {
  background: var(--hover);
  color: var(--text-1);
}

.cal-week {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  margin-bottom: calc(2px * var(--scale));
  color: var(--text-3);
  font-size: calc(10px * var(--scale));
  text-align: center;
}

.cal-days {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  gap: calc(2px * var(--scale));
}

.cal-day {
  display: grid;
  place-items: center;
  height: calc(24px * var(--scale));
  border-radius: calc(6px * var(--scale));
  color: var(--text-1);
  font-size: calc(11px * var(--scale));
}

.cal-day:hover:not(:disabled) {
  background: var(--tint-10);
}

.cal-day.picked {
  background: var(--accent);
  color: #ffffff;
  font-weight: 650;
}

.cal-day:disabled {
  color: transparent;
  cursor: default;
}

.due-range-hint {
  margin: 4px 0;
  color: var(--accent-strong);
  font-size: 10.5px;
}

.cal-day.inrange {
  background: color-mix(in srgb, var(--accent) 18%, transparent);
  color: var(--accent-strong);
}

.back-today {
  width: 100%;
  min-height: calc(24px * var(--scale));
  margin-top: calc(4px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(6px * var(--scale));
  color: var(--text-2);
  font-size: calc(10.5px * var(--scale));
}

.back-today:hover {
  background: var(--hover);
  color: var(--text-1);
}

.card-inline {
  margin-top: 6px;
  padding: calc(7px * var(--scale)) calc(9px * var(--scale));
  border: 1px solid color-mix(in srgb, var(--accent) 55%, transparent);
  border-radius: calc(9px * var(--scale));
  background: color-mix(in srgb, var(--accent) 6%, var(--surface-panel));
}

.card-inline .tag-search {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 6px;
}

.card-inline .tag-search input {
  flex: 1;
  min-width: 0;
  height: 28px;
  padding: 0 10px;
  border: 1px solid var(--input-border);
  border-radius: calc(7px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
}

.card-inline .add-mini {
  flex: none;
  height: 28px;
  padding: 0 12px;
  border: 0;
  border-radius: calc(7px * var(--scale));
  background: var(--accent);
  color: var(--on-accent);
  font-size: 11.5px;
}

.card-inline .add-mini:disabled {
  opacity: 0.5;
}

.card-inline .manage-link {
  margin-top: 6px;
  color: var(--accent-strong);
  font-size: 11.5px;
  text-decoration: underline;
}

.card-inline .pop-empty {
  margin: 6px 0;
  color: var(--text-3);
  font-size: 11px;
}

.card-value.as-text {
  color: var(--text-1);
  font-weight: 400;
  letter-spacing: 0.5px;
}

/* 每个标签+分隔符整体折行，分隔符不会单独掉到下一行 */
.card-value .tag-chip {
  display: inline-block;
  white-space: nowrap;
}

.tag-pop-list {
  max-height: 240px;
  margin-top: 2px;
  overflow-y: auto;
}

.pop-item .tag-dot {
  flex: none;
  width: 10px;
  height: 10px;
  border-radius: 999px;
}

.pop-item .tag-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  text-align: left;
}

.pop-item .choice-dot {
  flex: none;
}

.clear {
  color: var(--text-3);
}

.clear:hover {
  color: var(--danger);
}

/* 提醒专属 */
.remind-quick {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: calc(4px * var(--scale));
  margin-bottom: calc(6px * var(--scale));
}

.quick {
  height: calc(26px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-2);
  font-size: calc(10.5px * var(--scale));
}

.quick:hover {
  background: var(--hover);
  color: var(--text-1);
}

.remind-row {
  display: flex;
  align-items: center;
  gap: calc(8px * var(--scale));
  margin-bottom: calc(6px * var(--scale));
}

.remind-check {
  display: flex;
  align-items: center;
  gap: calc(4px * var(--scale));
  color: var(--text-2);
  font-size: calc(10.5px * var(--scale));
}

.time-pick {
  display: flex;
  align-items: center;
  gap: 4px;
}

.time-select {
  height: calc(26px * var(--scale));
  padding: 0 4px;
  border: 1px solid var(--input-border);
  border-radius: calc(6px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: calc(11.5px * var(--scale));
}

.time-select:focus {
  outline: 0;
  border-color: var(--accent);
}

.time-colon {
  color: var(--text-3);
}

.time-input {
  height: calc(26px * var(--scale));
  padding: 0 calc(6px * var(--scale));
  border: 1px solid var(--input-border);
  border-radius: calc(6px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: calc(11.5px * var(--scale));
}

.big-btn {
  width: 100%;
  height: calc(30px * var(--scale));
  border: 0;
  border-radius: calc(8px * var(--scale));
  background: var(--accent);
  color: #ffffff;
  font-size: calc(12px * var(--scale));
  font-weight: 600;
}

.big-btn:hover {
  background: color-mix(in srgb, var(--accent) 88%, #000000);
}

/* 标签弹层 */
.tag-search {
  display: flex;
  align-items: center;
  gap: calc(6px * var(--scale));
  margin-bottom: calc(6px * var(--scale));
}

.tag-search input {
  flex: 1;
  min-width: 0;
  height: calc(26px * var(--scale));
  padding: 0 calc(8px * var(--scale));
  border: 1px solid var(--input-border);
  border-radius: calc(7px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: calc(11.5px * var(--scale));
}

.tag-search input:focus {
  outline: 0;
  border-color: var(--accent);
}

.add-mini {
  flex: none;
  height: calc(26px * var(--scale));
  padding: 0 calc(10px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.add-mini:hover:not(:disabled) {
  background: var(--hover);
  color: var(--text-1);
}

.add-mini:disabled {
  opacity: 0.45;
}

.choice-dot {
  display: grid;
  place-items: center;
  flex: none;
  width: calc(14px * var(--scale));
  height: calc(14px * var(--scale));
  border: 1px solid var(--line-strong);
  border-radius: calc(4px * var(--scale));
  color: var(--accent-strong);
}

.choice-dot.on {
  border-color: var(--accent);
}

.manage-link {
  width: 100%;
  min-height: calc(26px * var(--scale));
  margin-top: calc(4px * var(--scale));
  border-top: 1px solid color-mix(in srgb, var(--line) 60%, transparent);
  color: var(--accent-strong);
  font-size: calc(11px * var(--scale));
  text-align: left;
}

.manage-link:hover {
  color: var(--accent);
}

.pop-empty {
  margin: 0;
  padding: calc(6px * var(--scale)) calc(8px * var(--scale));
  color: var(--text-3);
  font-size: calc(11px * var(--scale));
}

/* 底部 */
.foot {
  display: flex;
  flex: none;
  gap: calc(12px * var(--scale));
  padding: calc(8px * var(--scale)) calc(16px * var(--scale));
  border-top: 1px solid color-mix(in srgb, var(--line) 60%, transparent);
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
}
</style>
