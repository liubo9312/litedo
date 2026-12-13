<script setup lang="ts">
// 主面板。窗口是透明的，里面是页签栏和面板两块。
// 窗口比面板大一圈：顶部、底部、右侧各留一点空白（同原版），面板向上顶到窗口顶部。
// 页签栏在哪一侧跟着贴边方式走，是透的；面板有自己的底色、圆角和描边。
//
// 贴边收起（A-06 到 A-11）：
// “保留页签”时窗口缩到只剩页签栏，界面仍按展开时的大小排版；鼠标移进来就展开。
// “完全隐藏”时窗口整个藏起来，屏幕边缘留一条感应条（SentinelApp.vue）。
// 开着自动收起、并且面板贴在所选的屏幕边缘上时，鼠标离开并且没有正在输入或弹窗，就收起。

import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { currentMonitor, cursorPosition, getCurrentWindow, LogicalSize, PhysicalPosition } from '@tauri-apps/api/window'
import { api, messageOf } from './lib/api'
import CompletionAnim from './components/CompletionAnim.vue'
import Onboarding from './components/Onboarding.vue'
import DataLocAsk from './components/DataLocAsk.vue'
import { playRemindSound } from './lib/remindSound'
import { checkForUpdate, installUpdate, relaunch } from './lib/updater'
import { dateLabel, todayString } from './lib/date'
import { useCollections } from './stores/collections'
import { useDock } from './stores/dock'
import { useSettings } from './stores/settings'
import { useUi } from './stores/ui'
import { useTodos } from './stores/todos'
import ContextMenu from './components/ContextMenu.vue'
import ReminderDialog from './components/ReminderDialog.vue'
import type { RemindItem } from './types'
import QuadrantView from './components/QuadrantView.vue'
import ConfirmDialog from './components/ConfirmDialog.vue'
import MainNav from './components/MainNav.vue'
import OverdueAskDialog from './components/OverdueAskDialog.vue'
import MonthBoard from './components/MonthBoard.vue'
import QuickAdd from './components/QuickAdd.vue'
import NoteDocument from './components/NoteDocument.vue'
import NoteLibrary from './components/NoteLibrary.vue'
import NoteGroupView from './components/NoteGroupView.vue'
import SideRail from './components/SideRail.vue'
import TodoEditDialog from './components/TodoEditDialog.vue'
import Toast from './components/Toast.vue'
import TopBar from './components/TopBar.vue'
import TodoList from './components/TodoList.vue'
import TrashView from './components/TrashView.vue'
import WeekBoard from './components/WeekBoard.vue'

const settings = useSettings()
const todos = useTodos()
const settingsLoaded = ref(false)
const collections = useCollections()
const dock = useDock()
const ui = useUi()

const ready = ref(false)
const failure = ref('')
const date = ref(dateLabel())
/** 逾期任务的“每天询问”弹窗（F-06） */
const overdueAsk = ref(false)
let askTimer: number | undefined
let clock: number | undefined
let collapseTimer: number | undefined
let dailyLogTimer: number | undefined
let unlistenMove: UnlistenFn | undefined
const unlisteners: UnlistenFn[] = []

/** 没有正在处理的输入或弹窗，才可以自动收起 */
function idle(): boolean {
  if (document.querySelector('.popover, .menu, .dialog, .list-dialog, .rd-scrim')) return false
  const active = document.activeElement
  if (active instanceof HTMLTextAreaElement || active instanceof HTMLInputElement) {
    return active.value.trim() === ''
  }
  return true
}

// relatedTarget 为空，说明鼠标离开了整个窗口
// 本次更新：收起前先确认鼠标不是去抓窗口边缘的缩放热区（贴边时调宽高老被自动收起的修复）
let lastResizeAt = 0
let unlistenResize: UnlistenFn | undefined

/** 光标是否还贴着窗口外沿（缩放热区在网页区域外，去抓它必先越出窗口） */
async function cursorHuggingBorder(): Promise<boolean> {
  try {
    const cur = await cursorPosition()
    const win = getCurrentWindow()
    const pos = await win.outerPosition()
    const size = await win.outerSize()
    const pad = 14
    return (
      cur.x >= pos.x - pad && cur.x <= pos.x + size.width + pad &&
      cur.y >= pos.y - pad && cur.y <= pos.y + size.height + pad
    )
  } catch {
    return false
  }
}

/** 光标是否还在窗口里面。点按让鼠标下面的元素被替换掉时，页面会补一个 relatedTarget
 *  为空的 mouseout，看着像离开了窗口，其实光标没动——收起前先核实位置。
 *  量不到位置时按"还在窗口里"处理：自动收起宁可少收，不能误收。 */
async function cursorInsideWindow(): Promise<boolean> {
  try {
    const cur = await cursorPosition()
    const win = getCurrentWindow()
    const pos = await win.outerPosition()
    const size = await win.outerSize()
    return (
      cur.x >= pos.x && cur.x <= pos.x + size.width &&
      cur.y >= pos.y && cur.y <= pos.y + size.height
    )
  } catch {
    return true
  }
}

function onPointerDownState() {
  pointerDownAt = Date.now()
}

function onPointerUpState() {
  pointerDownAt = 0
}

// 鼠标按键按着（用户在拖窗口/拖宽度）时绝不自动收起：原生拖动的模态循环里，
// WebView2 会补 relatedTarget 为空的 mouseout，而且这时窗口位置查询是滞后的，
// “核实光标位置”会量出光标在窗外，收起就被误触发了（2026-12 拖到边缘不贴边的根因）。
let pointerDownAt = 0

function onMouseOut(event: MouseEvent) {
  if (event.relatedTarget || collapseTimer) return
  if (event.buttons !== 0 || pointerDownAt) return
  if (!settings.current?.autoCollapse || !dock.docked || dock.collapsed) return
  if (Date.now() - lastResizeAt < 1200) return
  collapseTimer = window.setTimeout(async () => {
    collapseTimer = undefined
    if (pointerDownAt) return // event.buttons 是派发时的旧值，实时状态以 pointer 跟踪为准
    if (Date.now() - lastResizeAt < 1200) return
    // 连续两次采样都在窗外才收：窗口刚被挪动时，一次采样可能拿错位置
    if (await cursorInsideWindow()) return
    await new Promise((r) => setTimeout(r, 150))
    if (Date.now() - lastResizeAt < 1200) return
    if (await cursorInsideWindow()) return
    if (await cursorHuggingBorder()) return
    if (idle()) dock.collapse()
  }, 260)
}

function onPointerMove() {
  if (collapseTimer) {
    window.clearTimeout(collapseTimer)
    collapseTimer = undefined
  }
  // 展开方式（本次更新）：click 模式不响应移入，靠点击页签展开
  if (settings.current?.expandMode === 'click') return
  dock.expandOnHover()
}

// ---- 窗口宽度拖拽把手（本次更新）：贴在页签栏和面板的分界线上，拖动改整扇窗口的宽度 ----
// 页签栏宽度有自己的把手（SideRail 的 resize-handle），两边分开：
// 这个把手只动窗口宽度，页签栏宽度保持不变。
const MIN_WIN_WIDTH = 360

async function startWinResize(event: PointerEvent) {
  if (dock.collapsed || dock.railPosition === 'top') return
  const win = getCurrentWindow()
  let scale = 1
  let startWidth = 0
  let heightLogical = 680
  let startOuterX = 0
  let startOuterY = 0
  let monitorWidth = 0
  try {
    scale = await win.scaleFactor()
    const size = await win.innerSize()
    const outer = await win.outerPosition()
    const monitor = await currentMonitor()
    startWidth = size.width / scale
    heightLogical = Math.round(size.height / scale)
    startOuterX = outer.x
    startOuterY = outer.y
    monitorWidth = monitor ? monitor.size.width / scale : startWidth + 800
  } catch {
    return
  }
  const railLeft = dock.railPosition === 'left' // 页签栏在面板左边（贴右边缘）：分界线在窗口左侧
  const railW = settings.current?.railWidth ?? 56
  // 用屏幕坐标量位移：拖动时窗口自己也在跟着动，clientX 会跟着窗口漂移，量出来的位移就不准了
  const startX = event.screenX
  const el = event.currentTarget as HTMLElement
  try {
    el.setPointerCapture(event.pointerId)
  } catch {
    /* 指针失效就不管 */
  }
  let lastSent = 0
  let lastWidth = 0
  let lastDx = 0
  const move = (e: PointerEvent) => {
    if (!e.buttons) {
      up()
      return
    }
    const dx = e.screenX - startX
    const raw = railLeft ? startWidth - dx : startWidth + dx
    lastWidth = Math.round(Math.min(Math.max(raw, MIN_WIN_WIDTH), Math.max(monitorWidth - railW - 40, MIN_WIN_WIDTH)))
    // 贴右边缘时右边缘要钉在屏幕边上：宽度变化多少，窗口位置就往回补多少（左边缘跟着光标走）
    lastDx = railLeft ? startWidth - lastWidth : 0
    const now = Date.now()
    if (now - lastSent < 24) return
    lastSent = now
    void win.setSize(new LogicalSize(lastWidth, heightLogical))
    if (railLeft) void win.setPosition(new PhysicalPosition(startOuterX + Math.round(lastDx * scale), startOuterY))
  }
  function up() {
    window.removeEventListener('pointermove', move)
    window.removeEventListener('pointerup', up)
    // 节流吞掉的最后一次补发出去
    if (lastWidth) {
      void win.setSize(new LogicalSize(lastWidth, heightLogical))
      if (railLeft) void win.setPosition(new PhysicalPosition(startOuterX + Math.round(lastDx * scale), startOuterY))
    }
    // 位置大小的记忆和贴边复核交给 Rust 的 settle（拖停 500ms 后自动跑）
  }
  window.addEventListener('pointermove', move)
  window.addEventListener('pointerup', up)
}

onMounted(async () => {
  window.addEventListener('keydown', onAppKeydown)
  window.addEventListener('pointerdown', onPointerDownState, true)
  window.addEventListener('pointerup', onPointerUpState, true)
  window.addEventListener('pointercancel', onPointerUpState, true)
  window.addEventListener('blur', onPointerUpState, true)
  try {
    await Promise.all([settings.load(), collections.load(), dock.load()])
  settingsLoaded.value = true
    await todos.load()
    ready.value = true
  } catch (error) {
    failure.value = messageOf(error)
  }
  // 跨过零点后换日期，并重新取“今天”的待办
  clock = window.setInterval(() => {
    const label = dateLabel()
    if (label !== date.value) {
      date.value = label
      if (ready.value) todos.load()
    }
  }, 30_000)
  if (!ready.value) return
  // 数据库异常恢复的说明（W-05）：启动时后端写了标记文件，这里读出来弹提示
  void api.data.consumeRecoveryNotice().then((message) => {
    if (message) ui.notify(message)
  })
  // 日历窗口里改了待办，这里跟着刷新；标签/清单有增删改也同步（编辑弹窗的选择列表实时更新）
  unlisteners.push(await listen('todos-changed', () => {
    todos.load()
    void collections.load()
  }))
  // 全局快捷键"打开快速添加"（S 组）：面板已显示，把光标放进输入框
  unlisteners.push(
    await listen('focus-quick-add', () => {
      const input = document.querySelector<HTMLElement>('.composer .input')
      input?.focus()
    }),
  )
  document.addEventListener('mouseout', onMouseOut)
  document.addEventListener('pointermove', onPointerMove)
  // 拖动缩放期间窗口尺寸连续变化：记住最近一次缩放时间，期间不自动收起。
  // 窗口被挪动（贴边/展开的 set_position）同样会挤掉光标下的元素制造假 mouseout，一并抑制。
  void getCurrentWindow().onResized(() => {
    lastResizeAt = Date.now()
    if (collapseTimer) {
      window.clearTimeout(collapseTimer)
      collapseTimer = undefined
    }
  }).then((fn) => (unlistenResize = fn))
  void getCurrentWindow().onMoved(() => {
    lastResizeAt = Date.now()
    if (collapseTimer) {
      window.clearTimeout(collapseTimer)
      collapseTimer = undefined
    }
  }).then((fn) => (unlistenMove = fn))
  // 休眠/恢复后 30 秒定时器可能刚错过跨日，回来时立刻对一次表（本次更新修复项）
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState !== 'visible') return
    const label = dateLabel()
    if (label !== date.value) {
      date.value = label
      if (ready.value) todos.load()
    }
  })
  scheduleOverdueAsk()
  reminderTimer = window.setInterval(reminderTick, 60_000)
  void reminderTick()
  dailyLogTimer = window.setInterval(dailyLogTick, 60_000)
  void dailyLogTick()
  void autoCheckUpdate()
})

/**
 * 日终提醒写日志（设置 → 飞书 → 每日日志）：到点弹一次，当天不重复；
 * 正在弹其他提醒或弹层时这一轮先跳过，下一分钟再看。
 */
async function dailyLogTick() {
  try {
    const current = settings.current
    if (!current?.dailyLogRemind || !ready.value) return
    const now = new Date()
    const today = todayString()
    if (current.dailyLogRemindedOn === today) return
    const [h, m] = (current.dailyLogRemindTime || '18:00').split(':').map(Number)
    if (now.getHours() * 60 + now.getMinutes() < (h || 18) * 60 + (m || 0)) return
    if (reminderTodo.value || overdueAsk.value || document.querySelector('.dialog, .popover, .menu, .list-dialog')) return
    await settings.patch({ dailyLogRemindedOn: today })
    ui.notify('该写今天的工作日志了', '去生成', async () => {
      await api.dailyLog.toggle()
    }, 'edit')
  } catch {
    // 设置没就绪就下轮再看
  }
}

/**
 * “每天询问”（F-06）：打开面板时每天弹一次，问完（或关掉）当天不再问，重开软件也一样。
 * 有其他提醒或弹窗时会稍后再问。
 */
function scheduleOverdueAsk() {
  window.clearTimeout(askTimer)
  askTimer = window.setTimeout(async () => {
    const current = settings.current
    if (!current || current.overdueMode !== 'ask') return
    const today = todayString()
    if (current.overdueAskedOn === today) return
    // 别的弹窗或弹层开着就稍后再问
    if (document.querySelector('.dialog, .popover, .menu, .list-dialog')) {
      askTimer = window.setTimeout(scheduleOverdueAsk, 4000)
      return
    }
    const tasks = await api.todos.overdueAsk()
    if (!tasks.length) return
    // 弹出来就算问过了：关掉后当天不再问
    await settings.patch({ overdueAskedOn: today })
    overdueAsk.value = true
  }, 1200)
}

async function closeOverdueAsk() {
  overdueAsk.value = false
  await todos.load()
}

/** 到点提醒弹窗收起（知道了/更多）：30 分钟内不再重复弹同一条 */
function onReminderDone() {
  const item = reminderTodo.value
  if (!item) return
  settleReminder(item)
  // 稍后10分钟（提醒离开到期列表）：角标立即同步，不等下一轮轮询
  void invokeListReminders().then((due) => {
    ui.badge = due.length
  })
}

onUnmounted(() => {
  window.removeEventListener('pointerdown', onPointerDownState, true)
  window.removeEventListener('pointerup', onPointerUpState, true)
  window.removeEventListener('pointercancel', onPointerUpState, true)
  window.removeEventListener('blur', onPointerUpState, true)

  window.removeEventListener('keydown', onAppKeydown)
  window.clearInterval(clock)
  window.clearTimeout(collapseTimer)
  window.clearTimeout(askTimer)
  window.clearInterval(reminderTimer)
  window.clearInterval(dailyLogTimer)
  unlisteners.forEach((unlisten) => unlisten())
  document.removeEventListener('mouseout', onMouseOut)
  document.removeEventListener('pointermove', onPointerMove)
  unlistenResize?.()
  unlistenMove?.()
})

// 到点提醒的轮询（R-03）：每分钟问一次；系统通知开着且不在勿扰时段就发一条；
// 角标数字跟着待处理提醒数走。本轮会话里发过的不再重复发。
const notifiedReminders = new Set<string>()
let reminderTimer: number | undefined

function inDnd(now: Date, start: string, end: string): boolean {
  const minutes = now.getHours() * 60 + now.getMinutes()
  const toMinutes = (t: string) => {
    const [h, m] = t.split(':').map(Number)
    return (h || 0) * 60 + (m || 0)
  }
  const s = toMinutes(start)
  const e = toMinutes(end)
  return s <= e ? minutes >= s && minutes < e : minutes >= s || minutes < e
}

// 到点提醒弹窗（本次更新，对齐原版）：不受系统通知开关影响，到点必弹；
// 「知道了」先收起，同一条 30 分钟内不重复弹（之后会再提醒，直到在消息中心处理）。
const reminderTodo = ref<RemindItem | null>(null)
const reminderAckAt = new Map<string, number>()

// 贴边收起时，提醒弹层直接默认关闭（用户要求：新消息提醒不影响贴边收起）；
// 不记 30 分钟免打扰——用户自己展开后，下一轮巡检（≤60s）会重新弹出来供处理
watch(() => dock.collapsed, (collapsed) => {
  if (collapsed && reminderTodo.value) reminderTodo.value = null
})

// 贴住边缘就收起（原版语义：把面板推进边缘=贴边=收进边缘，点页签展开）。
// 之前只在“鼠标离开”时收起——推边缘时鼠标一直停在面板上，收起永远不触发，
// 用户看到的就是“贴了一下还是整个摊开”。autoCollapse 关闭时保持摊开不收。
watch(() => dock.docked, (docked) => {
  if (docked && settings.current?.autoCollapse && !dock.collapsed) {
    void dock.collapse()
  }
})

function settleReminder(item: RemindItem) {
  reminderTodo.value = null
  reminderAckAt.set(item.todoId + '|' + (item.stepId ?? '') + '|' + item.remindAt, Date.now())
}

async function reminderTick() {
  try {
    const due = await invokeListReminders()
    const cfg = settings.current
    ui.badge = due.length
    if (due.length) {
      const first = [...due].sort((a, b) => a.remindAt.localeCompare(b.remindAt))[0]
      const key = first.todoId + '|' + (first.stepId ?? '') + '|' + first.remindAt
      if (!reminderTodo.value && Date.now() - (reminderAckAt.get(key) ?? 0) > 30 * 60_000) {
        // 收起状态不再展开面板（本次更新）：贴边收起会被这里的自动展开立马顶开，
        // 提醒靠系统通知+页签条角标覆盖，声音只播一次，用户自己展开后再弹提醒弹窗
        if (dock.collapsed) {
          if (!notifiedReminders.has(first.todoId)) {
            notifiedReminders.add(first.todoId)
            void playRemindSound(settings.current?.remindSound || 'ring-default')
          }
        } else {
          reminderTodo.value = first
          void playRemindSound(settings.current?.remindSound || 'ring-default')
        }
      }
      // 系统通知按设置单独走，只发当天的新提醒（I-05）
      if (cfg?.notifySystem) {
        const now = new Date()
        if (!inDnd(now, cfg.dndStart ?? '22:00', cfg.dndEnd ?? '08:00')) {
          const today = now.toISOString().slice(0, 10)
          const fresh = due.filter((t) => !notifiedReminders.has(t.todoId) && (t.remindAt ?? '').slice(0, 10) === today)
          if (fresh.length) {
            const { isPermissionGranted, requestPermission, sendNotification } = await import('@tauri-apps/plugin-notification')
            let granted = await isPermissionGranted()
            if (!granted) granted = (await requestPermission()) === 'granted'
            if (granted) {
              for (const t of fresh) {
                notifiedReminders.add(t.todoId)
                sendNotification({ title: '待办提醒', body: t.title })
              }
            }
          }
        }
      }
    }
  } catch {
    // 取不到就下轮再试
  }
}

// 应用内快捷键（输入框/富文本区域不接管）：n 新建、/ 聚焦输入、1/2/3/4 切视图、t 回今天、c 日历、q 检索导出
function isTypingTarget(el: EventTarget | null): boolean {
  const t = el as HTMLElement | null
  if (!t) return false
  const tag = t.tagName
  return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || t.isContentEditable
}

function onAppKeydown(event: KeyboardEvent) {
  if (event.ctrlKey || event.metaKey || event.altKey || event.repeat) return
  if (isTypingTarget(event.target)) return
  const key = event.key
  if (key === 'n' || key === 'N' || key === '/') {
    event.preventDefault()
    document.querySelector('.quickadd .input')?.focus()
    return
  }
  const viewKeys: Record<string, 'today' | 'week' | 'month' | 'unscheduled'> = { '1': 'today', '2': 'week', '3': 'month', '4': 'unscheduled' }
  if (viewKeys[key]) {
    event.preventDefault()
    todos.open(viewKeys[key])
    return
  }
  if (key === 't' || key === 'T') {
    event.preventDefault()
    todos.open('today')
    return
  }
  if (key === 'c' || key === 'C') {
    event.preventDefault()
    void api.calendar.toggle()
    return
  }
  if (key === 'q' || key === 'Q') {
    event.preventDefault()
    void api.searchExport.open()
  }
}

function invokeListReminders() {
  return api.todos.remindersDue()
}

/** 启动自动检查更新（R-10/X-01）：开着“发现新版本时自动提醒”且距上次检查超过 24 小时才查。
 *  静默失败：网络不通就等下次启动。 */
async function autoCheckUpdate() {
  const current = settings.current
  if (!current?.updateAutoRemind) return
  const last = current.updateLastCheck ? Date.parse(current.updateLastCheck) : 0
  if (Date.now() - last < 24 * 3600 * 1000) return
  try {
    const update = await checkForUpdate()
    if (!update) return
    ui.notify(`发现新版本 ${update.version}，正在下载…`)
    await installUpdate(update)
    ui.notify(`新版本 ${update.version} 已就绪`, '重启更新', async () => {
      await relaunch()
    })
  } catch {
    /* 静默 */
  }
}

// rail-加上页签栏的位置（左、右、顶）；收起时留白都归零；贴住屏幕边缘时靠边的那一侧不留白
const shellClass = computed(() => [
  `rail-${dock.railPosition}`,
  { collapsed: dock.collapsed, 'at-edge': dock.docked },
])
</script>

<template>
  <div v-if="failure" class="startup-error">
    <p>LiteDo 启动时遇到问题：</p>
    <p>{{ failure }}</p>
  </div>

  <div v-else v-cloak class="shell" :class="shellClass" :style="dock.shellStyle">
    <SideRail class="rail" :side="dock.railPosition" :floating="!dock.docked" />

    <!-- 窗口宽度把手：贴在页签栏和面板的分界线上（页签栏自己的宽度把手在 SideRail） -->
    <div
      v-if="dock.railPosition !== 'top'"
      class="win-resize"
      :class="dock.railPosition"
      title="拖动调整窗口宽度"
      @pointerdown.prevent="startWinResize($event)"
    />

    <section id="litedo-panel" class="panel">
      <TopBar :date="date" />
      <div class="content">
        <template v-if="ui.noteId">
          <NoteDocument :note-id="ui.noteId" @close="ui.noteId = null" @open-window="api.notes.openWindow(ui.noteId!)" />
        </template>
        <template v-else-if="ui.library">
          <NoteLibrary />
        </template>
        <template v-else-if="ui.groupId">
          <NoteGroupView :group-id="ui.groupId" />
        </template>
        <template v-else>
        <MainNav v-if="todos.view !== 'quadrant'" />
        <QuadrantView v-if="todos.view === 'quadrant'" />
        <template v-else-if="todos.view === 'trash'">
          <TrashView />
        </template>
        <WeekBoard v-else-if="todos.view === 'week'" />
        <MonthBoard v-else-if="todos.view === 'month'" />
        <template v-else>
          <QuickAdd v-if="ready" />
          <TodoList />
        </template>
        </template>
      </div>
    </section>
  </div>

  <!-- 弹层都挂进面板（#litedo-panel）：只盖住面板，不压页签栏；首次引导除外（要逐个高亮页签） -->
  <Teleport to="#litedo-panel">
    <ContextMenu />
    <ConfirmDialog />
    <TodoEditDialog v-if="ui.editor" :todo="ui.editor.todo" :parent-id="ui.editor.parentId" @close="ui.closeEditor()" />
    <OverdueAskDialog v-if="overdueAsk" @close="closeOverdueAsk" />
    <ReminderDialog v-if="reminderTodo" :item="reminderTodo" @done="onReminderDone" />
    <CompletionAnim v-if="ui.completion" :anim="settings.current?.completionAnim || 'cat'" :todo-id="ui.completion.todoId" @done="ui.completion = null" />
    <DataLocAsk v-if="settingsLoaded && settings.current?.onboarded && !settings.current.dataLocAsked" @done="ui.perform(() => settings.patch({ dataLocAsked: true }))" />
    <Toast />
  </Teleport>
  <Onboarding v-if="settingsLoaded && settings.current && !settings.current.onboarded" @done="ui.perform(() => settings.patch({ onboarded: true }))" />
</template>

<style scoped>
/* 外壳：窗口比面板大一圈。顶部留 8、底部留 8、右侧留 3 像素（同原版），
   面板和页签栏向上顶到窗口顶部。收起后这些留白都是 0。 */
.shell {
  --win-top: calc(8px * var(--scale));
  --win-right: calc(3px * var(--scale));
  --win-bottom: calc(8px * var(--scale));
  position: relative;
  display: grid;
  height: 100%;
  padding: var(--win-top) var(--win-right) var(--win-bottom) 0;
  grid-template-columns: var(--rail-w) minmax(0, 1fr);
}

/* 窗口宽度把手：贴在页签栏和面板的分界线上（页签栏自己的宽度把手在页签栏外侧）
   贴右边缘（页签栏在左）时分界线在右，贴左边缘时对调；收起和贴顶时不显示 */
.win-resize {
  position: absolute;
  top: 0;
  bottom: 0;
  width: 6px;
  z-index: 25;
  cursor: ew-resize;
}

.win-resize.left {
  left: calc(var(--rail-w) - 3px);
}

.win-resize.right {
  right: calc(var(--rail-w) - 3px);
}

.shell.collapsed .win-resize,
.shell.rail-top .win-resize {
  display: none;
}

/* 贴右边缘（页签栏在面板左边）：面板贴住屏幕右边缘时，右侧不留白 */
.shell.rail-left.at-edge {
  --win-right: 0px;
}

/* 贴左边缘：页签栏在面板右边，两列对调 */
.shell.rail-right {
  grid-template-columns: minmax(0, 1fr) var(--rail-w);
}

/* 贴顶边缘：页签栏横着排在面板上方，窗口的顶部和右侧不留白 */
.shell.rail-top {
  --win-top: 0px;
  --win-right: 0px;
  grid-template-columns: minmax(0, 1fr);
  grid-template-rows: var(--rail-h) minmax(0, 1fr);
}

.shell.collapsed {
  --win-top: 0px;
  --win-right: 0px;
  --win-bottom: 0px;
  /* 收起条只留页签当可点区域：顶部留白缩到刚够角标悬出（61px 的原留白是
     一整段透明死区，会把后面的窗口挡得点不了）；页签高度变化由 restrip 跟着量 */
  --rail-offset: calc(10px * var(--scale));
}

/* 行和列都写死。只写列的话，页签栏在右侧时网格会自动把面板排到下一行。 */
.rail {
  grid-column: 1;
  grid-row: 1;
  min-height: 0;
}

.shell.rail-right .rail {
  grid-column: 2;
}

.panel {
  display: flex;
  flex-direction: column;
  grid-column: 2;
  grid-row: 1;
  position: relative;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  /* 向上顶到窗口顶部，多出来的这一段刷标题栏的底色 */
  margin-top: calc(-1 * var(--win-top));
  height: calc(100% + var(--win-top));
  padding-top: var(--win-top);
  /* 描边颜色半透明时会换（见 base.css 的 --panel-border） */
  border: 1px solid var(--panel-border);
  border-radius: var(--r-panel);
  /* 按圆角裁切。它会把下面这圈阴影裁掉，原版也是这样写的 */
  clip-path: inset(0 round var(--r-panel));
  box-shadow: 0 calc(6px * var(--scale)) calc(18px * var(--scale)) var(--shadow);
  background: linear-gradient(
    to bottom,
    var(--surface-title) 0 calc(var(--topbar-h) + var(--win-top)),
    var(--surface-panel) 0
  );
}

.shell.rail-right .panel {
  grid-column: 1;
}

/* 贴顶时面板在页签栏下面，不再向上顶 */
.shell.rail-top .panel {
  grid-column: 1;
  grid-row: 2;
  margin-top: 0;
  height: 100%;
  padding-top: 0;
}

/* 收起时面板在窗口外面，别让它响应鼠标 */
.shell.collapsed .panel {
  visibility: hidden;
}

.content {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
}

.startup-error {
  padding: 24px;
  color: var(--text-1);
  background: var(--surface-panel);
  border-radius: var(--r-panel);
  -webkit-user-select: text;
  user-select: text;
}
</style>
