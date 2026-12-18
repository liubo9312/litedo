<script setup lang="ts">
// 便签库（N 组）：面板内视图，点页签栏的「便签库」进入。
// 新建分组 / 新建便签 / 更多(导出·归档·删除·侧边全部显示·收起) / 搜索 / 全选 / 展示方式。
// 分组行和便签卡上的开关 = 是否在侧边页签栏显示；卡片勾选 = 批量操作对象。
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue'
import { usePanelTeleport } from '../lib/panelTeleport'
import { api } from '../lib/api'
import { useNotes } from '../stores/notes'
import { useUi } from '../stores/ui'
import type { Note, NoteGroup } from '../types'
import NoteCreateDialog from './NoteCreateDialog.vue'
import PrivacyLockDialog from './PrivacyLockDialog.vue'
import { duplicateNote, exportNoteText } from '../lib/noteActions'

const notes = useNotes()
const { target: tpTarget } = usePanelTeleport()
const ui = useUi()

const groups = ref<NoteGroup[]>([])
const search = ref('')
const selected = ref<Set<string>>(new Set())
const moreOpen = ref(false)
/** 归档库视图（查看已归档的便签） */
const archiveMode = ref(false)
const modeOpen = ref(false)
/** 展示方式：仅标题 / 标题和内容 / 列表 */
const cardMode = ref<'titleOnly' | 'titleContent' | 'list'>(
  (localStorage.getItem('litedo.noteCardMode') as 'titleOnly' | 'titleContent' | 'list') || 'titleContent',
)

// 新建便签弹窗
const createOpen = ref(false)
// 新建分组弹窗
const groupOpen = ref(false)
const groupName = ref('')

async function reload() {
  const [list, gs] = await Promise.all([api.notes.list(), api.notes.groupsList()])
  notes.notes = list
  groups.value = gs
  // 分组列表变了就同步给侧边页签（生成到侧边的分组页签跟着增减）
  void notes.loadGroups()
}

onMounted(() => {
  void reload()
  // 弹出菜单点外部关闭
  document.addEventListener('mousedown', onDocMousedown)
})

onUnmounted(() => document.removeEventListener('mousedown', onDocMousedown))

function onDocMousedown(event: MouseEvent) {
  const t = event.target as HTMLElement
  if (!moreOpen.value && !modeOpen.value) return
  if (!t.closest('.menu') && !t.closest('.pill.more') && !t.closest('.mode-btn')) {
    moreOpen.value = false
    modeOpen.value = false
  }
}

const q = computed(() => search.value.trim().toLowerCase())
const strip = (html: string) => html.replace(/<[^>]*>/g, ' ').replace(/&[a-z]+;/g, ' ').replace(/\s+/g, ' ').trim()

const visibleGroups = computed(() => (q.value ? groups.value.filter((g) => g.name.toLowerCase().includes(q.value)) : groups.value))

/** 未归档、且属于当前分组（或未分组）、命中搜索的便签 */
function notesOf(groupId: string | null): Note[] {
  return notes.notes.filter((n) => {
    if (n.archived) return false
    if ((n.groupId ?? null) !== groupId) return false
    if (!q.value) return true
    return n.title.toLowerCase().includes(q.value) || strip(n.content).toLowerCase().includes(q.value)
  })
}

const ungrouped = computed(() => notesOf(null))
const archivedNotes = computed(() =>
  notes.notes
    .filter((n) => n.archived)
    .filter((n) => !q.value || n.title.toLowerCase().includes(q.value) || strip(n.content).toLowerCase().includes(q.value)),
)
const total = computed(() => notes.notes.filter((n) => !n.archived).length)
const allCards = computed(() => [...visibleGroups.value.flatMap((g) => notesOf(g.id)), ...ungrouped.value])
const allChecked = computed(() => allCards.value.length > 0 && allCards.value.every((n) => selected.value.has(n.id)))

// 分组批量勾选（本次更新）：分组也能统一勾选，走「更多 → 删除」一起删
const selectedGroups = ref<Set<string>>(new Set())
const allGroupsChecked = computed(() => visibleGroups.value.length > 0 && visibleGroups.value.every((g) => selectedGroups.value.has(g.id)))

function toggleGroupOne(id: string) {
  const next = new Set(selectedGroups.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  selectedGroups.value = next
}

function toggleAll() {
  if (allChecked.value && allGroupsChecked.value) {
    selected.value = new Set()
    selectedGroups.value = new Set()
  } else {
    selected.value = new Set(allCards.value.map((n) => n.id))
    selectedGroups.value = new Set(visibleGroups.value.map((g) => g.id))
  }
}

function toggleOne(id: string) {
  const next = new Set(selected.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  selected.value = next
}

function preview(note: Note): string {
  if (note.kind === 'timeline') return '时间轴便签'
  const text = strip(note.content)
  return text || '空白便签'
}

function openNote(note: Note) {
  ui.library = false
  ui.noteId = note.id
}

async function setSide(note: Note, show: boolean) {
  await api.notes.setSide(note.id, show)
  void reload()
}

/** 分组行开关：整组一起显示/收起 */
async function setGroupSide(group: NoteGroup, show: boolean) {
  for (const n of notesOf(group.id)) await api.notes.setSide(n.id, show)
  void reload()
}

/** 分组“生成到侧边”（本次更新）：整个分组成为侧边的一个分组页签，点击直接看组内便签 */
async function pinGroup(group: NoteGroup) {
  await api.notes.groupPin(group.id, !group.pinned)
  await reload()
  void notes.loadGroups()
}

/** 进入分组视图（本次更新）：组内便签点分组行进去看，不在首页罗列 */
function enterGroup(group: NoteGroup) {
  ui.library = false
  ui.groupId = group.id
}

/** 删除分组（本次更新）：组内便签回到未分组，不丢数据 */
async function deleteGroup(group: NoteGroup) {
  const ok = await ui.ask({
    title: '删除分组',
    text: `删除分组「${group.name}」？组内便签会回到未分组，不会丢失。`,
    confirmLabel: '删除',
  })
  if (!ok) return
  await api.notes.groupDelete(group.id)
  await reload()
  ui.notify('分组已删除，组内便签回到未分组')
}

// ---- 便签卡右键菜单（本次更新，对齐原版）：置顶/侧边/移动到分组/归档/删除 ----
const noteMenu = ref<{ x: number; y: number; note: Note } | null>(null)
const privacyDlg = ref<null | { mode: 'setup' | 'verify' | 'clear'; noteId?: string }>(null)

function openNoteMenu(event: MouseEvent, note: Note) {
  noteMenu.value = { x: Math.min(event.clientX, window.innerWidth - 180), y: event.clientY, note }
}

async function nmDuplicate() {
  const n = noteMenu.value?.note
  noteMenu.value = null
  if (n) await duplicateNote(n)
}

async function nmExport() {
  const n = noteMenu.value?.note
  noteMenu.value = null
  if (n) await exportNoteText(n)
}

/** 隐藏锁：上锁（首次先设密码）/ 解锁（输密码） */
async function nmToggleLock() {
  const n = noteMenu.value?.note
  if (!n) return
  if (n.locked) {
    noteMenu.value = null
    privacyDlg.value = { mode: 'verify', noteId: n.id }
    return
  }
  const configured = await api.privacy.status().catch(() => false)
  if (!configured) {
    noteMenu.value = null
    privacyDlg.value = { mode: 'setup', noteId: n.id }
    return
  }
  noteMenu.value = null
  await ui.perform(() => api.notes.setLocked(n.id, true))
  await reload()
}

function onPrivacyDone() {
  const { mode, noteId } = privacyDlg.value ?? {}
  privacyDlg.value = null
  void (async () => {
    if (mode === 'setup' && noteId) await ui.perform(() => api.notes.setLocked(noteId, true))
    if (mode === 'verify' && noteId) await ui.perform(() => api.notes.setLocked(noteId, false))
    if (mode === 'clear') ui.notify('隐藏锁已解除，所有便签已解锁')
    await reload()
  })()
}

function closeNoteMenu(event: MouseEvent) {
  if (noteMenu.value && !(event.target as HTMLElement).closest('.lib-menu')) noteMenu.value = null
  if (groupMenu.value && !(event.target as HTMLElement).closest('.lib-menu')) groupMenu.value = null
}

// ---- 分组右键菜单（本次更新）：生成侧边/整组侧边开关/删除 ----
const groupMenu = ref<{ x: number; y: number; group: NoteGroup } | null>(null)

function openGroupMenu(event: MouseEvent, group: NoteGroup) {
  groupMenu.value = { x: Math.min(event.clientX, window.innerWidth - 180), y: event.clientY, group }
}

async function gmPin() {
  const g = groupMenu.value?.group
  groupMenu.value = null
  if (!g) return
  await pinGroup(g)
}

async function gmSide(show: boolean) {
  const g = groupMenu.value?.group
  groupMenu.value = null
  if (!g) return
  await setGroupSide(g, show)
}

async function gmDelete() {
  const g = groupMenu.value?.group
  groupMenu.value = null
  if (!g) return
  await deleteGroup(g)
}

/** 分组重命名（对齐侧栏页签改名）：右键菜单或双击组名进原地输入，回车/失焦确认，Esc 取消 */
const renameGroup = ref<{ id: string; value: string } | null>(null)
const groupRenameEl = ref<HTMLInputElement | null>(null)

function bindGroupRenameEl(el: unknown) {
  groupRenameEl.value = (el as HTMLInputElement | null) ?? null
}

function startGroupRename(g: NoteGroup) {
  renameGroup.value = { id: g.id, value: g.name }
  void nextTick(() => groupRenameEl.value?.focus())
}

function gmRename() {
  const g = groupMenu.value?.group
  groupMenu.value = null
  if (!g) return
  startGroupRename(g)
}

async function commitGroupRename() {
  const box = renameGroup.value
  renameGroup.value = null
  if (!box) return
  const title = box.value.trim()
  if (!title) return
  if (title.length > 20) {
    ui.notify('名称最多 20 个字符')
    return
  }
  await ui.perform(async () => {
    await api.notes.groupRename(box.id, title)
    await reload()
  })
}

async function nmPin() {
  const n = noteMenu.value?.note
  noteMenu.value = null
  if (!n) return
  await api.notes.update(n.id, { pinned: !n.pinned })
  await reload()
}

async function nmSide() {
  const n = noteMenu.value?.note
  noteMenu.value = null
  if (!n) return
  await api.notes.setSide(n.id, !n.showSide)
  await reload()
}

async function nmArchive() {
  const n = noteMenu.value?.note
  noteMenu.value = null
  if (!n) return
  await api.notes.setArchived(n.id, true)
  await reload()
  ui.notify('已归档，可在归档库找到')
}

async function nmTrash() {
  const n = noteMenu.value?.note
  noteMenu.value = null
  if (!n) return
  const ok = await ui.ask({ title: '删除便签', text: `删除「${n.title || '无标题'}」？可在回收站恢复。`, confirmLabel: '删除' })
  if (!ok) return
  await api.notes.trash(n.id)
  await reload()
}

async function nmMove(groupId: string | null) {
  const n = noteMenu.value?.note
  noteMenu.value = null
  if (!n) return
  await api.notes.setGroup(n.id, groupId)
  await reload()
  void notes.loadGroups()
}

onMounted(() => document.addEventListener('mousedown', closeNoteMenu))
onUnmounted(() => document.removeEventListener('mousedown', closeNoteMenu))

function setMode(m: 'titleOnly' | 'titleContent' | 'list') {
  cardMode.value = m
  localStorage.setItem('litedo.noteCardMode', m)
  modeOpen.value = false
}

/** 创建成功（共享弹窗回调）：刷新并打开新便签 */
async function onCreated(noteId: string) {
  createOpen.value = false
  await reload()
  ui.library = false
  ui.noteId = noteId
}

async function createGroup() {
  const name = groupName.value.trim()
  if (!name) return
  await api.notes.groupCreate(name)
  groupName.value = ''
  groupOpen.value = false
  void reload()
}

async function unarchiveNote(note: Note) {
  await api.notes.setArchived(note.id, false)
  void reload()
}

async function batchArchive() {
  if (!selected.value.size) return ui.notify('请先勾选要归档的便签')
  for (const id of selected.value) await api.notes.setArchived(id, true)
  selected.value = new Set()
  moreOpen.value = false
  ui.notify('已归档')
  void reload()
}

async function batchDelete() {
  // 本次更新：分组勾选也能统一删除（组内便签回到未分组，不丢数据）
  const hasGroups = selectedGroups.value.size > 0
  if (!selected.value.size && !hasGroups) return ui.notify('请先勾选要删除的便签或分组')
  const parts: string[] = []
  if (hasGroups) parts.push(`${selectedGroups.value.size} 个分组（组内便签回到未分组，不丢失）`)
  if (selected.value.size) parts.push(`${selected.value.size} 张便签（可在回收站恢复）`)
  const ok = await ui.ask({ title: '删除', text: `删除选中的 ${parts.join('，以及')}？`, confirmLabel: '删除' })
  if (!ok) return
  for (const gid of selectedGroups.value) await api.notes.groupDelete(gid)
  for (const id of selected.value) await api.notes.trash(id)
  selected.value = new Set()
  selectedGroups.value = new Set()
  moreOpen.value = false
  await reload()
  void notes.loadGroups()
}

async function removeArchived(note: Note) {
  const ok = await ui.ask({ title: '彻底删除', text: `彻底删除已归档的「${note.title || '无标题'}」？不可恢复。`, confirmLabel: '删除' })
  if (!ok) return
  await api.notes.purge(note.id)
  void reload()
}

async function batchExport() {
  if (!selected.value.size) return ui.notify('请先勾选要导出的便签')
  const { save } = await import('@tauri-apps/plugin-dialog')
  const path = await save({ title: '导出便签', defaultPath: `LiteDo-便签-${new Date().toISOString().slice(0, 10)}.json`, filters: [{ name: 'JSON', extensions: ['json'] }] })
  if (!path) return
  const { writeFile } = await import('@tauri-apps/plugin-fs')
  const payload = []
  for (const n of notes.notes) {
    if (!selected.value.has(n.id)) continue
    const item: Record<string, unknown> = { title: n.title, kind: n.kind, content: n.content, createdAt: n.createdAt }
    if (n.kind === 'timeline') item.records = await api.notes.records(n.id)
    payload.push(item)
  }
  await writeFile(path, new TextEncoder().encode(JSON.stringify(payload, null, 2)))
  moreOpen.value = false
  ui.notify('已导出')
}

async function sideAll(show: boolean) {
  await api.notes.setSideAll(show)
  moreOpen.value = false
  void reload()
}
</script>

<template>
  <div class="library">
    <div class="head">
      <button class="pill" @click="groupOpen = true"><span class="pill-ic">📁</span> 新建分组</button>
      <button class="pill" @click="createOpen = true"><span class="pill-ic">＋</span> 新建便签</button>
      <div class="more-wrap">
        <button class="pill more" @click.stop="moreOpen = !moreOpen">···</button>
        <div v-if="moreOpen" class="menu" @click.stop>
          <button class="mi" @click="batchExport">导出</button>
          <button class="mi" @click="batchArchive">归档</button>
          <button class="mi danger" @click="batchDelete">删除</button>
          <span class="mi-sep" />
          <button class="mi" @click="sideAll(true)">侧边全部显示</button>
          <button class="mi" @click="sideAll(false)">侧边全部收起</button>
          <span class="mi-sep" />
          <button class="mi" @click="moreOpen = false; archiveMode = true">查看归档库</button>
        </div>
      </div>
      <span class="count">{{ total }} 张便签</span>
    </div>

    <input v-model="search" class="search" placeholder="搜索分组、便签名称或内容" />

    <div class="allrow">
      <label class="check allcheck"><input type="checkbox" :checked="allChecked" @change="toggleAll" /> 全选</label>
      <div class="mode-wrap">
        <button class="mode-btn" :title="cardMode === 'list' ? '切换为卡片' : '切换为列表'" @click.stop="modeOpen = !modeOpen">
          {{ cardMode === 'list' ? '☰' : '⊞' }}
        </button>
        <div v-if="modeOpen" class="menu right" @click.stop>
          <button class="mi" :class="{ on: cardMode === 'titleOnly' }" @click="setMode('titleOnly')">≡ 仅标题</button>
          <button class="mi" :class="{ on: cardMode === 'titleContent' }" @click="setMode('titleContent')">⊞ 标题和内容 <i v-if="cardMode === 'titleContent'">✓</i></button>
          <button class="mi" :class="{ on: cardMode === 'list' }" @click="setMode('list')">☰ 列表</button>
        </div>
      </div>
    </div>

    <div class="scroll">
      <!-- 归档库（查看已归档便签） -->
      <template v-if="archiveMode">
        <div class="archive-head">
          <b>归档库</b>
          <button class="archive-back" @click="archiveMode = false">返回便签库</button>
        </div>
        <div class="cards titleContent">
          <label v-for="n in archivedNotes" :key="n.id" class="card archive">
            <span class="card-ic">{{ n.kind === 'timeline' ? '⏱' : '📦' }}</span>
            <span class="card-body">
              <span class="card-title">{{ n.title || '无标题' }}</span>
              <span class="card-sub">{{ n.locked ? '🔒 已开启隐藏锁' : preview(n) }}</span>
            </span>
            <span class="archive-ops">
              <button @click="unarchiveNote(n)">恢复</button>
              <button class="del" @click="removeArchived(n)">彻底删除</button>
            </span>
          </label>
          <p v-if="!archivedNotes.length" class="none">归档库是空的。在便签上归档后会出现在这里。</p>
        </div>
      </template>

      <template v-else>
      <template v-if="visibleGroups.length">
        <p class="sec">分组</p>
        <div v-for="g in visibleGroups" :key="g.id" class="group-row" @contextmenu.stop.prevent="openGroupMenu($event, g)">
          <input type="checkbox" class="card-check gcheck" :checked="selectedGroups.has(g.id)" @change="toggleGroupOne(g.id)" @click.stop />
          <input
            v-if="renameGroup?.id === g.id"
            :ref="bindGroupRenameEl"
            v-model="renameGroup.value"
            class="gname-input"
            maxlength="20"
            title="回车确认，Esc 取消"
            @keydown.enter.prevent="commitGroupRename"
            @keydown.esc.prevent="renameGroup = null"
            @blur="commitGroupRename"
            @click.stop
          />
          <span v-else class="gname enter" title="点击进入分组查看组内便签，双击改名" @click.stop="enterGroup(g)" @dblclick.stop.prevent="startGroupRename(g)"><span class="gic">📁</span>{{ g.name }}</span>
          <span class="gcount">{{ g.count }}</span>
          <button
            class="pin"
            :class="{ on: g.pinned }"
            :title="g.pinned ? '撤掉侧边的这个分组页签' : '整个分组生成到侧边，点击页签直接查看组内便签'"
            @click="pinGroup(g)"
          >{{ g.pinned ? '已生成' : '生成到侧边' }}</button>
          <button
            class="switch"
            :class="{ on: notesOf(g.id).length > 0 && notesOf(g.id).every((n) => n.showSide) }"
            :title="`侧边${notesOf(g.id).every((n) => n.showSide) ? '收起' : '显示'}`"
            @click="setGroupSide(g, !notesOf(g.id).every((n) => n.showSide))"
          ><i /></button>
          <button class="gdel" title="删除分组（组内便签回到未分组）" @click="deleteGroup(g)">🗑</button>
        </div>
      </template>

      <p class="sec">未分组便签</p>
      <div class="cards" :class="[cardMode]">
        <label v-for="n in ungrouped" :key="n.id" class="card" :class="{ [cardMode]: true }" @contextmenu.stop.prevent="openNoteMenu($event, n)">
          <input type="checkbox" class="card-check" :checked="selected.has(n.id)" @change="toggleOne(n.id)" @click.stop />
          <button class="switch card-switch" :class="{ on: n.showSide }" :title="n.showSide ? '侧边收起' : '侧边显示'" @click.stop="setSide(n, !n.showSide)"><i /></button>
          <span class="card-body" @click.stop="openNote(n)">
            <span class="card-title"><span class="card-ic">{{ n.kind === 'timeline' ? '⏱' : '📝' }}</span>{{ n.title || '无标题' }}</span>
            <span v-if="cardMode === 'titleContent'" class="card-sub">{{ n.locked ? '🔒 已开启隐藏锁' : preview(n) }}</span>
          </span>
        </label>
        <p v-if="!ungrouped.length" class="none">这里还没有便签</p>
      </div>
      </template>

      <!-- 分组内的便签（本次更新）不再直接罗列在首页：点分组行进入分组视图查看 -->
    </div>

    <!-- 分组右键菜单（本次更新） -->
    <div v-if="groupMenu" class="lib-menu" :style="{ left: `${groupMenu.x}px`, top: `${groupMenu.y}px` }">
      <button class="lib-menu-item" @click="gmRename">重命名分组</button>
      <button class="lib-menu-item" @click="gmPin">{{ groupMenu.group.pinned ? '从侧边收起页签' : '生成到侧边' }}</button>
      <button class="lib-menu-item" @click="gmSide(true)">整组在侧边显示</button>
      <button class="lib-menu-item" @click="gmSide(false)">整组从侧边收起</button>
      <div class="menu-sep" />
      <button class="lib-menu-item danger" @click="gmDelete">删除分组</button>
    </div>

    <!-- 便签卡右键菜单（本次更新） -->
    <div v-if="noteMenu" class="lib-menu" :style="{ left: `${noteMenu.x}px`, top: `${noteMenu.y}px` }">
      <button class="lib-menu-item" @click="nmPin">{{ noteMenu.note.pinned ? '取消置顶' : '置顶' }}</button>
      <button class="lib-menu-item" @click="nmDuplicate">复制</button>
      <button class="lib-menu-item" @click="nmSide">{{ noteMenu.note.showSide ? '从侧边收起' : '在侧边显示' }}</button>
      <button class="lib-menu-item" @click="nmExport">导出</button>
      <button class="lib-menu-item" @click="nmToggleLock">{{ noteMenu.note.locked ? '解除隐藏锁' : '隐藏锁' }}</button>
      <button class="lib-menu-item" @click="nmArchive">归档</button>
      <button class="lib-menu-item danger" @click="nmTrash">删除</button>
      <div class="menu-sep" />
      <p class="menu-hint">移动到分组</p>
      <button class="lib-menu-item" :class="{ cur: noteMenu.note.groupId === null }" @click="nmMove(null)">未分组</button>
      <button v-for="g in visibleGroups" :key="'m' + g.id" class="lib-menu-item" :class="{ cur: noteMenu.note.groupId === g.id }" @click="nmMove(g.id)">{{ g.name }}</button>
    </div>

    <!-- 新建便签（共享弹窗） -->
    <NoteCreateDialog v-if="createOpen" @close="createOpen = false" @created="onCreated" />
    <PrivacyLockDialog v-if="privacyDlg" :mode="privacyDlg.mode" @done="onPrivacyDone" @close="privacyDlg = null" />

    <!-- 新建分组（挂进面板：不压页签栏，见 NoteCreateDialog） -->
    <Teleport :to="tpTarget">
      <div v-if="groupOpen" class="scrim" @click.self="groupOpen = false">
        <div class="dialog small">
          <div class="d-head"><b>新建分组</b><button class="d-x" @click="groupOpen = false">×</button></div>
          <label class="d-label">分组名称</label>
          <input v-model="groupName" class="d-input" placeholder="如：工作便签" @keydown.enter="createGroup" />
          <div class="d-foot">
            <button class="d-btn" @click="groupOpen = false">取消</button>
            <button class="d-btn primary" :disabled="!groupName.trim()" @click="createGroup">确认添加</button>
          </div>
        </div>
      </div>
    </Teleport>
  </div>
</template>

<style scoped>
.library {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  min-height: 0;
  overflow: hidden;
  background: var(--surface-panel);
  font-family: var(--app-font);
}

.head {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 12px 14px 8px;
}

.pill {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 28px;
  padding: 0 12px;
  border: 0;
  border-radius: calc(8px * var(--scale));
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  color: var(--accent-strong);
  font-size: 12px;
  font-weight: 600;
}

.pill:hover {
  background: color-mix(in srgb, var(--accent) 20%, transparent);
}

.pill-ic {
  font-size: 11px;
}

.more-wrap,
.mode-wrap {
  position: relative;
}

.pill.more {
  padding: 0 10px;
  letter-spacing: 1px;
}

.count {
  margin-left: auto;
  color: var(--text-3);
  font-size: 11px;
}

.search {
  flex: none;
  margin: 0 14px 8px;
  height: 30px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 12px;
  padding: 0 10px;
  outline: none;
}

.search:focus {
  border-color: var(--accent);
}

.allrow {
  display: flex;
  flex: none;
  align-items: center;
  padding: 2px 14px 6px;
}

.allcheck {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--text-2);
  font-size: 12px;
  cursor: pointer;
}

.mode-wrap {
  margin-left: auto;
}

.mode-btn {
  display: grid;
  place-items: center;
  width: 26px;
  height: 26px;
  border-radius: calc(6px * var(--scale));
  color: var(--text-2);
  font-size: 13px;
}

.mode-btn:hover {
  background: var(--hover);
}

.menu {
  position: absolute;
  right: 0;
  top: 30px;
  z-index: 40;
  min-width: 132px;
  padding: 4px;
  border: 1px solid var(--line);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 6px 18px rgba(0, 0, 0, 0.13);
}

.mi {
  display: block;
  width: 100%;
  padding: 6px 10px;
  border: 0;
  border-radius: calc(6px * var(--scale));
  background: transparent;
  color: var(--text-2);
  font-size: 12px;
  text-align: left;
}

.mi:hover {
  background: var(--hover);
  color: var(--text-1);
}

.mi.on {
  color: var(--accent-strong);
}

.mi.danger {
  color: #d4552e;
}

.mi-sep {
  display: block;
  height: 1px;
  margin: 4px 0;
  background: var(--line);
}

.scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 0 14px 12px;
}

.sec {
  margin: 10px 0 6px;
  color: var(--text-3);
  font-size: 11.5px;
}

.group-row {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border: 1px solid var(--line);
  border-radius: calc(10px * var(--scale));
  background: var(--surface-panel);
}

.gname {
  flex: 1;
  min-width: 0;
  display: inline-flex;
  align-items: center;
  gap: 8px;
  color: var(--text-1);
  font-size: 12.5px;
  font-weight: 600;
}

/* 分组原地改名输入框：占满组名位置，风格随面板 */
.gname-input {
  flex: 1;
  min-width: 0;
  padding: 2px 8px;
  border: 1px solid var(--accent);
  border-radius: calc(6px * var(--scale));
  background: var(--surface-panel);
  color: var(--text-1);
  font-size: 12.5px;
  font-weight: 600;
}

.gname-input:focus {
  outline: none;
}

.gic {
  font-size: 12px;
}

.pin {
  flex: none;
  padding: 2px 8px;
  border: 1px solid var(--line);
  border-radius: calc(6px * var(--scale));
  color: var(--text-2);
  font-size: calc(10.5px * var(--scale));
}

.pin:hover {
  background: var(--hover);
  color: var(--text-1);
}

.pin.on {
  border-color: color-mix(in srgb, var(--accent) 45%, transparent);
  background: var(--tint-11);
  color: var(--accent-strong);
}

.gdel {
  flex: none;
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  border-radius: calc(6px * var(--scale));
  font-size: 12px;
  opacity: 0.55;
}

.gdel:hover {
  background: var(--danger-tint);
  opacity: 1;
}

.group-row .gcheck {
  flex: none;
  width: 14px;
  height: 14px;
  margin: 0;
}

/* 分组右键菜单（复用便签菜单样式类） */
.lib-menu {
  position: fixed;
  z-index: 95;
  min-width: 160px;
  max-height: calc(100vh - 24px);
  overflow-y: auto;
  padding: 5px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--surface-raised);
  box-shadow: 0 10px 24px var(--shadow);
}

.lib-menu-item {
  display: block;
  width: 100%;
  min-height: 28px;
  padding: 0 10px;
  border-radius: 6px;
  color: var(--text-1);
  font-size: 12px;
  text-align: left;
}

.lib-menu-item:hover {
  background: var(--hover);
}

.lib-menu-item.danger {
  color: var(--danger);
}

.lib-menu-item.danger:hover {
  background: var(--danger-tint);
}

.lib-menu-item.cur {
  color: var(--accent-strong);
  font-weight: 600;
}

.menu-sep {
  height: 1px;
  margin: 5px 4px;
  background: var(--line);
}

.menu-hint {
  margin: 2px 0 3px;
  padding: 0 6px;
  color: var(--text-3);
  font-size: 10.5px;
}

/* 分组行进入分组视图（本次更新） */
.gname.enter {
  cursor: pointer;
}

.gname.enter:hover {
  color: var(--accent-strong);
}

/* 便签卡右键菜单（本次更新） */
.lib-menu {
  position: fixed;
  z-index: 95;
  min-width: 160px;
  max-height: calc(100vh - 24px);
  overflow-y: auto;
  padding: 5px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--surface-raised);
  box-shadow: 0 10px 24px var(--shadow);
}

.lib-menu-item {
  display: block;
  width: 100%;
  min-height: 28px;
  padding: 0 10px;
  border-radius: 6px;
  color: var(--text-1);
  font-size: 12px;
  text-align: left;
}

.lib-menu-item:hover {
  background: var(--hover);
}

.lib-menu-item.danger {
  color: var(--danger);
}

.lib-menu-item.danger:hover {
  background: var(--danger-tint);
}

.lib-menu-item.cur {
  color: var(--accent-strong);
  font-weight: 600;
}

.menu-sep {
  height: 1px;
  margin: 5px 4px;
  background: var(--line);
}

.menu-hint {
  margin: 2px 0 3px;
  padding: 0 6px;
  color: var(--text-3);
  font-size: 10.5px;
}

.gcount {
  min-width: 18px;
  padding: 1px 6px;
  border-radius: 999px;
  background: var(--hover);
  color: var(--text-3);
  font-size: 10.5px;
  text-align: center;
}

/* 开关（侧边显示） */
.switch {
  position: relative;
  flex: none;
  width: 34px;
  height: 18px;
  border: 0;
  border-radius: 999px;
  background: color-mix(in srgb, var(--text-3) 30%, transparent);
  transition: background 0.15s ease;
}

.switch i {
  position: absolute;
  left: 2px;
  top: 2px;
  width: 14px;
  height: 14px;
  border-radius: 50%;
  background: #fff;
  transition: left 0.15s ease;
}

.switch.on {
  background: var(--accent);
}

.switch.on i {
  left: 18px;
}

.cards {
  display: grid;
  gap: 10px;
}

.cards.titleContent,
.cards.titleOnly {
  grid-template-columns: repeat(2, minmax(0, 1fr));
}

.cards.list {
  grid-template-columns: 1fr;
}

.card {
  position: relative;
  display: flex;
  min-height: 64px;
  padding: 10px 12px;
  border: 1px solid var(--line);
  border-radius: calc(10px * var(--scale));
  background: var(--surface-panel);
  cursor: pointer;
}

.card:hover {
  border-color: color-mix(in srgb, var(--accent) 45%, var(--line));
}

.card.list {
  min-height: 40px;
  align-items: center;
}

.card-check {
  flex: none;
  align-self: flex-start;
  margin-right: 8px;
}

.card-switch {
  position: absolute;
  right: 10px;
  top: 10px;
}

.card-body {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
  padding-right: 44px;
  text-align: left;
}

.card.list .card-body {
  flex-direction: row;
  align-items: center;
  gap: 10px;
}

.card-title {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--text-1);
  font-size: 12.5px;
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.card-ic {
  font-size: 11px;
}

.card-sub {
  color: var(--text-3);
  font-size: 11px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.archive-head {
  display: flex;
  flex: none;
  align-items: center;
  gap: 10px;
  margin: 4px 0 10px;
}

.archive-head b {
  flex: 1;
  color: var(--text-1);
  font-size: 13px;
}

.archive-back {
  height: 26px;
  padding: 0 10px;
  border: 0;
  border-radius: calc(6px * var(--scale));
  background: var(--hover);
  color: var(--text-2);
  font-size: 11.5px;
}

.archive-back:hover {
  background: color-mix(in srgb, var(--accent) 14%, transparent);
  color: var(--accent-strong);
}

.card.archive {
  cursor: default;
}

.archive-ops {
  position: absolute;
  right: 10px;
  bottom: 8px;
  display: none;
  gap: 4px;
}

.card:hover .archive-ops {
  display: inline-flex;
}

.archive-ops button {
  height: 22px;
  padding: 0 8px;
  border: 0;
  border-radius: calc(5px * var(--scale));
  background: var(--accent);
  color: var(--on-accent);
  font-size: 10.5px;
}

.archive-ops button.del {
  background: var(--hover);
  color: #d4552e;
}

.gcards {
  margin-top: 2px;
}

.none {
  margin: 8px 2px;
  color: var(--text-3);
  font-size: 11px;
}

/* 弹窗（flex 居中，不用 transform） */
.scrim {
  position: absolute;
  inset: 0;
  z-index: 60;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 16px;
  background: rgba(0, 0, 0, 0.28);
}

.dialog {
  /* 自适应（本次更新）：窗口宽度不够时收窄，不再溢出 */
  width: min(400px, calc(100% - 32px));
  padding: 14px 16px;
  border-radius: calc(12px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.2);
}

.dialog.small {
  width: min(340px, calc(100% - 32px));
}

.d-head {
  display: flex;
  align-items: center;
  color: var(--text-1);
  font-size: 13.5px;
}

.d-head b {
  flex: 1;
}

.d-x {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  border-radius: calc(5px * var(--scale));
  color: var(--text-3);
}

.d-x:hover {
  background: var(--hover);
  color: var(--text-1);
}

.d-hint {
  margin: 4px 0 0;
  color: var(--text-3);
  font-size: 10.5px;
}

.d-label {
  display: block;
  margin: 12px 0 6px;
  color: var(--text-2);
  font-size: 12px;
  font-weight: 600;
}

.d-input {
  width: 100%;
  height: 32px;
  border: 1px solid var(--accent);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 12.5px;
  padding: 0 10px;
  outline: none;
}

.d-hint2 {
  margin: 6px 0 0;
  color: var(--text-3);
  font-size: 10.5px;
}

.kind-row {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
  margin-top: 4px;
}

.kind {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 12px;
  border: 1.5px solid var(--line);
  border-radius: calc(10px * var(--scale));
  background: transparent;
  text-align: left;
}

.kind b {
  color: var(--text-1);
  font-size: 12.5px;
}

.kind span {
  color: var(--text-3);
  font-size: 10.5px;
}

.kind.on {
  border-color: var(--accent);
  background: color-mix(in srgb, var(--accent) 8%, transparent);
}

.kind.on b {
  color: var(--accent-strong);
}

.d-select {
  width: 100%;
  height: 32px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 12px;
  padding: 0 8px;
  outline: none;
}

.d-foot {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 16px;
}

.d-btn {
  height: 30px;
  padding: 0 14px;
  border: 0;
  border-radius: calc(8px * var(--scale));
  background: var(--hover);
  color: var(--text-2);
  font-size: 12px;
}

.d-btn.primary {
  background: var(--accent);
  color: var(--on-accent);
}

.d-btn.primary:disabled {
  opacity: 0.45;
}
</style>
