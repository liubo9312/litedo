<script setup lang="ts">
// 侧边页签栏（C-01 到 C-10）：待办、各便签、便签库和＋。
// 这一列是透明的：只有页签是色块，页签之间和下方都透出桌面。
// 位置跟着贴边方式走（见 stores/dock.ts）：贴右边缘时在面板左边，贴左边缘时在面板右边，
// 贴顶边缘时横着排在面板上方。圆角只在背离屏幕边缘的两个角上，展开和收起时形状不变。
// 尺寸、字号、颜色都照原版的规则（见 docs/audit/04-样式对照.md 第二节）。
// 便签部分后面做，这里先放待办、便签库和＋。
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { api } from '../lib/api'
import { useCollections } from '../stores/collections'
import { useDock } from '../stores/dock'
import { useNotes } from '../stores/notes'
import { useSettings } from '../stores/settings'
import { useUi } from '../stores/ui'
import { useTodos } from '../stores/todos'
import type { Note, NoteGroup } from '../types'
import Icon from './Icon.vue'
import NoteCreateDialog from './NoteCreateDialog.vue'
import PrivacyLockDialog from './PrivacyLockDialog.vue'
import { duplicateNote, exportNoteText } from '../lib/noteActions'

const props = withDefaults(defineProps<{ side?: 'left' | 'right' | 'top'; floating?: boolean }>(), { side: 'left', floating: false })

const todos = useTodos()
const dock = useDock()
const collections = useCollections()
const notes = useNotes()
const ui = useUi()
const settings = useSettings()
// 打开某个清单页签时，待办页签不再保持选中（选中态归清单页签）；便签编辑打开时全部让位
const onTodos = computed(() => todos.view !== 'trash' && todos.view !== 'list' && !ui.noteId && !ui.groupId && !ui.library)
// 固定到侧边的清单（K-03）：点清单编辑按钮左侧的固定按钮，这里就出现同名页签；再点一次取消

// 清单页签和便签页签共用同一套长按拖动排序（K-05 / O-12）：
// 按住约 0.4 秒出现主题色落位线（光标变上下箭头），上下拖到目标位置松手。
// 不用 HTML5 drag——WebView2 里不可靠，拖到空白处还会显示"禁止"光标。
type HoldKind = 'list' | 'note'
let holdTimer: number | undefined
const holdKind = ref<HoldKind | null>(null)
let holdIndex = -1
let holdActive = false
let holdStartY = 0
// 拖动起跑时各页签的原始位置：跟随和让位都按这套基准坐标算，避免被自己的移动干扰
let baseRects: { top: number; bottom: number }[] = []
let baseGap = 6
let suppressNextClick = false // 拖完松手会带一个 click，别把便签/清单打开
const dragLine = ref(-1) // 落位线的位置（插在这个索引前面），-1 隐藏

function holdTabs(): HTMLElement[] {
  return [...document.querySelectorAll(holdKind.value === 'note' ? '.rail .note-tab' : '.rail .pinned')] as HTMLElement[]
}

/** 硬复位：不管拖动进行到哪一步，把全部拖动痕迹清干净。
 *  兜底用：指针在窗口外松开时 pointerup 可能收不到，拖动状态会卡死——
 *  卡死期间 clickGuard 会把页签点击全部吞掉，页签栏就像“点不动”了。 */
function hardReset() {
  window.clearTimeout(holdTimer)
  document.body.classList.remove('rail-note-dragging')
  clearDragVisuals()
  holdActive = false
  holdKind.value = null
  holdIndex = -1
  dragLine.value = -1
}

function clearDragVisuals() {
  for (const el of document.querySelectorAll('.rail .tab')) {
    const t = el as HTMLElement
    t.style.transform = ''
    t.style.pointerEvents = ''
    t.classList.remove('drag-ghost')
  }
}

/** 长按到位：页签浮起，之后跟着指针走 */
function activateHold() {
  holdActive = true
  dragLine.value = holdIndex
  document.body.classList.add('rail-note-dragging')
  const tabs = holdTabs()
  baseRects = tabs.map((t) => {
    const r = t.getBoundingClientRect()
    return { top: r.top, bottom: r.bottom }
  })
  baseGap = baseRects.length >= 2 ? Math.max(0, baseRects[1].top - baseRects[0].bottom) : 6
  const ghost = tabs[holdIndex]
  if (ghost) {
    ghost.classList.add('drag-ghost')
    ghost.style.pointerEvents = 'none'
  }
}

function holdStart(kind: HoldKind, index: number, event: PointerEvent) {
  if (holdActive) hardReset() // 上一次拖动没收到 pointerup，先清干净再开始新的
  suppressNextClick = false
  holdKind.value = kind
  holdIndex = index
  holdStartY = event.clientY
  // 捕获指针：拖到窗口外松手也能收到 pointerup（不捕获时松手丢事件，拖动会卡死）
  try {
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  } catch {
    /* 指针已失效就不管了，holdMove 的兜底会收尾 */
  }
  holdTimer = window.setTimeout(activateHold, 400)
}

function holdMove(event: PointerEvent) {
  // 兜底：拖动中检测到按键已经抬起（pointerup 丢了，比如在窗口外松手），立刻收尾
  if (holdActive && !event.buttons) {
    holdEnd()
    return
  }
  if (!holdActive || holdKind.value === null || !baseRects.length) return
  const tabs = holdTabs()
  // 页签跟随指针，但不拖出列的首尾范围
  const dy = event.clientY - holdStartY
  const minDy = baseRects[0].top - baseRects[holdIndex].top
  const maxDy = baseRects[baseRects.length - 1].bottom - baseRects[holdIndex].bottom
  const clamped = Math.min(Math.max(dy, minDy), maxDy)
  const ghost = tabs[holdIndex]
  if (ghost) ghost.style.transform = `translateY(${clamped}px)`
  // 上半部 = 插到它前面，下半部 = 插到它后面（这样能拖到最后一页签的后面）
  let target = holdIndex
  for (let i = 0; i < baseRects.length; i++) {
    if (event.clientY >= baseRects[i].top && event.clientY < baseRects[i].bottom) {
      target = event.clientY < (baseRects[i].top + baseRects[i].bottom) / 2 ? i : i + 1
      break
    }
  }
  dragLine.value = target
  // 其余页签给落点让位
  const shift = baseRects[holdIndex].bottom - baseRects[holdIndex].top + baseGap
  tabs.forEach((t, i) => {
    if (i === holdIndex) return
    let ty = 0
    if (holdIndex < target && i > holdIndex && i < target) ty = -shift
    else if (holdIndex > target && i >= target && i < holdIndex) ty = shift
    t.style.transform = ty ? `translateY(${ty}px)` : ''
  })
}

function holdEnd() {
  window.clearTimeout(holdTimer)
  document.body.classList.remove('rail-note-dragging')
  if (holdActive) {
    clearDragVisuals()
    // 落位线在 target 前面插入
    const lineAt = dragLine.value
    if (lineAt >= 0 && lineAt !== holdIndex) {
      const ids = (holdKind.value === 'note' ? noteTabs.value : lists.value).map((t) => t.id)
      const [moved] = ids.splice(holdIndex, 1)
      // 落位线在 target 位置，移除原位置后如果 target > from 则 target--
      let insertAt = lineAt
      if (lineAt > holdIndex) insertAt--
      ids.splice(insertAt, 0, moved)
      suppressNextClick = true
      if (holdKind.value === 'note') api.notes.reorder(ids).then(() => notes.load())
      else api.lists.reorder(ids).then(() => void collections.load())
    }
  }
  holdActive = false
  holdKind.value = null
  holdIndex = -1
  dragLine.value = -1
}

/** 区分点击和拖拽：拖过了不打开 */
function clickGuard() {
  if (holdActive || suppressNextClick) {
    suppressNextClick = false
    return true
  }
  return false
}

function noteClick(note: { id: string }) {
  if (clickGuard()) return
  openNote(note)
}

function groupClick(group: { id: string }) {
  if (clickGuard()) return
  openGroup(group)
}

function listClick(list: { id: string }) {
  if (clickGuard()) return
  ui.library = false
  ui.noteId = null
  ui.groupId = null
  todos.open('list', list.id)
}

// 便签库（N 组）：面板内视图
function openLibrary() {
  ui.library = true
  ui.noteId = null
  ui.groupId = null
}

const pinnedLists = computed(() => collections.lists.filter((list) => list.pinned))
/** 页签消息角标（R-03）：面板收起并保留页签时显示待处理提醒数 */
const badge = computed(() => {
  if (!settings.current?.notifyBadge || !dock.collapsed || dock.state.mode !== 'tab') return 0
  return ui.badge
})

// ---- 页签栏宽度拖动（A-20）：拖页签背向屏幕边缘的那一侧，整列一起变宽变窄 ----
const widthMenu = ref<{ x: number; y: number } | null>(null)
/** 页签右键菜单（本次更新）：便签库可隐藏；隐藏后在其他页签的菜单里恢复；分组页签可收起 */
const tabMenu = ref<{ x: number; y: number; kind: 'library' | 'group' | 'note' | 'list' | 'other'; id?: string } | null>(null)
// ---- 右键菜单补充（对齐原版）：复制 / 移动到分组 / 导出 / 隐藏锁 ----
const privacyDlg = ref<null | { mode: 'setup' | 'verify' | 'clear'; noteId?: string }>(null)

function currentMenuNote() {
  const id = tabMenu.value?.id
  return id ? notes.notes.find((n) => n.id === id) ?? null : null
}

async function menuDuplicateNote() {
  const note = currentMenuNote()
  tabMenu.value = null
  if (note) await duplicateNote(note)
}

async function menuExportNote() {
  const note = currentMenuNote()
  tabMenu.value = null
  if (note) await exportNoteText(note)
}

async function menuMoveToGroup(groupId: string | null) {
  const id = tabMenu.value?.id
  tabMenu.value = null
  if (!id) return
  await ui.perform(async () => {
    await api.notes.setGroup(id, groupId)
    await notes.load()
  })
}

/** 隐藏锁：上锁（首次先设密码）；解锁（要输密码） */
async function menuToggleLock() {
  const note = currentMenuNote()
  if (!note) return
  if (note.locked) {
    tabMenu.value = null
    privacyDlg.value = { mode: 'verify', noteId: note.id }
    return
  }
  const configured = await api.privacy.status().catch(() => false)
  if (!configured) {
    tabMenu.value = null
    privacyDlg.value = { mode: 'setup', noteId: note.id }
    return
  }
  tabMenu.value = null
  await ui.perform(() => api.notes.setLocked(note.id, true))
}

function onPrivacyDone() {
  const { mode, noteId } = privacyDlg.value ?? {}
  privacyDlg.value = null
  void (async () => {
    if (mode === 'setup' && noteId) await ui.perform(() => api.notes.setLocked(noteId, true))
    if (mode === 'verify' && noteId) await ui.perform(() => api.notes.setLocked(noteId, false))
    if (mode === 'clear') ui.notify('隐藏锁已解除，所有便签已解锁')
    await notes.load()
  })()
}
let liveWidth: number | null = null

const RAIL_MIN = 44
const RAIL_MAX = 120
const RAIL_DEFAULT = 56

function startResize(event: PointerEvent) {
  const startX = event.clientX
  const startWidth = settings.current?.railWidth ?? RAIL_DEFAULT
  // 贴右边缘时页签栏在面板左侧，往左拖是加宽；贴左边缘则相反
  const dir = props.side === 'right' ? 1 : -1
  const up = () => {
    window.removeEventListener('pointermove', move)
    window.removeEventListener('pointerup', up)
    if (liveWidth !== null) {
      void ui.perform(() => settings.patch({ railWidth: liveWidth }))
      liveWidth = null
    }
  }
  const move = (e: PointerEvent) => {
    // 兜底：在窗口外松手收不到 pointerup，检测到按键抬起就自己收尾
    if (!e.buttons) {
      up()
      return
    }
    const width = Math.min(Math.max(startWidth + (e.clientX - startX) * dir, RAIL_MIN), RAIL_MAX)
    liveWidth = width
    document.documentElement.style.setProperty('--rail-w', `${width}px`)
  }
  window.addEventListener('pointermove', move)
  window.addEventListener('pointerup', up)
}

function onDocMousedown(event: MouseEvent) {
  if (widthMenu.value && !(event.target as HTMLElement).closest('.rail-menu')) widthMenu.value = null
  if (tabMenu.value && !(event.target as HTMLElement).closest('.rail-menu')) tabMenu.value = null
}

function openWidthMenu(event: MouseEvent) {
  widthMenu.value = { x: event.clientX, y: event.clientY }
}

/** 右键的便签当前是否置顶（菜单文案随它切换） */
const currentNotePinned = computed(() => !!notes.notes.find((n) => n.id === tabMenu.value?.id)?.pinned)

// ---- 重命名（本次更新）：便签页签、分组页签的右键第一项 ----
const renameInputEl = ref<HTMLInputElement | null>(null)
const renaming = ref<{ id: string; kind: 'note' | 'group' | 'list'; title: string; x: number; y: number } | null>(null)

function menuRename() {
  const menu = tabMenu.value
  if (!menu || !menu.id) return
  const kind = menu.kind === 'group' ? 'group' : menu.kind === 'list' ? 'list' : 'note'
  const current =
    kind === 'group'
      ? notes.groups.find((g) => g.id === menu.id)?.name
      : kind === 'list'
        ? collections.lists.find((l) => l.id === menu.id)?.name
        : notes.notes.find((n) => n.id === menu.id)?.title
  tabMenu.value = null
  if (current === undefined) return
  renaming.value = { id: menu.id, kind, title: current, x: Math.min(menu.x, window.innerWidth - 200), y: menu.y }
  void nextTick(() => renameInputEl.value?.focus())
}

async function confirmRename() {
  const box = renaming.value
  if (!box) return
  const title = box.title.trim()
  renaming.value = null
  if (!title) return
  if (title.length > 20) {
    ui.notify('名称最多 20 个字符')
    return
  }
  if (box.kind === 'group') {
    await ui.perform(async () => {
      await api.notes.groupRename(box.id, title)
      await notes.loadGroups()
    })
  } else if (box.kind === 'list') {
    await ui.perform(async () => {
      await api.lists.update(box.id, { name: title })
      await collections.load()
    })
  } else {
    await ui.perform(async () => {
      await notes.save(box.id, { title })
      await notes.load()
    })
  }
}

async function menuTogglePin() {
  const id = tabMenu.value?.id
  const note = notes.notes.find((n) => n.id === id)
  tabMenu.value = null
  if (!id || !note) return
  await ui.perform(() => notes.save(id, { pinned: !note.pinned }))
}

/** 收起到便签库（原版）：页签从侧边消失，便签还在便签库里 */
async function menuNoteToLibrary() {
  const id = tabMenu.value?.id
  tabMenu.value = null
  if (!id) return
  await ui.perform(async () => {
    await api.notes.setSide(id, false)
    await notes.load()
  })
}

async function menuArchiveNote() {
  const id = tabMenu.value?.id
  tabMenu.value = null
  if (!id) return
  await ui.perform(async () => {
    await api.notes.setArchived(id, true)
    await notes.load()
  })
}

async function menuDeleteNote() {
  const id = tabMenu.value?.id
  const note = notes.notes.find((n) => n.id === id)
  tabMenu.value = null
  if (!id || !note) return
  const ok = await ui.ask({ title: '删除便签', text: `删除「${note.title || '无标题'}」？可在回收站恢复。`, confirmLabel: '删除' })
  if (!ok) return
  await ui.perform(() => notes.trash(id))
}

function openTabMenu(event: MouseEvent, kind: 'library' | 'group' | 'note' | 'list' | 'other', id?: string) {
  // 没有可显示的菜单项就不弹，免得出现一个空白小条：
  // 便签库页签有“隐藏便签库”；分组页签有“从侧边收起”；
  // 其他页签只有便签库被隐藏时才有“恢复便签库”一项，平时右键不做任何事
  if (kind === 'other' && !settings.current?.libraryHidden) return
  // 菜单宽约 130，靠右贴边时往左收，别探出屏幕外
  const x = Math.min(event.clientX, window.innerWidth - 140)
  tabMenu.value = { x, y: event.clientY, kind, id }
}

async function hideLibrary() {
  tabMenu.value = null
  await ui.perform(() => settings.patch({ libraryHidden: true }))
}

async function restoreLibrary() {
  tabMenu.value = null
  await ui.perform(() => settings.patch({ libraryHidden: false }))
}

/** 删除分组（本次更新）：组内便签回到未分组，侧边页签和分组视图一并撤掉 */
async function menuDeleteGroup() {
  const id = tabMenu.value?.id
  const group = notes.groups.find((g) => g.id === id)
  tabMenu.value = null
  if (!id || !group) return
  const ok = await ui.ask({ title: '删除分组', text: `删除分组「${group.name}」？组内便签会回到未分组，不会丢失。`, confirmLabel: '删除' })
  if (!ok) return
  await ui.perform(async () => {
    await api.notes.groupDelete(id)
    await notes.load()
    await notes.loadGroups()
  })
  if (ui.groupId === id) ui.groupId = null
}

async function unpinGroup() {
  const id = tabMenu.value?.id
  tabMenu.value = null
  if (!id) return
  await ui.perform(() => notes.pinGroup(id, false))
  if (ui.groupId === id) ui.groupId = null
}

function resetWidth() {
  widthMenu.value = null
  void ui.perform(() => settings.patch({ railWidth: RAIL_DEFAULT }))
}

onMounted(() => document.addEventListener('mousedown', onDocMousedown))
onUnmounted(() => document.removeEventListener('mousedown', onDocMousedown))
// 页签展示数量（A-22）：包含待办、便签库和＋；放不下时按能放下的显示
const limit = computed(() => settings.current?.tabCount ?? 10)
const lists = computed(() => pinnedLists.value.slice(0, Math.max(0, limit.value - 3)))
const showManager = computed(() => limit.value >= 3)
// 收起时长按页签可以拖着整条沿屏幕边缘挪（C-08）：整条都做成拖动区，点一下仍然是展开。
// 「点击便签展开」模式下不设拖动区：mousedown 会先进 Windows 的窗口拖动循环，
// 和 pointerup 里的展开抢窗口——窗口跟着鼠标跑、或停在半路被 settle 当成推到了别的边，面板就乱跳。
// 这个模式下整条收起页签不再可拖（换边可以把展开的面板拖到目标屏幕边缘）。
const draggable = computed(() => (dock.collapsed && settings.current?.expandMode !== 'click' ? true : undefined))

// 便签页签（L-01/L-02）：侧边栏列出全部未删除便签；＋ 新建普通便签并打开
const noteTabs = computed(() => notes.notes.filter((n) => n.showSide && !n.archived).slice(0, Math.max(0, limit.value - 3)))

/** 便签所属分组的标识信息（左下角圆点用）：groupId → 分组 */
function groupOf(note: Note): NoteGroup | null {
  if (!note.groupId) return null
  return notes.groups.find((g) => g.id === note.groupId) ?? null
}

// 分组页签（本次更新）：便签库里“生成到侧边”的分组整块出现，点击直接看组内便签
const groupTabs = computed(() => notes.groups.filter((g) => g.pinned))

// 收起状态下页签数量或显隐变化（右键收起到便签库、归档、删除、隐藏/恢复便签库、调页签栏宽度）
// 都会改变页签内容的高度：贴边条窗口要跟着缩放，不然下面留一段透明死区挡着别的窗口点不了
const stripShape = computed(() => [lists.value.length, noteTabs.value.length, groupTabs.value.length, settings.current?.libraryHidden, settings.current?.tabCount, settings.current?.railWidth])
watch(stripShape, () => {
  if (dock.collapsed) dock.restrip()
})

// 新增便签弹窗（本次更新）：和便签库的新增便签同一个弹窗，可填名称/类型/分组
const createOpen = ref(false)

// 点击展开（本次更新）：「点击便签展开」模式下，收起状态点按页签 = 展开。
// 拖动区已经关掉（见上面的 draggable），click 本可以正常到达；这里仍用 pointerdown/up 判定
// （400ms 内、位移小于 8px 视为一次点击），长按拖页签排序时不会误展开。
let railDownAt = 0
let railDownX = 0
let railDownY = 0

function railPointerdown(event: PointerEvent) {
  railDownAt = Date.now()
  railDownX = event.clientX
  railDownY = event.clientY
}

function railPointerup(event: PointerEvent) {
  if (!dock.collapsed || settings.current?.expandMode !== 'click') return
  if (Date.now() - railDownAt > 400) return
  if (Math.hypot(event.clientX - railDownX, event.clientY - railDownY) > 8) return
  void dock.expand()
}

async function onCreated(noteId: string) {
  createOpen.value = false
  await notes.load()
  void notes.loadGroups()
  ui.library = false
  ui.groupId = null
  ui.noteId = noteId
}

/** 回到待办列表：把便签/库/分组三个视图都退出 */
function todosClick() {
  ui.library = false
  ui.noteId = null
  ui.groupId = null
  todos.open('today')
}

function openNote(note: { id: string }) {
  // 从便签库切过来时把库视图关掉：否则关掉这条便签会落回便签库而不是待办列表
  ui.library = false
  ui.groupId = null
  ui.noteId = note.id
}

function openGroup(group: { id: string }) {
  ui.library = false
  ui.noteId = null
  ui.groupId = group.id
}

onMounted(() => {
  void notes.load()
  void notes.loadGroups()
  void notes.start()
  document.addEventListener('pointermove', holdMove)
  document.addEventListener('pointerup', holdEnd)
  document.addEventListener('pointercancel', holdEnd)
})
onUnmounted(() => {
  document.removeEventListener('pointermove', holdMove)
  document.removeEventListener('pointerup', holdEnd)
  document.removeEventListener('pointercancel', holdEnd)
  notes.stop()
})
onUnmounted(() => notes.stop())
</script>

<template>
  <nav class="rail" :class="[side, { floating }]" :data-tauri-drag-region="draggable" @click="dock.expand()" @contextmenu.prevent="openWidthMenu($event)" @pointerdown="railPointerdown" @pointerup="railPointerup">
    <span v-if="side !== 'top'" class="resize-handle" :class="side" title="拖动调整页签栏宽度" @pointerdown.prevent="startResize" />
    <!-- 待办页签左上角的提醒角标（原版位置）：压在第一个页签的左上角、略微悬出；展开后走顶栏铃铛角标 -->
    <span v-if="badge > 0" class="corner-badge">{{ badge > 99 ? '99+' : badge }}</span>
    <button class="tab category short" :class="{ active: onTodos }" title="待办" :data-tauri-drag-region="draggable" @click="todosClick" @contextmenu.stop.prevent="openTabMenu($event, 'other')">
      待办
    </button>
    <button
      v-for="(list, index) in lists"
      :key="list.id"
      class="tab category pinned"
      :class="{ active: !ui.noteId && !ui.library && todos.view === 'list' && todos.listId === list.id }"
      :title="list.name"
      :data-tauri-drag-region="draggable"
      @click.stop="listClick(list)"
      @contextmenu.stop.prevent="openTabMenu($event, 'list', list.id)"
      @pointerdown="holdStart('list', index, $event)"
      @pointermove="holdMove($event)"
      @pointerup="holdEnd"
      @pointercancel="holdEnd"
    >
      <span class="list-name">{{ list.name }}</span>
      <span v-if="dragLine === index && holdKind === 'list'" class="drop-line" />
      <span v-if="dragLine === index + 1 && index === lists.length - 1 && holdKind === 'list'" class="drop-line bottom" />
    </button>
    <button
      v-for="(note, index) in noteTabs"
      :key="note.id"
      class="tab category note-tab"
      :class="{ active: ui.noteId === note.id }"
      :title="`${note.kind === 'timeline' ? '时间轴' : '普通'}便签：${note.title}`"
      @click.stop="noteClick(note)"
      @contextmenu.stop.prevent="openTabMenu($event, 'note', note.id)"
      @pointerdown="holdStart('note', index, $event)"
      @pointermove="holdMove($event)"
      @pointerup="holdEnd"
      @pointercancel="holdEnd"
    >
      <span class="list-name">{{ note.title || '无标题' }}</span>
      <span v-if="groupOf(note)" class="grp-dot" :title="`分组：${groupOf(note)?.name}`" />
      <span v-if="dragLine === index && holdKind === 'note'" class="drop-line" />
      <span v-if="dragLine === index + 1 && index === noteTabs.length - 1 && holdKind === 'note'" class="drop-line bottom" />
    </button>
    <button
      v-for="group in groupTabs"
      :key="group.id"
      class="tab category group-tab"
      :class="{ active: !ui.noteId && !ui.library && ui.groupId === group.id }"
      :title="`分组：${group.name}`"
      @click.stop="groupClick(group)"
      @contextmenu.stop.prevent="openTabMenu($event, 'group', group.id)"
    >
      <span class="list-name">{{ group.name }}</span>
      <span class="grp-tab-ic" title="分组"><Icon name="book" :size="9" /></span>
    </button>
    <div v-if="showManager" class="manager">
      <button v-if="!settings.current?.libraryHidden" class="tab action library" :class="{ active: ui.library }" title="便签库（列出全部便签）" @click.stop="openLibrary" @contextmenu.stop.prevent="openTabMenu($event, 'library')">便签库</button>
      <button class="tab action add" title="新建便签" @click.stop="createOpen = true"><Icon name="plus" :size="14" :stroke="1.6" /></button>
    </div>
    <div v-if="widthMenu" class="rail-menu" :style="{ left: `${widthMenu.x}px`, top: `${widthMenu.y}px` }">
      <button class="rail-menu-item" @click="resetWidth">恢复默认宽度</button>
    </div>
    <NoteCreateDialog v-if="createOpen" @close="createOpen = false" @created="onCreated" />
    <PrivacyLockDialog v-if="privacyDlg" :mode="privacyDlg.mode" @done="onPrivacyDone" @close="privacyDlg = null" />
    <div v-if="tabMenu" class="rail-menu" :style="{ left: `${tabMenu.x}px`, top: `${tabMenu.y}px` }">
      <button v-if="tabMenu.kind === 'library'" class="rail-menu-item" @click="hideLibrary">隐藏便签库</button>
      <button v-if="tabMenu.kind === 'group'" class="rail-menu-item" @click="unpinGroup">从侧边收起</button>
      <button v-if="tabMenu.kind === 'group'" class="rail-menu-item danger" @click="menuDeleteGroup">删除分组</button>
      <button v-if="tabMenu.kind === 'group' || tabMenu.kind === 'note' || tabMenu.kind === 'list'" class="rail-menu-item" @click="menuRename">重命名</button>
      <template v-if="tabMenu.kind === 'note'">
        <button class="rail-menu-item" @click="menuTogglePin">{{ currentNotePinned ? '取消置顶' : '置顶' }}</button>
        <button class="rail-menu-item" @click="menuDuplicateNote">复制</button>
        <button class="rail-menu-item" title="从侧边收起，便签保留在便签库里" @click="menuNoteToLibrary">收起到便签库</button>
        <button class="rail-menu-item" @click="menuArchiveNote">归档</button>
        <button class="rail-menu-item" @click="menuExportNote">导出</button>
        <button class="rail-menu-item" @click="menuToggleLock">{{ currentMenuNote()?.locked ? '解除隐藏锁' : '隐藏锁' }}</button>
        <p class="rail-menu-hint">移动到分组</p>
        <button class="rail-menu-item" @click="menuMoveToGroup(null)">未分组</button>
        <button v-for="g in notes.groups" :key="g.id" class="rail-menu-item" @click="menuMoveToGroup(g.id)">{{ g.name }}</button>
        <button class="rail-menu-item danger" @click="menuDeleteNote">删除</button>
      </template>
      <button v-if="tabMenu.kind !== 'library' && settings.current?.libraryHidden" class="rail-menu-item" @click="restoreLibrary">恢复便签库</button>
    </div>
    <div v-if="renaming" class="rail-menu rename-box" @contextmenu.stop :style="{ left: `${renaming.x}px`, top: `${renaming.y}px` }">
      <input
        ref="renameInputEl"
        v-model="renaming.title"
        class="rename-input"
        maxlength="20"
        :placeholder="renaming.kind === 'group' ? '分组名称' : renaming.kind === 'list' ? '清单名称' : '便签名称'"
        @keydown.enter.prevent="confirmRename"
        @keydown.esc.prevent="renaming = null"
      />
      <div class="rename-btns">
        <button @click="renaming = null">取消</button>
        <button class="primary" :disabled="!renaming.title.trim()" @click="confirmRename">确定</button>
      </div>
    </div>
  </nav>
</template>

<style scoped>
.rail {
  --tab-corner: calc(9px * var(--scale));
  position: relative;
  z-index: 20;
  display: flex;
  flex-direction: column;
  align-items: stretch;
  /* 比外壳高出顶部的留白，顶到窗口顶部；上内边距是第一个页签离窗口顶部的距离 */
  top: calc(-1 * var(--win-top, 0px));
  height: calc(100% + var(--win-top, 0px));
  min-width: 0;
  min-height: 0;
  gap: calc(6px * var(--scale));
  padding-top: var(--rail-offset);
  background: transparent;
  /* 长按拖动排序时不让页签文字进入选区 */
  user-select: none;
}

.manager {
  display: flex;
  flex-direction: column;
  gap: calc(6px * var(--scale));
}

/* 圆角只在背离屏幕边缘的一侧：贴右边缘时圆左边，贴左边缘时圆右边，贴顶时圆下面 */
.rail.left .tab {
  border-radius: var(--tab-corner) 0 0 var(--tab-corner);
}

.rail.right .tab {
  border-radius: 0 var(--tab-corner) var(--tab-corner) 0;
}

.rail.top .tab {
  border-radius: 0 0 var(--tab-corner) var(--tab-corner);
}

/* 浮在桌面上（没贴住屏幕边缘）时，页签坐在面板上沿：圆角朝上，底边贴住面板。
   从面板圆角的末端往右一点开始，别压在面板的圆角上。
   这是用户定的行为；贴住屏幕边缘时仍旧朝下（圆角背离屏幕边缘）。 */
.rail.top.floating {
  align-items: flex-end;
  padding-left: calc(var(--r-panel) + 2px);
}

.rail.top.floating .tab {
  border-radius: var(--tab-corner) var(--tab-corner) 0 0;
}

.tab {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  width: var(--rail-w);
  min-height: calc(36px * var(--scale));
  padding: calc(8px * var(--scale)) calc(6px * var(--scale)) calc(8px * var(--scale)) calc(8px * var(--scale));
  overflow: hidden;
  color: var(--fc-tab);
  /* 页签字号（A-21）：设置 13 号对应实测的 11.5 号，往大按比例放大 */
  font-size: calc(11.5px * var(--scale) * var(--tab-scale, 1));
  font-weight: 500;
  line-height: calc(15px * var(--scale));
  white-space: nowrap;
  text-overflow: ellipsis;
  /* 底色跟着面板透明度一起变透（--rail-opacity） */
  background: color-mix(in srgb, var(--rail-surface) calc(var(--rail-opacity) * 100%), transparent);
}

/* 待办这类页签：字小一号、常规字重；两个字的短标题把字间距拉开一点 */
.tab.category {
  padding-inline: calc(1px * var(--scale));
  font-size: calc(10.5px * var(--scale) * var(--tab-scale, 1));
  font-weight: 400;
}

.tab.category.short {
  letter-spacing: 0.14em;
}

/* 固定清单的页签：名字居中（同待办页签），超长的省略 */
.tab.pinned {
  justify-content: center;
}

.list-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

/* 宽度拖动手柄：贴在页签栏背向屏幕边缘的那一侧，8 像素宽的隐形条。
   往里挪 4 像素：窗口最外圈约 4 像素是系统原生的缩放边框（tao 对无边框可缩放窗口的
   WM_NCHITTEST 命中带），把手压在上面会两边一起拖——原生循环还会吞掉 pointerup，
   宽度存不下来，窗口也会跟着乱。 */
.resize-handle {
  position: absolute;
  top: 0;
  bottom: 0;
  width: 8px;
  cursor: col-resize;
  z-index: 30;
}

.resize-handle.left {
  left: 4px;
}

.resize-handle.right {
  right: 4px;
}

.rail-menu-hint {
  margin: 4px 4px 0;
  color: var(--text-3);
  font-size: 10.5px;
}

.rail-menu {
  position: fixed;
  z-index: 80;
  min-width: 130px;
  padding: 4px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--raised);
  box-shadow: 0 10px 24px var(--shadow);
}

.rail-menu-item {
  display: block;
  width: 100%;
  min-height: 26px;
  padding: 0 8px;
  border-radius: 6px;
  color: var(--text-1);
  font-size: 11.5px;
  text-align: left;
}

.rail-menu-item:hover {
  background: var(--hover);
}

.rail-menu-item.danger {
  color: var(--danger);
}

.rail-menu-item.danger:hover {
  background: var(--danger-tint);
  color: var(--danger);
}

/* 重命名小窗（本次更新）：输入框 + 取消/确定 */
.rename-box {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px;
}

.rename-input {
  width: 170px;
  height: 26px;
  padding: 0 8px;
  border: 1px solid var(--input-border);
  border-radius: 6px;
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 11.5px;
}

.rename-input:focus {
  outline: 0;
  border-color: var(--accent);
}

.rename-btns {
  display: flex;
  justify-content: flex-end;
  gap: 6px;
}

.rename-btns button {
  height: 24px;
  padding: 0 10px;
  border: 1px solid var(--line);
  border-radius: 6px;
  color: var(--text-2);
  font-size: 11px;
}

.rename-btns button:hover {
  background: var(--hover);
  color: var(--text-1);
}

.rename-btns button.primary {
  background: var(--accent);
  border-color: var(--accent);
  color: #ffffff;
}

.rename-btns button.primary:disabled {
  opacity: 0.45;
}

/* 页签消息角标：右上小圆点数字 */
/* 待办页签左上角提醒角标（原版：贴边时角标长在“待办”页签的左上角、略微悬出） */
.corner-badge {
  position: absolute;
  top: calc(var(--rail-offset) - 8px);
  left: 2px;
  z-index: 6;
  padding: 1px 5px;
  border-radius: 999px;
  background: var(--remind, #e05a5a);
  color: #fff;
  font-size: 9px;
  line-height: 1.2;
  font-weight: 600;
  pointer-events: none;
}

.badge {
  position: absolute;
  top: calc(2px * var(--scale));
  right: calc(3px * var(--scale));
  min-width: calc(14px * var(--scale));
  height: calc(14px * var(--scale));
  padding: 0 calc(3px * var(--scale));
  border-radius: 999px;
  background: var(--remind);
  color: #ffffff;
  font-size: calc(9px * var(--scale));
  font-weight: 650;
  line-height: calc(14px * var(--scale));
  text-align: center;
}

.tab {
  position: relative;
}

/* 便签库和＋是操作按钮，矮一点，没有内边距（同原版） */
.tab.action {
  flex: none;
  min-height: calc(30px * var(--scale));
  padding: 0;
}

.tab.add {
  display: grid;
  place-items: center;
  line-height: 1;
  color: var(--accent-strong);
  background: color-mix(in srgb, var(--rail-add-surface) calc(var(--rail-opacity) * 100%), transparent);
}

.tab:not(.active):not(:disabled):hover {
  color: var(--rail-label-hover);
  background: color-mix(in srgb, var(--rail-hover) calc(var(--rail-opacity) * 100%), transparent);
}

.tab.active {
  background: var(--accent);
  color: var(--on-accent);
}

/* 贴顶边缘：横着排成一条。页签 64 宽 30 高，便签库按内容宽度，＋ 32 宽；条高 32，不加字间距 */
.rail.top {
  flex-direction: row;
  align-items: flex-start;
  top: 0;
  width: max-content;
  max-width: 100%;
  height: var(--rail-h);
  padding-top: 0;
}

.rail.top .manager {
  flex-direction: row;
  align-items: flex-start;
}

.rail.top .tab.category {
  flex: 0 0 calc(64px * var(--scale));
  width: calc(64px * var(--scale));
  min-width: calc(64px * var(--scale));
  max-width: calc(104px * var(--scale));
  height: calc(30px * var(--scale));
  min-height: calc(30px * var(--scale));
  padding: 0 calc(8px * var(--scale));
  letter-spacing: 0;
}

.rail.top .tab.action {
  flex: 0 0 calc(32px * var(--scale));
  width: calc(32px * var(--scale));
  min-width: calc(32px * var(--scale));
  height: calc(30px * var(--scale));
  min-height: calc(30px * var(--scale));
  padding: 0;
}

.rail.top .tab.library {
  flex-basis: auto;
  width: auto;
  padding: 0 calc(8px * var(--scale));
}

/* 暂时不能用的页签保持原来的样子，不显灰 */
.tab:disabled {
  opacity: 1;
  cursor: default;
}

.note-tab {
  position: relative;
  font-size: calc(11px * var(--scale));
}

/* 便签属于分组时，页签左下角的小圆点标识（悬停看分组名） */
.grp-dot {
  position: absolute;
  left: 4px;
  bottom: 3px;
  width: 6px;
  height: 6px;
  border-radius: 999px;
  background: var(--accent);
  opacity: 0.9;
}

/* 分组页签左下角的分组标识小图标 */
.grp-tab-ic {
  position: absolute;
  left: 4px;
  bottom: 3px;
  color: inherit;
  opacity: 0.85;
}

.group-tab {
  overflow: visible;
}

.note-tab.active {
  background: var(--accent);
  color: var(--on-accent);
}

.note-tab.active .list-name {
  color: var(--on-accent);
}

/* 长按拖动中：抓取手势光标 */
:global(body.rail-note-dragging) {
  cursor: grabbing !important;
}
:global(body.rail-note-dragging *) {
  cursor: grabbing !important;
}

/* 被拖动的页签浮起跟随；其余页签平滑让位 */
.rail .tab {
  transition: transform 0.15s ease;
}
.rail .tab.drag-ghost {
  transition: none;
  z-index: 30;
  box-shadow: 0 4px 14px rgba(0, 0, 0, 0.25);
}

/* 主题色落位线（K-05 / O-12）：长按拖动排序时表示放置位置 */
.drop-line {
  position: absolute;
  top: -1px;
  left: 2px;
  right: 2px;
  height: 2px;
  background: var(--accent);
  pointer-events: none;
}

/* 插到最后一页签后面时，线画在底边 */
.drop-line.bottom {
  top: auto;
  bottom: -1px;
}
</style>