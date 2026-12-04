<script setup lang="ts">
// 一行待办（TD-09），结构和尺寸照原版：
// 三列网格：完成圈 16、标题、右侧信息；展开箭头单独贴在最左边。
// 标题最多折两行；标签和提醒时间排在标题下面那一行。
// 子任务（TD-25）用同一个组件按层级缩进显示。
import { computed, ref } from 'vue'
import type { Step, Todo } from '../types'
import { dueLabel, isOverdue, timeOf } from '../lib/date'
import { renderTitle, sanitizeTitleHtml, titleToPlain } from '../lib/titleFormat'
import { api } from '../lib/api'
import { useSettings } from '../stores/settings'
import { useTodos } from '../stores/todos'
import { useUi } from '../stores/ui'
import Icon from './Icon.vue'
import { stepDragId, stepDragParentId, stepOverId, stepDragStart, stepDragStop } from '../lib/stepDrag'

const props = withDefaults(
  defineProps<{
    todo: Todo
    /** 序号，不带末尾的点；关闭序号或子任务取不到时为空 */
    number?: string | null
    /** 这一行是哪条待办的子任务；为空表示它自己就是待办 */
    rootId?: string | null
    /** 子任务的层级，顶层待办是 0 */
    level?: number
    trash?: boolean
    /** 拖动排序时，别的行悬到这一行上面（显示插入线） */
    dropBefore?: boolean
    /** 这一行正在被拖 */
    dragging?: boolean
    /** 直接父的 id（子任务行用，本次更新）：同级子任务之间可拖动排序 */
    parentId?: string | null
  }>(),
  { number: null, rootId: null, level: 0, trash: false, dropBefore: false, dragging: false, parentId: null },
)

/**
 * 拖动排序（F-05）：顶层待办的事件发给列表处理；
 * 子任务（本次更新）在组件内自行排序同级兄弟，排好后向上 emit steps-update 落库。
 */
const emit = defineEmits<{
  dragstart: [e: DragEvent]
  dragover: [e: DragEvent]
  drop: [e: DragEvent]
  dragend: []
  'steps-update': [parentId: string, steps: Step[]]
}>()

const todos = useTodos()

// ---- 子任务拖拽排序（本次更新）：同级子任务之间按住拖动调整先后 ----

function onDragStart(event: DragEvent) {
  if (props.trash) return
  if (isStep.value) {
    stepDragStart(props.todo.id, props.parentId ?? null)
    event.dataTransfer?.setData('text/plain', props.todo.id)
    if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move'
    return
  }
  if (props.todo.done) {
    event.preventDefault()
    return
  }
  emit('dragstart', event)
}

function onDragOver(event: DragEvent) {
  if (props.trash || props.todo.done) return
  if (isStep.value) {
    // 只接受同父兄弟之间的排序拖动；悬停在自己（含自己的子任务区）不显禁用
    if (!stepDragId.value || stepDragParentId.value !== (props.parentId ?? null)) return
    event.preventDefault()
    event.stopPropagation()
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
    stepOverId.value = stepDragId.value === props.todo.id ? null : props.todo.id
    return
  }
  // 子任务拖动悬到顶层行上：允许悬停（不显禁用），落下去无操作
  if (stepDragId.value) {
    event.preventDefault()
    event.stopPropagation()
    return
  }
  emit('dragover', event)
}

function onDrop(event: DragEvent) {
  if (props.trash || props.todo.done) return
  if (isStep.value) {
    if (!stepDragId.value || stepDragParentId.value !== (props.parentId ?? null)) return
    if (stepDragId.value === props.todo.id) { stepDragStop(); return }
    event.preventDefault()
    event.stopPropagation()
    const steps = [...props.todo.steps]
    const from = steps.findIndex((s) => s.id === stepDragId.value)
    const to = steps.findIndex((s) => s.id === props.todo.id)
    if (from < 0 || to < 0) { stepDragStop(); return }
    const [moved] = steps.splice(from, 1)
    steps.splice(to, 0, moved)
    stepDragStop()
    emit('steps-update', props.todo.id, steps)
    return
  }
  if (stepDragId.value) {
    stepDragStop()
    return
  }
  emit('drop', event)
}

function onDragEnd() {
  if (isStep.value) {
    stepDragStop()
    return
  }
  emit('dragend')
}

function onChildStepsUpdate(childId: string, steps: Step[]) {
  // 子任务的下级顺序变化：写回我对应的直接子任务，并继续向上传到视图
  if (!props.todo.steps.some((s) => s.id === childId)) return
  const newSteps = props.todo.steps.map((s) => (s.id === childId ? { ...s, children: steps } : s))
  emit('steps-update', props.parentId ?? props.todo.id, newSteps)
}

// ---- E-10 标题文字格式：选中标题里的文字 → 右键 → 加粗/倾斜/下划线/颜色 ----
const fmtMenu = ref<{ x: number; y: number; todo: Todo } | null>(null)
let titleEl: HTMLElement | null = null

function onTitleContextmenu(event: MouseEvent, todo: Todo) {
  const el = event.currentTarget as HTMLElement
  const sel = window.getSelection()
  if (!sel || sel.isCollapsed || !el.contains(sel.anchorNode)) return // 没选中文字 → 走行菜单
  event.preventDefault()
  event.stopPropagation()
  titleEl = el
  fmtMenu.value = { x: event.clientX, y: event.clientY, todo }
}

function closeFmtMenu() {
  fmtMenu.value = null
  titleEl = null
}

function applyTitleFormat(tag: 'b' | 'i' | 'u' | 'span', color?: string) {
  const fm = fmtMenu.value
  if (!fm || !titleEl) return closeFmtMenu()
  const sel = window.getSelection()
  if (!sel || sel.rangeCount === 0 || sel.isCollapsed) return closeFmtMenu()
  const range = sel.getRangeAt(0)
  const el = document.createElement(tag)
  if (tag === 'span' && color) el.style.color = color
  try {
    el.appendChild(range.extractContents())
    range.insertNode(el)
  } catch {
    return closeFmtMenu()
  }
  // 标题整体清洗后保存
  const clean = sanitizeTitleHtml(titleEl.innerHTML)
  fmtMenu.todo.title = clean
  closeFmtMenu()
  window.getSelection()?.removeAllRanges()
  void api.todos.update(fm.todo.id, { title: clean })
}
const settings = useSettings()
const ui = useUi()

const expanded = ref(true)
const isStep = computed(() => props.rootId !== null)
const hasSteps = computed(() => props.todo.steps.length > 0)
const todoIsDone = computed(() => props.todo.done)
/** 已完成子任务排到同级末尾（R-06 设置；只改显示顺序，不改存储） */
const orderedSteps = computed(() => {
  if (!settings.current?.doneStepsEnd) return props.todo.steps
  return [...props.todo.steps].sort((a, b) => Number(a.done) - Number(b.done))
})
/** 列表显示详情（F-09）：标题下预览备注 */
const detailPreview = computed(() => {
  if (!settings.current?.showDetails || !props.todo.notes.trim()) return null
  return { text: props.todo.notes, lines: Math.max(1, Math.min(8, settings.current?.detailLines ?? 3)) }
})

/** 右侧的文字：有时间显示时刻，否则显示日期 */
const right = computed(() => {
  const { startTime, dueDate, deletedAt } = props.todo
  if (props.trash && deletedAt) return dueLabel(deletedAt.slice(0, 10))
  if (startTime) return startTime
  return dueDate ? dueLabel(dueDate) : ''
})

const overdue = computed(() => {
  const { dueDate, done } = props.todo
  return !!dueDate && !done && isOverdue(dueDate)
})

const remindTime = computed(() => timeOf(props.todo.remindAt))
const priorityClass = computed(() => ['', 'high', 'medium', 'low'][props.todo.priority] ?? '')
const showNumber = computed(() => settings.numbering && props.number !== null)
/** 进度展示方式（Y-07）：胶囊 / 进度条 / 细环 / 水位 */
const progressStyle = computed(() => settings.current?.progressStyle ?? 'capsule')
const capsuleBg = computed(() => {
  const percent = Math.min(Math.max(displayProgress.value ?? 0, 0), 100)
  return `linear-gradient(90deg, var(--capsule-fill-strong) ${percent}%, var(--capsule-fill) ${percent}%)`
})
/** 右键圆圈的百分比弹层（细环/水位用右键设置；其他样式也支持右键） */
const progressPop = ref(false)
const popValue = ref(0)

function openProgressPop() {
  if (props.trash || todoIsDone.value) return
  popValue.value = displayProgress.value ?? 0
  progressPop.value = true
}

async function applyProgress(value: number) {
  popValue.value = Math.min(Math.max(value, 0), 100)
  if (popValue.value === 100 && !props.todo.done) {
    // 设为 100% 即标记完成（Y-07）
    await ui.perform(() => api.todos.setDone(props.todo.id, true, props.todo.dueDate ?? undefined))
    progressPop.value = false
    return
  }
  await ui.perform(() => api.todos.update(props.todo.id, { progress: popValue.value }))
}

const ringLen = 2 * Math.PI * 8

function closePop() {
  progressPop.value = false
}

/** 实际显示的进度（本次更新）：
 *  有子任务的待办默认按子任务完成情况计算；右键或编辑里手动设置过进度（progress 不为空）则以手动为准。
 *  显示模式：指定待办显示（默认，进度有值才显示）或全部显示（本次更新）。 */
const displayProgress = computed<number | null>(() => {
  const t = props.todo
  const auto = t.steps.length
    ? Math.round((t.steps.filter((s) => s.done).length / t.steps.length) * 100)
    : null
  // 显示状态（本次更新）：0 强制关闭；1 强制开启；NULL 自动——有子任务按子任务算，
  // 否则设过进度（progress 有值）才显示
  if (t.progressState === 0) return null
  const value = t.progress ?? auto
  if (t.progressState === 1) return value ?? 0
  if ((settings.current?.progressMode ?? 'selected') === 'all' && !t.done) return value ?? 0
  return value
})

function toggle() {
  const { id, done } = props.todo
  if (props.rootId) ui.perform(() => todos.setStepDone(props.rootId!, id, !done))
  else ui.perform(() => todos.setDone(props.todo, !done))
}

/** 子任务在列表里的样子：只带它自己有的字段 */
function asTodo(step: Step): Todo {
  return {
    id: step.id,
    title: step.title,
    notes: step.notes,
    done: step.done,
    createdAt: '',
    updatedAt: '',
    completedAt: null,
    dueDate: step.dueDate,
    dueEndDate: null,
    startTime: step.startTime,
    endTime: null,
    remindAt: step.remindAt,
    priority: 0,
    listId: null,
    listName: null,
    pinned: false,
    pinOrder: 0,
    sortOrder: 0,
    progress: step.progress,
    steps: step.children,
    tags: [],
    deletedAt: null,
    progressState: null,
  }
}
</script>

<template>
  <div class="item" :class="{ step: isStep }" :style="{ '--level': level }">
    <div
      class="row"
      :class="{ done: todo.done, overdue, 'drop-before': dropBefore || (isStep && stepOverId === props.todo.id), dragging }"
      :data-id="todo.id"
      :draggable="!trash"
      @contextmenu.prevent="!trash && ui.openMenu($event, todo, rootId ?? undefined)"
      @dragstart="onDragStart"
      @dragover="onDragOver"
      @drop="onDrop"
      @dragend="onDragEnd"
    >
      <button v-if="hasSteps" class="chev" :title="expanded ? '收起子任务' : '展开子任务'" @click="expanded = !expanded">
        <Icon :name="expanded ? 'chevron-down' : 'chevron-right'" :size="12" />
      </button>

      <span class="circle-wrap">
        <svg v-if="progressStyle === 'ring' && displayProgress !== null" class="ring-svg" width="21" height="21" viewBox="0 0 21 21" aria-hidden="true">
          <circle cx="10.5" cy="10.5" r="8" fill="none" stroke="var(--capsule-fill)" stroke-width="1.6" />
          <circle
            cx="10.5" cy="10.5" r="8" fill="none" stroke="var(--accent-strong)" stroke-width="1.6"
            stroke-linecap="round" :stroke-dasharray="`${(displayProgress / 100) * ringLen} ${ringLen}`" transform="rotate(-90 10.5 10.5)"
          />
        </svg>
        <button
          class="circle" :class="{ checked: todo.done, water: progressStyle === 'water' && displayProgress !== null && !todo.done }"
          :disabled="trash" :title="todo.done ? '标为未完成' : '标为已完成'"
          @click="toggle" @contextmenu.prevent.stop="openProgressPop"
        >
          <span v-if="progressStyle === 'water' && displayProgress !== null && !todo.done" class="water-fill" :style="{ height: displayProgress + '%' }" />
          <svg v-if="todo.done" width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="m5.5 12.5 4.2 4.2L18.5 8" />
          </svg>
        </button>
        <div v-if="progressPop" class="progress-pop" @pointerdown.stop @contextmenu.prevent.stop>
          <div class="pop-row">
            <button class="pop-btn" @click="applyProgress(popValue - 5)">−</button>
            <input class="pop-num" type="number" min="0" max="100" :value="popValue" @change="applyProgress(Number(($event.target as HTMLInputElement).value))" />
            <button class="pop-btn" @click="applyProgress(popValue + 5)">＋</button>
          </div>
          <input class="pop-range" type="range" min="0" max="100" :value="popValue" @input="popValue = Number(($event.target as HTMLInputElement).value)" @change="applyProgress(popValue)" />
          <p class="pop-hint">设为 100% 即标记完成</p>
        </div>
      </span>

      <div class="line">
        <span v-if="showNumber" class="num">{{ number }}<template v-if="!isStep">.</template></span>
        <span v-if="todo.priority" class="dot" :class="priorityClass" :title="['', '高优先级', '中优先级', '低优先级'][todo.priority]" />
        <span class="title" :title="titleToPlain(todo.title)" @dblclick="ui.openEditor(todo, rootId ?? undefined)" @contextmenu="onTitleContextmenu($event, todo)" v-html="renderTitle(todo.title)" />
        <span v-if="detailPreview && !trash" class="detail" :style="{ '-webkit-line-clamp': detailPreview.lines }">{{ detailPreview.text }}</span>
        <span v-if="displayProgress !== null && progressStyle === 'capsule'" class="progress" :style="capsuleBg">{{ displayProgress }}%</span>
        <span v-else-if="displayProgress !== null && progressStyle === 'bar'" class="bar" :title="displayProgress + '%'">
          <span class="bar-fill" :style="{ width: displayProgress + '%' }" />
        </span>
      </div>

      <span v-if="!trash" class="side" :class="{ overdue }">{{ right }}</span>
      <span v-else class="side actions">
        <button class="act" title="恢复" @click="ui.perform(() => todos.restore(todo))"><Icon name="restore" :size="14" /></button>
        <button class="act" title="彻底删除" @click="ui.perform(() => todos.purge(todo))"><Icon name="trash" :size="14" /></button>
      </span>

      <div v-if="remindTime || todo.tags.length" class="tags">
        <span v-if="remindTime" class="remind"><Icon name="alarm" :size="14" :stroke="1.65" />{{ remindTime }}</span>
        <span v-for="tag in todo.tags" :key="tag.id" class="chip" :style="{ color: tag.color, borderColor: tag.color }">{{ tag.name }}</span>
      </div>
    </div>

    <template v-if="hasSteps && expanded">
      <TodoRow
        v-for="(step, index) in orderedSteps"
        :key="step.id"
        :todo="asTodo(step)"
        :root-id="rootId ?? todo.id"
        :parent-id="todo.id"
        :level="level + 1"
        :number="number ? `${number}.${index + 1}` : null"
        @steps-update="onChildStepsUpdate"
      />
    </template>
    <!-- E-10 标题格式菜单 -->
    <div v-if="fmtMenu" class="fmt-menu" :style="{ left: `${fmtMenu.x}px`, top: `${fmtMenu.y}px` }" @mousedown.prevent @contextmenu.prevent.stop>
      <button @click="applyTitleFormat('b')"><b>B</b> 加粗</button>
      <button @click="applyTitleFormat('i')"><i>I</i> 倾斜</button>
      <button @click="applyTitleFormat('u')"><u>U</u> 下划线</button>
      <div class="fmt-colors">
        <button v-for="c in ['#d4552e', '#d4a843', '#4a7fb5', '#3f8f8a', '#c9b6f2', '#212730']" :key="c" class="fmt-sw" :style="{ background: c }" :title="c" @click="applyTitleFormat('span', c)" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.item {
  margin: 1px 0;
}

/* 子任务：没有展开箭头，完成圈对齐到父待办标题的起点，每深一层再缩进一点 */
.item.step {
  margin-top: 2px;
}

.item.step .row {
  padding-left: calc((22px + 17px * var(--level)) * var(--scale));
}

/* 拖动排序（F-05）：拖动中的行淡一些；悬停目标的上缘显示插入线 */
.row.dragging {
  opacity: 0.45;
}

.row.drop-before {
  box-shadow: inset 0 calc(2px * var(--scale)) 0 var(--accent);
}

.row {
  position: relative;
  display: grid;
  grid-template-columns: calc(16px * var(--scale)) minmax(0, 1fr) auto;
  column-gap: calc(7px * var(--scale));
  row-gap: 3px;
  align-items: start;
  padding: calc(5px * var(--scale)) calc(8px * var(--scale)) calc(5px * var(--scale)) calc(16px * var(--scale));
  border-radius: var(--r-control);
}

.row:hover {
  background: var(--hover);
}

.chev {
  position: absolute;
  top: calc(4px * var(--scale));
  left: 0;
  display: grid;
  place-items: center start;
  width: calc(12px * var(--scale));
  height: calc(22px * var(--scale));
  color: var(--text-3);
}

button.chev:hover {
  color: var(--accent-strong);
}

/* 完成圈：和标题的第一行居中对齐，描边 1.5（同原版） */
.circle {
  flex: none;
  display: grid;
  place-items: center;
  width: calc(16px * var(--scale));
  height: calc(16px * var(--scale));
  margin-top: max(0px, calc((var(--fs) * 1.45 - 16px * var(--scale)) / 2));
  border: calc(1.5px * var(--scale)) solid var(--line-strong);
  border-radius: 50%;
  background: transparent;
  transition: border-color 0.12s ease, background-color 0.12s ease;
  position: relative;
  overflow: hidden;
}

.item.step .circle {
  width: calc(15px * var(--scale));
  height: calc(15px * var(--scale));
}

.circle:not(:disabled):hover {
  border-color: var(--accent);
}

.circle.checked {
  border-color: var(--completed-check);
  background: var(--completed-check);
}

.circle:disabled {
  cursor: default;
}

.line {
  display: flex;
  align-items: flex-start;
  gap: calc(6px * var(--scale));
  min-width: 0;
  /* 正文随正文字号（Q-03），不随界面字号叠加 */
  font-size: calc(13px * var(--body-scale, 1));
  line-height: 1.45;
}

/* 序号（同原版）：偏橙的深色、加粗，和标题同字号 */
.num {
  flex: none;
  color: color-mix(in srgb, var(--accent-strong) 72%, var(--text-1));
  font-weight: 600;
}

.dot {
  flex: none;
  width: calc(8px * var(--scale));
  height: calc(8px * var(--scale));
  margin-top: calc((var(--fs) * 1.45 - 8px * var(--scale)) / 2);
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

.title {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  color: var(--fc-todo-title);
  font-family: var(--app-font);
  font-weight: 400;
  line-height: inherit;
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  overflow-wrap: anywhere;
}

.item.step .title {
  font-weight: 400;
}

/* 标题后面带进度胶囊时，标题不占满整行，胶囊紧跟在标题后面 */
.line:has(> .progress) > .title {
  flex: 0 1 auto;
}

/* 列表详情预览（F-09）：标题下灰字，行数跟随设置 */
.detail {
  grid-column: 2 / -1;
  margin-top: calc(-2px * var(--scale));
  color: var(--fc-todo-detail);
  font-family: var(--app-font);
  font-size: calc(11px * var(--body-scale, 1));
  line-height: 1.5;
  display: -webkit-box;
  -webkit-box-orient: vertical;
  overflow: hidden;
  -webkit-line-clamp: 3;
  white-space: pre-line;
  text-align: left;
}

.done .title {
  color: var(--fc-done);
  text-decoration: line-through;
  font-weight: 400;
}

/* 进度胶囊：宽 3.8em、高 1.65em，和标题的第一行居中对齐 */
.progress {
  flex: none;
  width: 3.8em;
  height: 1.65em;
  margin-top: calc((var(--fs) * 1.45 - 1.65em) / 2);
  border: 1px solid var(--capsule-border);
  border-radius: 999px;
  color: var(--capsule-ink);
  font-size: var(--fs-meta);
  line-height: 1.65em;
  text-align: center;
  white-space: nowrap;
}

.side {
  height: calc(22px * var(--scale));
  color: var(--fc-date);
  font-family: var(--app-font);
  font-size: calc(10.5px * var(--body-scale, 1));
  font-weight: 500;
  line-height: calc(18px * var(--scale));
  text-align: right;
  white-space: nowrap;
}

.side.overdue {
  color: var(--danger);
  font-weight: 750;
}

.done .side {
  color: var(--completed-meta);
}

.side.actions {
  display: flex;
  gap: 2px;
}

.act {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  border-radius: 6px;
  color: var(--text-2);
}

.act:hover {
  background: var(--tint-16);
  color: var(--accent-strong);
}

/* 标签行（同原版）：从标题那一列开始，字 9 号，单个标签最宽 64 */
.tags {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  grid-column: 2 / -1;
  gap: calc(6px * var(--scale));
  min-width: 0;
  margin-top: 3px;
  font-size: calc(9px * var(--body-scale, 1));
  line-height: 1.5;
}

.remind {
  display: inline-flex;
  align-items: center;
  gap: calc(4px * var(--scale));
  color: var(--text-3);
  font-size: calc(11px * var(--scale));
  font-weight: 400;
  line-height: calc(18px * var(--scale));
}

.chip {
  max-width: calc(64px * var(--scale));
  padding: 1px calc(6px * var(--scale));
  border: 1px solid;
  border-radius: 999px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

/* 进度展示方式（Y-07）：细环包住圆圈；水位从底部填充；进度条为细横条；右键弹层设百分比 */
.circle-wrap {
  position: relative;
  display: grid;
  place-items: center;
  flex: none;
  width: calc(21px * var(--scale));
  height: calc(21px * var(--scale));
}

.ring-svg {
  position: absolute;
  inset: 0;
  pointer-events: none;
}

.water-fill {
  position: absolute;
  bottom: 0;
  left: 0;
  right: 0;
  background: var(--accent);
  opacity: 0.55;
}

.bar {
  flex: none;
  width: calc(64px * var(--scale));
  height: calc(5px * var(--scale));
  border-radius: 999px;
  background: var(--capsule-fill);
  overflow: hidden;
}

.bar-fill {
  display: block;
  height: 100%;
  border-radius: 999px;
  background: var(--capsule-fill-strong);
}

.progress-pop {
  position: absolute;
  top: calc(100% + 6px);
  left: 0;
  z-index: 40;
  width: calc(150px * var(--scale));
  padding: calc(8px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(9px * var(--scale));
  background: var(--raised);
  box-shadow: 0 calc(10px * var(--scale)) calc(24px * var(--scale)) var(--shadow);
}

.pop-row {
  display: flex;
  align-items: center;
  gap: calc(6px * var(--scale));
  margin-bottom: calc(6px * var(--scale));
}

.pop-btn {
  display: grid;
  place-items: center;
  width: calc(22px * var(--scale));
  height: calc(22px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(6px * var(--scale));
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
}

.pop-btn:hover {
  background: var(--hover);
}

.pop-num {
  flex: 1;
  min-width: 0;
  height: calc(24px * var(--scale));
  padding: 0 calc(6px * var(--scale));
  border: 1px solid var(--input-border);
  border-radius: calc(6px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: calc(11.5px * var(--scale));
  text-align: center;
}

.pop-range {
  width: 100%;
  accent-color: var(--accent);
}

.pop-hint {
  margin: calc(4px * var(--scale)) 0 0;
  color: var(--text-3);
  font-size: calc(10px * var(--scale));
}

/* E-10 标题格式菜单 */
.fmt-menu {
  position: fixed;
  z-index: 90;
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 4px;
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 6px 18px rgba(0, 0, 0, 0.16);
}

.fmt-menu button {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  height: 24px;
  padding: 0 8px;
  border: 0;
  border-radius: calc(5px * var(--scale));
  background: transparent;
  color: var(--text-2);
  font-size: 11.5px;
}

.fmt-menu button:hover {
  background: var(--hover);
  color: var(--text-1);
}

.fmt-colors {
  display: flex;
  gap: 3px;
  margin-left: 4px;
  padding-left: 6px;
  border-left: 1px solid var(--line);
}

.fmt-sw {
  width: 16px;
  height: 16px;
  border: 1px solid var(--line-strong);
  border-radius: 3px;
}
</style>