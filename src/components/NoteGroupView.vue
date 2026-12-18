<script setup lang="ts">
// 便签分组视图（本次更新，对齐原版）：面包屑 + 搜索 + 全选 + 显示模式（仅标题/标题和内容/列表）
// + 便签卡片（侧边显示开关）+ 右键菜单（打开/重命名/移除分组/归档/删除）+ 批量操作。
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue'
import { api } from '../lib/api'
import { useNotes } from '../stores/notes'
import { useUi } from '../stores/ui'
import Icon from './Icon.vue'
import PrivacyLockDialog from './PrivacyLockDialog.vue'
import type { Note } from '../types'
import { duplicateNote, exportNoteText } from '../lib/noteActions'

const props = defineProps<{ groupId: string }>()

const notes = useNotes()
const ui = useUi()

// ---- 右键菜单（本次更新，对齐原版）：打开/重命名/移除分组/归档/删除 ----
const noteMenu = ref<{ x: number; y: number; note: Note } | null>(null)
const noteMenuEl = ref<HTMLElement | null>(null)
const renaming = ref(false)
const renameDraft = ref('')

function openNoteMenu(event: MouseEvent, note: Note) {
  noteMenu.value = { x: event.clientX, y: event.clientY, note }
  void nextTick(() => {
    const el = noteMenuEl.value
    if (!el) return
    const maxX = window.innerWidth - el.offsetWidth - 6
    const maxY = window.innerHeight - el.offsetHeight - 6
    el.style.left = `${Math.min(Math.max(6, event.clientX), maxX)}px`
    el.style.top = `${Math.min(Math.max(6, event.clientY), maxY)}px`
  })
}

// ---- 复制/导出/隐藏锁（对齐原版右键，共用动作在 noteActions）----
const privacyDlg = ref<null | { mode: 'setup' | 'verify' | 'clear'; noteId?: string }>(null)

async function menuDuplicate(note: Note) {
  await duplicateNote(note)
}

async function menuExport(note: Note) {
  await exportNoteText(note)
}

async function menuToggleLock(note: Note) {
  if (note.locked) {
    privacyDlg.value = { mode: 'verify', noteId: note.id }
    return
  }
  const configured = await api.privacy.status().catch(() => false)
  if (!configured) {
    privacyDlg.value = { mode: 'setup', noteId: note.id }
    return
  }
  await ui.perform(() => api.notes.setLocked(note.id, true))
  await notes.load()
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

function closeNoteMenu() {
  noteMenu.value = null
  renaming.value = false
}

const renameTarget = ref<Note | null>(null)

function menuRename(note: Note, x: number, y: number) {
  renaming.value = true
  renameTarget.value = note
  renameDraft.value = note.title
  noteMenu.value = null
  renameMenuPos.value = { x, y }
  void nextTick(() => renameInputEl.value?.focus())
}

const renameInputEl = ref<HTMLInputElement | null>(null)
const renameMenuPos = ref({ x: 0, y: 0 })

async function applyRename() {
  const note = renameTarget.value
  if (!note) return
  const title = renameDraft.value.trim()
  if (title) await api.notes.update(note.id, { title })
  renaming.value = false
  closeNoteMenu()
  await notes.load()
}

async function menuRemoveFromGroup(note: Note) {
  await api.notes.setGroup(note.id, null)
  noteMenu.value = null
  await notes.load()
  ui.notify('已移出分组（便签保留在便签库）')
}

async function menuArchive(note: Note) {
  await api.notes.setArchived(note.id, true)
  noteMenu.value = null
  await notes.load()
  ui.notify('已归档')
}

async function menuDelete(note: Note) {
  const ok = await ui.ask({
    title: `删除便签“${note.title || '无标题'}”？`,
    text: '删除后可在回收站恢复。',
    confirmLabel: '删除',
    danger: true,
  })
  if (!ok) return
  await api.notes.trash(note.id)
  noteMenu.value = null
  await notes.load()
  void notes.loadGroups()
}

// 点外面关闭右键菜单（卸载时清理）
onMounted(() => document.addEventListener('mousedown', closeNoteMenu))
onUnmounted(() => document.removeEventListener('mousedown', closeNoteMenu))

// ---- 快捷添加便签：直接建到本分组里，不上侧边页签 ----
const newName = ref('')
const adding = ref(false)

async function quickAdd() {
  if (adding.value) return
  adding.value = true
  try {
    const created = await api.notes.create('doc', newName.value.trim() || '无标题便签')
    await api.notes.setGroup(created.id, props.groupId)
    await api.notes.setSide(created.id, false)
    await notes.load()
    void notes.loadGroups()
    newName.value = ''
    ui.notify('已创建并加入本分组，点开即可编辑')
  } catch (error) {
    ui.notify(String(error))
  }
  adding.value = false
}

/** 分组重命名（对齐侧栏页签改名）：头部「重命名」按钮或双击组名进原地输入，回车/失焦确认，Esc 取消 */
const renameOpen = ref(false)
const renameValue = ref('')
const renameEl = ref<HTMLInputElement | null>(null)

function bindRenameEl(el: unknown) {
  renameEl.value = (el as HTMLInputElement | null) ?? null
}

function startRename() {
  if (!group.value) return
  renameValue.value = group.value.name
  renameOpen.value = true
  void nextTick(() => renameEl.value?.focus())
}

async function commitRename() {
  if (!renameOpen.value) return
  const g = group.value
  renameOpen.value = false
  if (!g) return
  const title = renameValue.value.trim()
  if (!title) return
  if (title.length > 20) {
    ui.notify('名称最多 20 个字符')
    return
  }
  await ui.perform(async () => {
    await api.notes.groupRename(g.id, title)
    await notes.loadGroups()
  })
}

/** 删除分组：组内便签回到未分组 */
async function deleteGroup() {
  const g = group.value
  if (!g) return
  const ok = await ui.ask({ title: '删除分组', text: `删除分组「${g.name}」？组内便签会回到未分组，不会丢失。`, confirmLabel: '删除' })
  if (!ok) return
  await api.notes.groupDelete(g.id)
  await notes.load()
  void notes.loadGroups()
  ui.groupId = null
  ui.notify('分组已删除，组内便签回到未分组')
}

const group = computed(() => notes.groups.find((g) => g.id === props.groupId) ?? null)
const list = computed(() => {
  const items = notes.notes.filter((n) => n.groupId === props.groupId && !n.archived)
  const q = search.value.trim()
  const hit = q ? items.filter((n) => (n.title || '无标题').includes(q)) : items
  return [...hit].sort((a, b) => Number(b.pinned) - Number(a.pinned) || (a.updatedAt < b.updatedAt ? 1 : -1))
})

const search = ref('')
const modeOpen = ref(false) // 显示方式菜单
const selected = ref<Set<string>>(new Set())
const displayMode = ref<'title' | 'titleContent' | 'list'>('titleContent')

const allSelected = computed(() => list.value.length > 0 && list.value.every((n) => selected.value.has(n.id)))

function toggleSelectAll() {
  if (allSelected.value) selected.value = new Set()
  else selected.value = new Set(list.value.map((n) => n.id))
}

function toggleSelect(id: string) {
  const next = new Set(selected.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  selected.value = next
}

async function bulkRemoveFromGroup() {
  for (const id of selected.value) await api.notes.setGroup(id, null)
  selected.value = new Set()
  await notes.load()
  ui.notify('已移出分组')
}

async function bulkArchive() {
  for (const id of selected.value) await api.notes.setArchived(id, true)
  selected.value = new Set()
  await notes.load()
  ui.notify('已归档')
}

async function bulkDelete() {
  const ok = await ui.ask({ title: `删除选中的 ${selected.value.size} 条便签？`, text: '删除后可在回收站恢复。', confirmLabel: '删除', danger: true })
  if (!ok) return
  for (const id of selected.value) await api.notes.trash(id)
  selected.value = new Set()
  await notes.load()
  void notes.loadGroups()
  ui.notify('已删除')
}

function open(note: Note) {
  ui.noteId = note.id
}

async function unpin() {
  await notes.pinGroup(props.groupId, false)
  ui.groupId = null
}

function backToLibrary() {
  ui.library = true
  ui.groupId = null
}

/** 内容预览：doc 便签剥掉 HTML 取前 60 字；时间轴显示「时间轴便签」 */
function previewOf(note: Note): string {
  if (note.kind === 'timeline') return '时间轴便签'
  const text = (note.content || '').replace(/<[^>]*>/g, ' ').replace(/\s+/g, ' ').trim()
  return text ? text.slice(0, 60) : ''
}

/** 侧边显示开关：写库后刷新（对齐本页其他操作的走法） */
async function toggleSide(note: Note) {
  await api.notes.setSide(note.id, !note.showSide)
  await notes.load()
}

</script>

<template>
  <main class="group-view">
    <!-- 面包屑：便签库 › 分组名（点便签库回库） -->
    <header class="gv-head">
      <button class="gv-crumb-root" @click="backToLibrary">便签库</button>
      <span class="gv-crumb-sep">›</span>
      <input
        v-if="renameOpen"
        :ref="bindRenameEl"
        v-model="renameValue"
        class="gv-crumb-name gv-rename-input"
        maxlength="20"
        title="回车确认，Esc 取消"
        @keydown.enter.prevent="commitRename"
        @keydown.esc.prevent="renameOpen = false"
        @blur="commitRename"
      />
      <span v-else class="gv-crumb-name" title="双击改名" @dblclick="startRename">{{ group?.name ?? '分组' }}</span>
      <span class="gv-flex" />
      <button class="gv-mini" title="重命名分组" @click="startRename">重命名</button>
      <button class="gv-mini" title="从侧边收起" @click="unpin">从侧边收起</button>
      <button class="gv-mini danger" title="删除分组（组内便签回到未分组）" @click="deleteGroup">删除分组</button>
    </header>

    <!-- 搜索当前分组的便签 -->
    <div class="gv-search-row">
      <input v-model="search" class="gv-search-input" placeholder="搜索当前分组的便签或分组" />
    </div>

    <!-- 工具行：全选 + 显示模式 + 批量操作 -->
    <div class="gv-tools">
      <label class="gv-check">
        <input type="checkbox" :checked="allSelected" @change="toggleSelectAll" />
        全选
      </label>
      <span class="gv-flex" />
      <div class="gv-mode-wrap">
        <button class="gv-mini" title="显示方式" @click="modeOpen = !modeOpen"><Icon name="sliders" :size="13" /></button>
        <div v-if="modeOpen" class="gv-mode-menu" @mousedown.stop>
          <button class="gv-mode-item" :class="{ on: displayMode === 'title' }" @click="displayMode = 'title'; modeOpen = false">仅标题</button>
          <button class="gv-mode-item" :class="{ on: displayMode === 'titleContent' }" @click="displayMode = 'titleContent'; modeOpen = false">标题和内容 <Icon v-if="displayMode === 'titleContent'" name="check" :size="12" /></button>
          <button class="gv-mode-item" :class="{ on: displayMode === 'list' }" @click="displayMode = 'list'; modeOpen = false">列表</button>
        </div>
      </div>
      <template v-if="selected.size">
        <button class="gv-mini" @click="bulkRemoveFromGroup">移除分组</button>
        <button class="gv-mini" @click="bulkArchive">归档</button>
        <button class="gv-mini danger" @click="bulkDelete">删除</button>
      </template>
    </div>

    <!-- 新建便签（进本分组） -->
    <div class="gv-add">
      <input
        v-model="newName"
        class="gv-add-input"
        placeholder="快速添加便签到本分组，回车创建"
        maxlength="20"
        @keydown.enter="quickAdd"
      />
      <button class="gv-add-btn" :disabled="adding" @click="quickAdd">＋ 添加</button>
    </div>

    <!-- 便签卡片（三种显示模式） -->
    <div class="gv-list">
      <!-- 列表模式 -->
      <template v-if="displayMode === 'list'">
        <button v-for="n in list" :key="n.id" class="gv-row" @click="open(n)" @contextmenu.prevent="openNoteMenu($event, n)">
          <span class="gv-nic">{{ n.kind === 'timeline' ? '⏱' : '📝' }}</span>
          <span class="gv-name">{{ n.title || '无标题' }}</span>
          <span class="gv-time">{{ n.updatedAt.slice(0, 10) }}</span>
        </button>
      </template>
      <!-- 仅标题 / 标题和内容：卡片式 -->
      <template v-else>
        <div
          v-for="n in list"
          :key="n.id"
          class="gv-card"
          :class="{ selected: selected.has(n.id) }"
          @click="open(n)"
          @contextmenu.prevent="openNoteMenu($event, n)"
        >
          <input type="checkbox" class="gv-check" :checked="selected.has(n.id)" @click.stop="toggleSelect(n.id)" @dblclick.stop />
          <div class="gv-card-main">
            <span class="gv-ic">{{ n.kind === 'timeline' ? '⏱' : '📝' }}</span>
            <span class="gv-name">{{ n.title || '无标题' }}</span>
            <p v-if="displayMode === 'titleContent' && previewOf(n)" class="gv-preview">{{ previewOf(n) }}</p>
          </div>
          <span class="gv-switch" :class="{ on: n.showSide }" title="显示到侧边页签" @click.stop="toggleSide(n)"><i /></span>
        </div>
      </template>
      <p v-if="!list.length" class="gv-none">分组里还没有便签。在便签库里新建或把便签归到这个分组。</p>
    </div>
    <!-- 分组里便签的右键菜单：打开 / 重命名 / 移除分组 / 归档 / 删除 -->
    <Teleport to="body">
      <div ref="noteMenuEl" v-if="noteMenu" class="gv-menu" :style="{ left: `${noteMenu.x}px`, top: `${noteMenu.y}px` }" @mousedown.stop>
        <button class="gv-menu-item" @click="open(noteMenu.note); closeNoteMenu()">打开</button>
        <button class="gv-menu-item" @click="menuRename(noteMenu.note, noteMenu.x, noteMenu.y)">重命名</button>
        <button class="gv-menu-item" @click="menuDuplicate(noteMenu.note); closeNoteMenu()">复制</button>
        <button class="gv-menu-item" @click="menuRemoveFromGroup(noteMenu.note); closeNoteMenu()">移除分组</button>
        <button class="gv-menu-item" @click="menuExport(noteMenu.note); closeNoteMenu()">导出</button>
        <button class="gv-menu-item" @click="menuToggleLock(noteMenu.note); closeNoteMenu()">{{ noteMenu.note.locked ? '解除隐藏锁' : '隐藏锁' }}</button>
        <button class="gv-menu-item" @click="menuArchive(noteMenu.note); closeNoteMenu()">归档</button>
        <button class="gv-menu-item danger" @click="menuDelete(noteMenu.note)">删除</button>
      </div>
    </Teleport>
    <PrivacyLockDialog v-if="privacyDlg" :mode="privacyDlg.mode" @done="onPrivacyDone" @close="privacyDlg = null" />
    <!-- 重命名输入（原地） -->
    <Teleport to="body">
      <div v-if="renaming && renameTarget" class="gv-rename" :style="{ left: `${renameMenuPos.x}px`, top: `${renameMenuPos.y}px` }" @mousedown.stop>
        <input ref="renameInputEl" v-model="renameDraft" class="gv-rename-input" maxlength="20" @keydown.enter="applyRename" @keydown.esc="renaming = false; closeNoteMenu()" />
        <button class="gv-rename-ok" @click="applyRename">确定</button>
      </div>
    </Teleport>
  </main>
</template>

<style scoped>
.group-view {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
}

.gv-head {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 12px 16px 8px;
}

.gv-crumb-root {
  color: var(--text-2);
  font-size: calc(13px * var(--scale));
}

.gv-crumb-root:hover {
  color: var(--accent-strong);
  text-decoration: underline;
}

.gv-crumb-sep {
  color: var(--text-3);
}

.gv-crumb-name {
  overflow: hidden;
  color: var(--text-1);
  font-size: calc(14px * var(--scale));
  font-weight: 700;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 面包屑原地改名输入框：沿用组名字号，边框随面板 */
.gv-rename-input {
  flex: 0 1 auto;
  min-width: 0;
  width: 180px;
  padding: 2px 8px;
  border: 1px solid var(--accent);
  border-radius: calc(7px * var(--scale));
  background: var(--surface-panel);
  color: var(--text-1);
  font-weight: 700;
}

.gv-rename-input:focus {
  outline: none;
}

.gv-flex {
  flex: 1;
}

.gv-mini {
  flex: none;
  padding: 3px 10px;
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.gv-mini:hover {
  background: var(--hover);
  color: var(--text-1);
}

.gv-mini.danger {
  color: var(--danger);
}

.gv-mini.danger:hover {
  background: var(--danger-tint);
}

.gv-search-row {
  display: flex;
  flex: none;
  padding: 0 16px 8px;
}

.gv-search-input {
  flex: 1;
  height: 30px;
  padding: 0 10px;
  border: 1px solid var(--input-border);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
}

.gv-search-input:focus {
  outline: 0;
  border-color: var(--accent);
}

.gv-tools {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 0 16px 6px;
}

.gv-check {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--text-2);
  font-size: calc(11.5px * var(--scale));
  cursor: pointer;
  user-select: none;
}

.gv-mode-wrap {
  position: relative;
}

.gv-mode-menu {
  position: absolute;
  top: calc(100% + 4px);
  right: 0;
  z-index: 40;
  min-width: 140px;
  padding: 4px;
  border: 1px solid var(--line);
  border-radius: calc(8px * var(--scale));
  background: var(--raised);
  box-shadow: 0 8px 20px var(--shadow);
}

.gv-mode-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  width: 100%;
  min-height: 28px;
  padding: 0 10px;
  border-radius: calc(6px * var(--scale));
  color: var(--text-2);
  font-size: calc(12px * var(--scale));
  text-align: left;
}

.gv-mode-item:hover {
  background: var(--hover);
  color: var(--text-1);
}

.gv-mode-item.on {
  color: var(--accent-strong);
}

.gv-add {
  display: flex;
  flex: none;
  align-items: center;
  gap: 6px;
  margin: 0 16px 8px;
  padding: 4px 6px;
  border: 1px solid var(--input-border);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-input);
}

.gv-add-input {
  flex: 1;
  min-width: 0;
  height: 26px;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
}

.gv-add-btn {
  flex: none;
  padding: 3px 10px;
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--accent-strong);
  font-size: calc(11px * var(--scale));
}

.gv-add-btn:hover {
  background: var(--hover);
}

.gv-list {
  flex: 1;
  min-height: 0;
  padding: 0 16px 16px;
  overflow-y: auto;
}

/* 卡片（仅标题/标题和内容模式） */
.gv-card {
  position: relative;
  display: flex;
  align-items: flex-start;
  gap: 8px;
  margin-bottom: 8px;
  padding: 10px 12px;
  border: 1px solid color-mix(in srgb, var(--line) 80%, transparent);
  border-radius: calc(10px * var(--scale));
  background: var(--surface-panel);
  cursor: pointer;
}

.gv-card:hover {
  border-color: var(--accent);
}

.gv-card.selected {
  border-color: var(--accent);
  background: color-mix(in srgb, var(--accent) 8%, var(--surface-panel));
}

.gv-card input[type='checkbox'] {
  flex: none;
  margin-top: 2px;
  accent-color: var(--accent);
}

.gv-card-main {
  display: flex;
  flex: 1;
  min-width: 0;
  flex-direction: column;
  gap: 4px;
}

.gv-preview {
  margin: 0;
  overflow: hidden;
  color: var(--text-3);
  font-size: calc(11px * var(--scale));
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 侧边显示开关（原版样式） */
.gv-switch {
  position: relative;
  flex: none;
  width: 34px;
  height: 18px;
  border: 0;
  border-radius: 999px;
  background: color-mix(in srgb, var(--text-3) 30%, transparent);
  transition: background 0.15s ease;
}

.gv-switch i {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 14px;
  height: 14px;
  border-radius: 999px;
  background: #ffffff;
  transition: left 0.15s ease;
}

.gv-switch.on {
  background: var(--accent);
}

.gv-switch.on i {
  left: 18px;
}

.gv-row {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 8px 10px;
  border-radius: calc(8px * var(--scale));
  text-align: left;
}

.gv-row:hover {
  background: var(--hover);
}

.gv-nic {
  flex: none;
}

.gv-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: var(--text-1);
  font-size: calc(12.5px * var(--scale));
  text-overflow: ellipsis;
  white-space: nowrap;
}

.gv-time {
  flex: none;
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
}

.gv-none {
  margin-top: 24px;
  color: var(--text-3);
  font-size: calc(12px * var(--scale));
  text-align: center;
}

.gv-menu {
  position: fixed;
  z-index: 90;
  min-width: 130px;
  padding: 4px;
  border: 1px solid var(--line);
  border-radius: calc(9px * var(--scale));
  background: var(--raised);
  box-shadow: 0 10px 24px var(--shadow);
  display: flex;
  flex-direction: column;
}

.gv-menu-item {
  min-height: 28px;
  padding: 0 12px;
  border-radius: calc(6px * var(--scale));
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
  text-align: left;
}

.gv-menu-item:hover {
  background: var(--hover);
}

.gv-menu-item.danger {
  color: var(--danger);
}

.gv-menu-item.danger:hover {
  background: color-mix(in srgb, var(--danger) 12%, transparent);
}

/* 重命名浮层 */
.gv-rename {
  position: fixed;
  z-index: 95;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px;
  border: 1px solid var(--line);
  border-radius: calc(8px * var(--scale));
  background: var(--raised);
  box-shadow: 0 10px 24px var(--shadow);
}

.gv-rename-input {
  width: 180px;
  height: 26px;
  padding: 0 8px;
  border: 1px solid var(--input-border);
  border-radius: calc(6px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
}

.gv-rename-input:focus {
  outline: 0;
  border-color: var(--accent);
}

.gv-rename-ok {
  height: 26px;
  padding: 0 10px;
  border: 0;
  border-radius: calc(6px * var(--scale));
  background: var(--accent);
  color: var(--on-accent);
  font-size: 11.5px;
}
</style>
