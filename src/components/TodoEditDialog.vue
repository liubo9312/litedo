

function confirmClearRemind() {
  remindClearConfirm.value = false
  clearRemind()
  applyRemind()
}<script setup lang="ts">
// 编辑待办弹窗（G-01）：右键“编辑详情”、双击标题、四象限 ＋ 都打开它。
// 弹层照原版：优先级带说明和勾选；安排日期/提醒用整月日历选日期（提醒含时分和提前快捷）；
// 重复是选项列表（规则暂只保存展示，生成引擎后续版本）；标签带搜索和“管理标签”入口。
// 改动自动保存（底部“已保存 HH:mm:ss”），Ctrl+5 手动保存；底部还显示创建时间。
// 编辑子任务时：标题变“编辑子任务”，显示“来自：父待办名”，所属清单跟随父待办不可选。
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { api, messageOf } from '../lib/api'
import { addDays, monthStart, todayString, weekdayIndex } from '../lib/date'
import { isLegalWorkday } from '../lib/holidays'
import type { Step, Todo } from '../types'
import { useCollections } from '../stores/collections'
import { useUi } from '../stores/ui'
import { titleToPlain } from '../lib/titleFormat'
import Icon from './Icon.vue'

const props = defineProps<{ todo: Todo; parentId?: string | null }>()
const emit = defineEmits<{ close: [] }>()

const collections = useCollections()
const ui = useUi()

const todo = ref<Todo>(JSON.parse(JSON.stringify(props.todo)))
// E-10：标题带格式时，编辑框里显示纯文本；没动过文字就保留原格式
let rawTitleHtml = todo.value.title
todo.value.title = titleToPlain(todo.value.title)
const savedAt = ref('')
const saving = ref(false)
const newStep = ref('')
const popup = ref<'priority' | 'due' | 'remind' | 'repeat' | 'tags' | null>(null)
const popStyle = ref<Record<string, string>>({})

/** 编辑的是子任务（存在父待办的 steps_json 里）：保存走父待办，所属清单跟随父待办 */
const isStep = computed(() => !!props.parentId)
const parentName = ref('')

const dueDate = computed({
  get: () => todo.value.dueDate ?? '',
  set: (value: string) => {
    todo.value.dueDate = value || null
    queueSave()
  },
})

const remindDate = ref(todo.value.remindAt?.slice(0, 10) ?? '')
const remindClearConfirm = ref(false)
const remindTime = ref(todo.value.remindAt?.slice(11, 16) ?? '')
const remindWithTime = ref(!!todo.value.remindAt?.slice(11, 16))
// 时间选择器（本次更新）：时/分下拉，替代手填
const remindHour = computed({
  get: () => (remindTime.value.slice(0, 2) || '09'),
  set: (v: string) => {
    remindTime.value = v + ':' + (remindTime.value.slice(3, 5) || '00')
  },
})
const remindMinute = computed({
  get: () => (remindTime.value.slice(3, 5) || '00'),
  set: (v: string) => {
    remindTime.value = (remindTime.value.slice(0, 2) || '09') + ':' + v
  },
})
watch(remindWithTime, (v) => {
  // 默认时分以当前时间为准（本次更新）
  if (v && !remindTime.value) {
    const n = new Date()
    const pad = (x: number) => String(x).padStart(2, '0')
    remindTime.value = pad(n.getHours()) + ':' + pad(n.getMinutes())
  }
})
const HOUR_OPTIONS = Array.from({ length: 24 }, (_, i) => String(i).padStart(2, '0'))
const MINUTE_OPTIONS = Array.from({ length: 60 }, (_, i) => String(i).padStart(2, '0'))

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

/** 日期弹层的月历（照原版：月份标题 + ‹ › + 一~日 表头 + 日期格） */
const calMonth = ref(todayString().slice(0, 8) + '01')
const WEEK_HEADERS = ['一', '二', '三', '四', '五', '六', '日']
const calDays = computed(() => {
  const first = monthStart(calMonth.value)
  const lead = weekdayIndex(first)
  const daysIn = new Date(Number(first.slice(0, 4)), Number(first.slice(5, 7)), 0).getDate()
  const cells: (string | null)[] = Array(lead).fill(null)
  for (let d = 1; d <= daysIn; d++) cells.push(`${first.slice(0, 8)}${String(d).padStart(2, '0')}`)
  while (cells.length % 7 !== 0) cells.push(null)
  return cells
})
const calMonthLabel = computed(() => `${Number(calMonth.value.slice(0, 4))}年${Number(calMonth.value.slice(5, 7))}月`)

function calShift(months: number) {
  calMonth.value = addMonthsStr(calMonth.value, months)
}

function addMonthsStr(day: string, months: number): string {
  const d = new Date(Number(day.slice(0, 4)), Number(day.slice(5, 7)) - 1 + months, 1)
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-01`
}

function calPick(day: string) {
  if (popup.value === 'due') dueDate.value = day
  else remindDate.value = day
}

function quickToday() {
  if (popup.value === 'due') dueDate.value = todayString()
  else remindDate.value = todayString()
}

function quickAdvance(days: number) {
  remindDate.value = addDays(todayString(), days)
}

function tagOn(tagId: string): boolean {
  return todo.value.tags.some((t) => t.id === tagId)
}

const tagsFiltered = computed(() => {
  const q = tagSearch.value.trim()
  return q ? collections.tags.filter((t) => t.name.includes(q)) : collections.tags
})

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

function applyRemind() {
  if (remindDate.value && remindTime.value) {
    todo.value.remindAt = `${remindDate.value} ${remindTime.value}`
  } else if (remindDate.value) {
    todo.value.remindAt = `${remindDate.value} 09:00`
    remindTime.value = '09:00'
  } else {
    todo.value.remindAt = null
  }
  queueSave()
  popup.value = null
}

function clearRemind() {
  remindDate.value = ''
  remindTime.value = ''
  remindWithTime.value = false
  todo.value.remindAt = null
  queueSave()
  popup.value = null
}

function clearDue() {
  todo.value.dueDate = null
  queueSave()
  popup.value = null
}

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
function openPop(name: 'priority' | 'due' | 'remind' | 'repeat' | 'tags', event: MouseEvent) {
  if (popup.value === name) {
    popup.value = null
    return
  }
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
  const width = name === 'priority' ? 190 : 280
  // 水平居中在整个编辑弹窗上（与原版一致），两端不超出窗口
  const dlg = (event.currentTarget as HTMLElement).closest('.dialog')
  const cx = dlg ? dlg.getBoundingClientRect().left + dlg.getBoundingClientRect().width / 2 : rect.left + rect.width / 2
  const left = Math.max(8, Math.min(cx - width / 2, window.innerWidth - width - 8))
  popStyle.value = { left: `${left}px`, bottom: `${window.innerHeight - rect.top + 6}px`, width: `${width}px` }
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
  <Teleport to="#litedo-panel">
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
            <button class="card-value" @click="openPop('due', $event)">{{ todo.dueDate ? dueDate : '待安排' }}</button>
            <div v-if="popup === 'due'" class="pop up wide" :style="popStyle">
              <div class="cal">
                <div class="cal-head">
                  <button class="cal-nav" @click="calShift(-1)"><Icon name="chevron-left" :size="12" /></button>
                  <span class="cal-month">{{ calMonthLabel }}</span>
                  <button class="cal-nav" @click="calShift(1)"><Icon name="chevron-right" :size="12" /></button>
                </div>
                <div class="cal-week">
                  <span v-for="w in WEEK_HEADERS" :key="w">{{ w }}</span>
                </div>
                <div class="cal-days">
                  <button v-for="(day, i) in calDays" :key="i" class="cal-day" :class="{ picked: day && day === calSelected, out: !day }" :disabled="!day" @click="calPick(day!)">
                    <template v-if="day">{{ Number(day.slice(8, 10)) }}</template>
                  </button>
                </div>
                <button class="back-today" @click="quickToday">归到今天</button>
              </div>
              <button class="pop-item clear" @click="clearDue">清除安排</button>
            </div>
          </div>

          <!-- 提醒 -->
          <div class="card">
            <p class="card-label"><Icon name="bell" :size="12" />提醒</p>
            <button class="card-value" @click="openPop('remind', $event)">{{ todo.remindAt ? todo.remindAt.slice(11, 16) : '未设置' }}</button>
            <div v-if="popup === 'remind'" class="pop up wide" :style="popStyle">
              <div class="cal">
                <div class="cal-head">
                  <button class="cal-nav" @click="calShift(-1)"><Icon name="chevron-left" :size="12" /></button>
                  <span class="cal-month">{{ calMonthLabel }}</span>
                  <button class="cal-nav" @click="calShift(1)"><Icon name="chevron-right" :size="12" /></button>
                </div>
                <div class="cal-week">
                  <span v-for="w in WEEK_HEADERS" :key="w">{{ w }}</span>
                </div>
                <div class="cal-days">
                  <button v-for="(day, i) in calDays" :key="i" class="cal-day" :class="{ picked: day && day === remindDate, out: !day }" :disabled="!day" @click="remindDate = day!">
                    <template v-if="day">{{ Number(day.slice(8, 10)) }}</template>
                  </button>
                </div>
              </div>
              <div class="remind-quick">
                <button class="quick" @click="quickToday">当天</button>
                <button class="quick" @click="quickAdvance(1)">提前1天</button>
                <button class="quick" @click="quickAdvance(2)">提前2天</button>
                <button v-if="!remindClearConfirm" class="quick" @click="remindClearConfirm = true">清除</button>
                <button v-else class="quick confirm-clear" @click="confirmClearRemind">确认清除提醒</button>
              </div>
              <div class="remind-row">
                <label class="remind-check"><input v-model="remindWithTime" type="checkbox" />选择时分</label>
                <div v-if="remindWithTime" class="time-pick">
                  <select v-model="remindHour" class="time-select" aria-label="时">
                    <option v-for="h in HOUR_OPTIONS" :key="h" :value="h">{{ h }}</option>
                  </select>
                  <span class="time-colon">:</span>
                  <select v-model="remindMinute" class="time-select" aria-label="分">
                    <option v-for="m in MINUTE_OPTIONS" :key="m" :value="m">{{ m }}</option>
                  </select>
                </div>
              </div>
              <button class="big-btn" @click="applyRemind">设置提醒</button>
            </div>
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
                  <input v-model="customDraft.start" type="date" class="custom-date" />
                  <input v-model="customDraft.end" type="date" class="custom-date" />
                </div>
                <label class="custom-check"><input v-model="customDraft.skipRest" type="checkbox" />跳过法定休息日</label>
                <div v-if="customPreview().length" class="custom-preview">接下来：{{ customPreview().join('、') }}</div>
                <div class="pop-foot">
                  <button class="btn" @click="customOpen = false; repeatRule = todo.value.repeatRule ?? ''">取消</button>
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
            <button class="card-value" @click="openPop('tags', $event)">
              <template v-if="todo.tags.length">
                <span v-for="tag in todo.tags" :key="tag.id" class="tag" :style="{ borderColor: tag.color, color: tag.color }">{{ tag.name }}</span>
              </template>
              <template v-else>未设置</template>
            </button>
            <div v-if="popup === 'tags'" class="pop up wide" :style="popStyle">
              <div class="tag-search">
                <input v-model="tagSearch" placeholder="搜索或选择标签" />
                <button class="add-mini" :disabled="!tagSearch.trim()" @click="void ui.perform(() => api.tags.create(tagSearch.trim()))">添加</button>
              </div>
              <p v-if="!collections.tags.length" class="pop-empty">还没有标签，可在上方添加</p>
              <button v-for="tag in tagsFiltered" :key="tag.id" class="pop-item" @click="toggleTag(tag.id)">
                <span class="choice-dot" :class="{ on: tagOn(tag.id) }"><Icon v-if="tagOn(tag.id)" name="check" :size="11" /></span>
                <span class="tag" :style="{ borderColor: tag.color, color: tag.color }">{{ tag.name }}</span>
              </button>
              <button class="manage-link" @click="openManager">管理标签</button>
            </div>
          </div>

          <!-- 所属清单 -->
          <div class="card wide">
            <p class="card-label"><Icon name="book" :size="12" />所属清单<template v-if="isStep">（跟随父待办）</template></p>
            <button class="card-value" :disabled="isStep" @click="!isStep && (popup = popup === 'list' ? null : 'list')">{{ isStep ? '无' : listName }}</button>
            <div v-if="popup === 'list' && !isStep" class="pop up">
              <button class="pop-item" @click="setList(null)">无清单</button>
              <button v-for="list in collections.lists" :key="list.id" class="pop-item" @click="setList(list.id)">{{ list.name }}</button>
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
  position: fixed;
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
