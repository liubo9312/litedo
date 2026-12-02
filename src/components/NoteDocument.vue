<script setup lang="ts">
// 便签编辑窗口（L-01/L-03/L-04/L-05/L-06 基础版 + L-09/L-10/L-13/L-14/L-18/L-20）：
// doc 普通便签 = contenteditable 富文本；timeline 时间轴便签 = 一条条记录。
// 自动保存（L-04）：内容/标题改动防抖 600ms 落库，标题旁显示保存状态；失败自动重试一次。
// L-09 标题折叠：悬停标题左侧出箭头，点击收起/展开它下面的内容（不落库）。
// L-10 大纲：右侧入口列出标题目录，点击跳转，可全部收起/展开。
// L-13 复选框列表：勾选状态存在内容的 data-checked 属性里，随便签保存。
// L-14 键盘缩进：Tab/Shift+Tab 缩进减缩进，Esc 回到格式工具栏。
// L-18 链接：选中文字弹小窗填地址，仅 HTTP/HTTPS。
// L-20 便签内查找：Ctrl+F 或工具栏，Custom Highlight 高亮，不改动正文。
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { api, messageOf } from '../lib/api'
import { useUi } from '../stores/ui'
import type { Note, NoteRecord, Tag } from '../types'
import ColorPicker from './ColorPicker.vue'
import Icon from './Icon.vue'

const props = defineProps<{ noteId: string }>()
const emit = defineEmits<{ close: []; openWindow: [] }>()

const ui = useUi()

const note = ref<Note | null>(null)
const editorEl = ref<HTMLElement | null>(null)
const toolbarEl = ref<HTMLElement | null>(null)
const saveState = ref<'' | 'saving' | 'saved'>('')
const kind = ref<'doc' | 'timeline'>('doc')

const records = ref<NoteRecord[]>([])
const recContent = ref('')
const recWhen = ref('')

// ---- 时间轴日期大纲（本次更新）：记录按日期分组可折叠，支持按日期定位、全部展开/收起 ----
const recFolded = ref(new Set<string>())
const recOutlineOpen = ref(false)

/** 记录按日期分组（保持原有先后顺序） */
const recordGroups = computed(() => {
  const groups: { date: string; items: NoteRecord[] }[] = []
  const index = new Map<string, { date: string; items: NoteRecord[] }>()
  for (const record of records.value) {
    const date = record.happenedAt.slice(0, 10)
    let g = index.get(date)
    if (!g) {
      g = { date, items: [] }
      index.set(date, g)
      groups.push(g)
    }
    g.items.push(record)
  }
  return groups
})

function recDateLabel(date: string): string {
  const d = new Date(`${date}T00:00:00`)
  const week = ['日', '一', '二', '三', '四', '五', '六'][d.getDay()]
  return `${Number(date.slice(5, 7))}月${Number(date.slice(8, 10))}日 周${week}`
}

function toggleRecGroup(date: string) {
  const next = new Set(recFolded.value)
  if (next.has(date)) next.delete(date)
  else next.add(date)
  recFolded.value = next
}

function recFoldAll(fold: boolean) {
  recFolded.value = fold ? new Set(recordGroups.value.map((g) => g.date)) : new Set()
}

/** 大纲里点日期：展开那一组并滚动定位 */
function recJump(date: string) {
  recOutlineOpen.value = false
  const next = new Set(recFolded.value)
  next.delete(date)
  recFolded.value = next
  void nextTick(() => {
    document.querySelector(`[data-rec-group="${date}"]`)?.scrollIntoView({ block: 'start', behavior: 'smooth' })
  })
}

let saveTimer: number | undefined
let retryTimer: number | undefined
let loaded = false

// ---- L-15 表格：插入(≤10×10)/增删行列/合并拆分/单元格背景/清空/删表格/拖列宽行高 ----
const tableOpen = ref(false)
const gridHover = ref({ r: 1, c: 1 })
const inTable = ref(false)
const cellColorOpen = ref(false)

const rowOf = (n: number) => Math.ceil(n / 10)
const colOf = (n: number) => ((n - 1) % 10) + 1

function insertTable(rows: number, cols: number) {
  editorEl.value?.focus()
  let html = '<table class="note-table"><tbody>'
  for (let r = 0; r < rows; r++) {
    html += '<tr>'
    for (let c = 0; c < cols; c++) html += '<td><br></td>'
    html += '</tr>'
  }
  html += '</tbody></table><p><br></p>'
  document.execCommand('insertHTML', false, html)
  tableOpen.value = false
  inTable.value = true
  scheduleSave()
}

function currentCell(): HTMLElement | null {
  const sel = window.getSelection()
  let node = sel?.anchorNode ?? null
  while (node && node !== editorEl.value) {
    if (node instanceof HTMLElement && node.tagName === 'TD') return node
    node = node.parentNode
  }
  return null
}

function trackTable() {
  inTable.value = !!currentCell()
}

function addRow(after: boolean) {
  const td = currentCell()
  if (!td) return
  const tr = td.parentElement as HTMLTableRowElement
  const nr = tr.cloneNode(true) as HTMLTableRowElement
  nr.querySelectorAll('td').forEach((c) => {
    c.innerHTML = '<br>'
    c.removeAttribute('style')
  })
  tr.parentElement!.insertBefore(nr, after ? tr.nextSibling : tr)
  scheduleSave()
}

function delRow() {
  const td = currentCell()
  if (!td) return
  const tbody = (td.parentElement as HTMLTableRowElement).parentElement!
  if (tbody.children.length <= 1) {
    delTable()
    return
  }
  td.parentElement!.remove()
  inTable.value = false
  scheduleSave()
}

function addCol(after: boolean) {
  const td = currentCell()
  if (!td) return
  const table = td.closest('table')!
  const idx = Array.prototype.indexOf.call((td.parentElement as HTMLTableRowElement).children, td)
  table.querySelectorAll('tr').forEach((tr) => {
    const ref = (tr as HTMLTableRowElement).children[idx] as HTMLElement | undefined
    if (!ref) return
    const nt = document.createElement('td')
    nt.innerHTML = '<br>'
    ref.parentElement!.insertBefore(nt, after ? ref.nextSibling : ref)
  })
  scheduleSave()
}

function delCol() {
  const td = currentCell()
  if (!td) return
  const table = td.closest('table')!
  const idx = Array.prototype.indexOf.call((td.parentElement as HTMLTableRowElement).children, td)
  const first = table.querySelector('tr')
  if (first && first.children.length <= 1) {
    delTable()
    return
  }
  table.querySelectorAll('tr').forEach((tr) => ((tr as HTMLTableRowElement).children[idx] as HTMLElement | undefined)?.remove())
  scheduleSave()
}

/** 合并当前格与右边的格子（内容并入当前，colspan 相加） */
function mergeRight() {
  const td = currentCell() as HTMLTableCellElement | null
  if (!td) return
  const next = td.nextElementSibling as HTMLTableCellElement | null
  if (!next) {
    ui.notify('右边没有可合并的单元格')
    return
  }
  while (next.firstChild) td.appendChild(next.firstChild)
  td.colSpan += next.colSpan
  next.remove()
  scheduleSave()
}

function splitCell() {
  const td = currentCell() as HTMLTableCellElement | null
  if (!td) return
  if (td.colSpan <= 1) {
    ui.notify('当前单元格没有合并过')
    return
  }
  td.colSpan -= 1
  const nt = document.createElement('td')
  nt.innerHTML = '<br>'
  td.parentElement!.insertBefore(nt, td.nextSibling)
  scheduleSave()
}

function setCellBg(color: string) {
  const td = currentCell() as HTMLElement | null
  if (!td) return
  td.style.backgroundColor = color
  cellColorOpen.value = false
  scheduleSave()
}

function clearCellBg() {
  const td = currentCell() as HTMLElement | null
  if (!td) return
  td.style.removeProperty('background-color')
  cellColorOpen.value = false
  scheduleSave()
}

function clearCell() {
  const td = currentCell()
  if (!td) return
  td.innerHTML = '<br>'
  scheduleSave()
}

function delTable() {
  const td = currentCell()
  const table = td?.closest('table')
  if (!table) return
  table.remove()
  inTable.value = false
  scheduleSave()
}

// 列宽/行高：按住单元格右缘拖宽、下缘拖高
let colDrag: { cells: HTMLElement[]; startX: number; startW: number } | null = null
let rowDrag: { cells: HTMLElement[]; startY: number; startH: number } | null = null

function onTdEdgeMousedown(event: MouseEvent) {
  const td = (event.target as HTMLElement).closest?.('td') as HTMLElement | null
  if (!td || !editorEl.value?.contains(td)) return
  const r = td.getBoundingClientRect()
  if (Math.abs(event.clientX - r.right) <= 6 && r.width > 26) {
    event.preventDefault()
    const idx = Array.prototype.indexOf.call((td.parentElement as HTMLTableRowElement).children, td)
    const table = td.closest('table')!
    const cells = [...table.querySelectorAll('tr')].map((tr) => (tr as HTMLTableRowElement).children[idx] as HTMLElement).filter(Boolean)
    colDrag = { cells, startX: event.clientX, startW: r.width }
    const move = (e: MouseEvent) => {
      if (!colDrag) return
      const w = Math.max(40, Math.round(colDrag.startW + e.clientX - colDrag.startX))
      colDrag.cells.forEach((c) => (c.style.width = `${w}px`))
    }
    const up = () => {
      if (colDrag) {
        colDrag = null
        scheduleSave()
      }
      window.removeEventListener('mousemove', move)
      window.removeEventListener('mouseup', up)
    }
    window.addEventListener('mousemove', move)
    window.addEventListener('mouseup', up)
  } else if (Math.abs(event.clientY - r.bottom) <= 6) {
    event.preventDefault()
    const cells = [...(td.parentElement as HTMLTableRowElement).children] as HTMLElement[]
    rowDrag = { cells, startY: event.clientY, startH: r.height }
    const move = (e: MouseEvent) => {
      if (!rowDrag) return
      const h = Math.max(26, Math.round(rowDrag.startH + e.clientY - rowDrag.startY))
      rowDrag.cells.forEach((c) => (c.style.height = `${h}px`))
    }
    const up = () => {
      if (rowDrag) {
        rowDrag = null
        scheduleSave()
      }
      window.removeEventListener('mousemove', move)
      window.removeEventListener('mouseup', up)
    }
    window.addEventListener('mousemove', move)
    window.addEventListener('mouseup', up)
  }
}

function onEditorMousedown(event: MouseEvent) {
  onImageMousedown(event)
  onTdEdgeMousedown(event)
}

// ---- L-17 附件：文件存数据目录，元数据随手签保存；总量上限 30MB ----
const attachList = ref<{ name: string; size: number }[]>([])

function attachIcon(name: string): string {
  const ext = name.toLowerCase().split('.').pop() ?? ''
  if (['doc', 'docx'].includes(ext)) return '📄'
  if (['xls', 'xlsx'].includes(ext)) return '📊'
  if (['ppt', 'pptx'].includes(ext)) return '📽'
  if (['pdf'].includes(ext)) return '📕'
  if (['txt', 'json', 'md'].includes(ext)) return '📝'
  if (['zip', 'rar', '7z'].includes(ext)) return '🗜'
  if (['mp3', 'wav', 'flac', 'mp4', 'mkv', 'avi'].includes(ext)) return '🎵'
  return '📎'
}

function fmtSize(size: number): string {
  if (size >= 1024 * 1024) return `${(size / 1024 / 1024).toFixed(1)}MB`
  if (size >= 1024) return `${(size / 1024).toFixed(0)}KB`
  return `${size}B`
}

async function loadAttachments() {
  if (!note.value) return
  attachList.value = await api.notes.attachments(note.value.id)
}

async function addAttachments() {
  if (!note.value) return
  const { open } = await import('@tauri-apps/plugin-dialog')
  const picked = await open({ title: '添加附件', multiple: true })
  if (!picked) return
  const paths = Array.isArray(picked) ? picked : [picked]
  try {
    attachList.value = await api.notes.attachmentAdd(note.value.id, paths)
  } catch (error) {
    ui.notify(messageOf(error))
  }
}

async function removeAttachment(name: string) {
  if (!note.value) return
  attachList.value = await api.notes.attachmentRemove(note.value.id, name)
}

async function openAttachment(name: string) {
  if (!note.value) return
  try {
    await api.notes.attachmentOpen(note.value.id, name)
  } catch (error) {
    ui.notify(messageOf(error))
  }
}

async function saveAsAttachment(name: string) {
  if (!note.value) return
  const { save } = await import('@tauri-apps/plugin-dialog')
  const dest = await save({ title: '附件另存为', defaultPath: name })
  if (!dest) return
  await api.notes.attachmentSaveAs(note.value.id, name, dest)
}

// ---- L-19 @ 关联：输入 @ 弹出待办/便签选择，插入链接样式，点击跳转 ----
const atOpen = ref(false)
const atQuery = ref('')
const atPos = ref({ x: 0, y: 0 })
const atItems = ref<{ kind: 'todo' | 'note'; id: string; title: string }[]>([])
let atRange: Range | null = null

async function searchAt() {
  const q = atQuery.value.trim().toLowerCase()
  const [todos, noteList] = await Promise.all([
    api.todos.list('unscheduled').catch(() => []),
    api.notes.list(),
  ])
  atItems.value = [
    ...todos.map((t) => ({ kind: 'todo' as const, id: t.id, title: t.title })),
    ...noteList.filter((n) => !n.archived && n.id !== note.value?.id).map((n) => ({ kind: 'note' as const, id: n.id, title: n.title })),
  ]
    .filter((i) => i.title.toLowerCase().includes(q))
    .slice(0, 12)
}

function openAtPicker() {
  const sel = window.getSelection()
  if (!sel || !sel.rangeCount || !editorEl.value) return
  atRange = sel.getRangeAt(0)
  const rect = atRange.getBoundingClientRect()
  const host = editorEl.value.getBoundingClientRect()
  atPos.value = {
    x: Math.max(2, rect.left - host.left + editorEl.value.scrollLeft),
    y: Math.max(2, rect.top - host.top + editorEl.value.scrollTop - 6),
  }
  atQuery.value = ''
  void searchAt()
  atOpen.value = true
}

function pickAt(item: { kind: 'todo' | 'note'; id: string; title: string }) {
  if (!atRange || !editorEl.value) return
  const span = document.createElement('span')
  span.className = 'at-ref'
  span.dataset.kind = item.kind
  span.dataset.id = item.id
  span.contentEditable = 'false'
  span.textContent = `@${item.title}`
  atRange.deleteContents()
  atRange.insertNode(span)
  atOpen.value = false
  scheduleSave()
}

/** 点击 @ 引用跳转：便签在本窗口打开，待办回到列表并闪烁定位 */
function jumpAtRef(el: HTMLElement) {
  const kind = el.dataset.kind
  const id = el.dataset.id
  if (!kind || !id) return
  if (kind === 'note') {
    emit('close')
    ui.noteId = id
  } else {
    emit('close')
    ui.noteId = null
    void import('../stores/todos').then(({ useTodos }) => {
      const todos = useTodos()
      void todos.load()
      todos.locate(id)
    })
  }
}

// ---- L-22 本地历史：最近 48 个版本 ----
const histOpen = ref(false)
const history = ref<{ id: number; createdAt: string; content: string }[]>([])

async function openHistory() {
  if (!note.value) return
  history.value = await api.notes.history(note.value.id)
  histOpen.value = true
}

async function restoreHistory(id: number) {
  if (!note.value) return
  await api.notes.historyRestore(note.value.id, id)
  histOpen.value = false
  loaded = false
  await load()
  ui.notify('已恢复到该版本')
}

// ---- L-24 冲突提示：保存时发现别的窗口先改过，提示“另一窗口已更新” ----
async function checkConflict() {
  if (!note.value) return
  try {
    const fresh = await api.notes.getById(note.value.id)
    if (fresh && fresh.updatedAt !== note.value.updatedAt) {
      ui.notify('另一窗口已更新')
      note.value.updatedAt = fresh.updatedAt
    }
  } catch {
    /* notes_get 不可用时静默 */
  }
}

// ---- L-23 生成待办：选中的文字生成一条关联待办 ----
function makeTodo() {
  const sel = window.getSelection()
  const text = (sel?.toString() ?? '').trim()
  if (!text || !note.value) {
    ui.notify('先选中要生成待办的文字')
    return
  }
  void api.todos.create({ title: text.slice(0, 30), notes: `来自便签：${note.value.title}` })
  ui.notify('已生成待办')
}

// ---- L-21 便签标签：选/建标签，存 note_tags ----
const tagsOpen = ref(false)
const allTags = ref<Tag[]>([])
const newTagName = ref('')

async function loadTags() {
  allTags.value = await api.tags.list()
}

const tagIds = computed(() => allTags.value.filter((t) => note.value?.tags.includes(t.name)).map((t) => t.id))

async function saveTagIds(ids: string[]) {
  if (!note.value) return
  await api.notes.setTags(note.value.id, ids)
  note.value.tags = allTags.value.filter((t) => ids.includes(t.id)).map((t) => t.name)
}

async function toggleTag(tag: Tag) {
  const set = new Set(tagIds.value)
  if (set.has(tag.id)) set.delete(tag.id)
  else set.add(tag.id)
  await saveTagIds([...set])
}

async function addTag() {
  const name = newTagName.value.trim()
  if (!name) return
  const created = await api.tags.create(name)
  newTagName.value = ''
  await loadTags()
  const set = new Set(tagIds.value)
  set.add(created.id)
  await saveTagIds([...set])
}

function onDocMousedown(event: MouseEvent) {
  const t = event.target as HTMLElement
  if (!t.closest('.tb-color-wrap')) {
    tagsOpen.value = false
    fontColorOpen.value = false
  }
}

// ---- 字号 / 字体 / 文字颜色：给选中文字套内联样式（随内容保存） ----
const fonts = ref<string[]>([])
const fontColorOpen = ref(false)

function applyInline(prop: 'fontSize' | 'fontFamily' | 'color', value: string) {
  editorEl.value?.focus()
  const sel = window.getSelection()
  if (!sel || sel.isCollapsed) {
    ui.notify('请先选中要设置格式的文字')
    return
  }
  const range = sel.getRangeAt(0)
  const span = document.createElement('span')
  span.style[prop] = value // setProperty 不认驼峰式属性名，必须用索引器
  span.appendChild(range.extractContents())
  range.insertNode(span)
  // 保持选中，方便连续调整
  const after = document.createRange()
  after.selectNodeContents(span)
  sel.removeAllRanges()
  sel.addRange(after)
  scheduleSave()
}

/** 分隔线（L-06） */
function insertHr() {
  editorEl.value?.focus()
  document.execCommand('insertHorizontalRule')
  scheduleSave()
}

// ---- L-13 复选框列表：勾选状态存在 data-checked，随手存随内容保存 ----
function insertChecklist() {
  editorEl.value?.focus()
  const html =
    '<ul class="checklist"><li data-checked="0"><span class="ck-box" contenteditable="false"></span>待办事项</li></ul><p><br></p>'
  document.execCommand('insertHTML', false, html)
  scheduleSave()
}

function onEditorClick(event: MouseEvent) {
  const target = event.target as HTMLElement
  const box = target.closest?.('.ck-box')
  if (box && editorEl.value?.contains(box)) {
    const li = box.closest('li')
    if (li) {
      li.setAttribute('data-checked', li.getAttribute('data-checked') === '1' ? '0' : '1')
      scheduleSave()
    }
    return
  }
  const atRef = target.closest?.('.at-ref') as HTMLElement | null
  if (atRef) {
    jumpAtRef(atRef)
    return
  }
  const img = target.closest?.('img')
  if (img && editorEl.value?.contains(img)) {
    showImgPop(img as HTMLImageElement)
    return
  }
  if (imgPop.value && !(target.closest?.('.img-pop'))) imgPop.value = null
}

// ---- L-16 图片缩放/预览/删除：点图片弹出小工具条 ----
let popImg: HTMLImageElement | null = null
const imgPop = ref<{ x: number; y: number; pct: number } | null>(null)
const previewSrc = ref('')

function showImgPop(img: HTMLImageElement) {
  if (!editorEl.value) return
  popImg = img
  const host = editorEl.value.getBoundingClientRect()
  const r = img.getBoundingClientRect()
  const w = parseFloat(img.style.width)
  imgPop.value = {
    x: Math.max(2, Math.min(r.left - host.left + editorEl.value.scrollLeft, editorEl.value.clientWidth - 240)),
    // 图比可视区高时，工具条贴在可视区底边，不能画到屏幕外
    y: Math.max(2, Math.min(r.top - host.top + editorEl.value.scrollTop + r.height + 6, editorEl.value.clientHeight - 30)),
    pct: Number.isFinite(w) ? Math.round(w) : 100,
  }
  placeHandle()
}

function imgScale(delta: number) {
  if (!popImg || !imgPop.value) return
  const pct = Math.min(100, Math.max(20, imgPop.value.pct + delta))
  popImg.style.width = `${pct}%`
  imgPop.value = { ...imgPop.value, pct }
  placeHandle()
  scheduleSave()
}

function imgRemove() {
  popImg?.remove()
  popImg = null
  imgPop.value = null
  scheduleSave()
}

/** 复制图片到系统剪贴板（本次更新）：外部文档（Word、聊天窗口等）可直接粘贴 */
async function imgCopy() {
  const img = popImg
  if (!img) return
  try {
    const canvas = document.createElement('canvas')
    canvas.width = img.naturalWidth
    canvas.height = img.naturalHeight
    canvas.getContext('2d')!.drawImage(img, 0, 0)
    const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/png'))
    if (!blob) throw new Error('转 PNG 失败')
    await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })])
    ui.notify('已复制图片，可粘贴到外部文档')
    imgPop.value = null
  } catch {
    ui.notify('复制图片失败：剪贴板被系统或其他窗口占用')
  }
}

// 拖拽手柄：按住右下角等比例缩放
const handlePos = ref({ x: 0, y: 0 })
let resizing = false
let resizeStartW = 0
let resizeStartX = 0

function placeHandle() {
  if (!popImg || !editorEl.value) return
  const host = editorEl.value.getBoundingClientRect()
  const r = popImg.getBoundingClientRect()
  handlePos.value = {
    x: Math.max(2, Math.min(r.right - host.left + editorEl.value.scrollLeft - 7, editorEl.value.clientWidth - 14)),
    y: Math.max(2, Math.min(r.bottom - host.top + editorEl.value.scrollTop - 7, editorEl.value.clientHeight - 14)),
  }
}

/** 直接按在图片右缘/下缘 12px 内 = 抓住边缘拖动缩放 */
function onImageMousedown(event: MouseEvent) {
  const img = (event.target as HTMLElement).closest?.('img')
  if (!img || !editorEl.value?.contains(img)) return
  const r = img.getBoundingClientRect()
  const nearRight = Math.abs(event.clientX - r.right) <= 12
  const nearBottom = Math.abs(event.clientY - r.bottom) <= 12
  if (!nearRight && !nearBottom) return // 中间区域留给点击（弹出工具条）
  event.preventDefault()
  event.stopPropagation()
  showImgPop(img as HTMLImageElement)
  popImg = img as HTMLImageElement
  resizing = true
  resizeStartW = r.width
  resizeStartX = event.clientX
  const move = (e: MouseEvent) => onResizeMove(e as unknown as PointerEvent)
  const up = () => {
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', up)
    endResize()
  }
  window.addEventListener('mousemove', move)
  window.addEventListener('mouseup', up)
}

function startResize(event: PointerEvent) {
  if (!popImg || !editorEl.value) return
  event.preventDefault()
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  resizing = true
  resizeStartW = popImg.getBoundingClientRect().width
  resizeStartX = event.clientX
}

function onResizeMove(event: PointerEvent) {
  if (!resizing || !popImg || !editorEl.value) return
  // 百分比相对正文内容宽度（编辑器左右内边距 14px）
  const contentW = Math.max(80, editorEl.value.clientWidth - 28)
  const pct = Math.min(100, Math.max(20, Math.round(((resizeStartW + event.clientX - resizeStartX) / contentW) * 100)))
  popImg.style.width = `${pct}%`
  if (imgPop.value && imgPop.value.pct !== pct) imgPop.value = { ...imgPop.value, pct }
  placeHandle()
}

function endResize() {
  if (!resizing) return
  resizing = false
  scheduleSave()
}

// ---- L-09 标题折叠：箭头悬停显示，点击收起/展开标题下面的内容（不落库） ----
const foldArrow = ref<{ y: number; folded: boolean } | null>(null)
let hoverHeading: HTMLElement | null = null

function headingFrom(node: Node | null): HTMLElement | null {
  let cur: Node | null = node
  while (cur && cur !== editorEl.value) {
    if (cur instanceof HTMLElement && /^H[1-3]$/.test(cur.tagName)) return cur
    cur = cur.parentNode
  }
  return null
}

function onEditorMouseover(event: MouseEvent) {
  // 悬到折叠箭头上时保持现状，别把箭头自己抖掉
  if ((event.target as HTMLElement).closest?.('.fold-arrow')) return
  const hovImg = (event.target as HTMLElement).closest?.('img')
  if (hovImg && editorEl.value?.contains(hovImg)) {
    hoverHeading = null
    foldArrow.value = null
    showImgPop(hovImg as HTMLImageElement)
    return
  }
  const h = headingFrom(event.target as Node)
  if (!h || !editorEl.value) {
    hoverHeading = null
    foldArrow.value = null
    return
  }
  hoverHeading = h
  foldArrow.value = { y: h.offsetTop - editorEl.value.scrollTop + h.offsetHeight / 2 - 7, folded: h.dataset.folded === '1' }
}

/** 鼠标离开编辑器：进到折叠箭头上不算离开（箭头是编辑器的兄弟节点） */
function onEditorMouseleave(event: MouseEvent) {
  if ((event.relatedTarget as HTMLElement | null)?.closest?.('.fold-arrow')) return
  hoverHeading = null
  foldArrow.value = null
}

/** 收起/展开 h 下面的内容：到下一个同级或更高级标题为止 */
function setFold(h: HTMLElement, fold: boolean) {
  let sib = h.nextElementSibling
  while (sib) {
    const next = sib.nextElementSibling
    const isHeading = sib instanceof HTMLElement && /^H[1-3]$/.test(sib.tagName)
    if (isHeading && Number((sib as HTMLElement).tagName[1]) <= Number(h.tagName[1])) break
    ;(sib as HTMLElement).style.display = fold ? 'none' : ''
    sib = next
  }
  if (fold) h.dataset.folded = '1'
  else delete h.dataset.folded
}

function toggleFold() {
  const h = hoverHeading
  if (!h || !editorEl.value) return
  const fold = h.dataset.folded !== '1'
  setFold(h, fold)
  hoverHeading = h
  foldArrow.value = { y: h.offsetTop - editorEl.value.scrollTop + h.offsetHeight / 2 - 7, folded: fold }
  scheduleSave()
}

// ---- L-10 大纲：标题目录 + 跳转 + 全部收起/展开 ----
const outlineOpen = ref(false)
const outline = ref<{ level: number; text: string; el: HTMLElement }[]>([])

function rebuildOutline() {
  if (!editorEl.value) return
  outline.value = [...editorEl.value.querySelectorAll('h1, h2, h3')].map((h) => ({
    level: Number(h.tagName[1]),
    text: h.textContent?.trim() || '无标题',
    el: h as HTMLElement,
  }))
}

function jumpTo(item: { el: HTMLElement }) {
  // 被折叠住的标题先展开再跳
  let prev = item.el.previousElementSibling as HTMLElement | null
  while (prev) {
    if (/^H[1-3]$/.test(prev.tagName) && prev.dataset.folded === '1') {
      setFold(prev, false)
      break
    }
    prev = prev.previousElementSibling as HTMLElement | null
  }
  item.el.classList.add('ol-flash')
  window.setTimeout(() => item.el.classList.remove('ol-flash'), 1200)
  item.el.scrollIntoView({ block: 'start' })
}

function foldAll(fold: boolean) {
  for (const o of outline.value) setFold(o.el, fold)
  scheduleSave()
}

// ---- L-20 便签内查找：Custom Highlight API，不改正文 ----
const findOpen = ref(false)
const findText = ref('')
const findIdx = ref(0)
const findInputEl = ref<HTMLInputElement | null>(null)
let findRanges: Range[] = []
type RegistryLike = { set(name: string, h: unknown): void; delete(name: string): boolean }
const CSSx = (window as unknown as { CSS?: { highlights?: RegistryLike } }).CSS
// Highlight 是全局构造器（不是 CSS.Highlight）
const HighlightCtor = (window as unknown as { Highlight?: new (ranges: Iterable<Range>) => unknown }).Highlight

function openFind() {
  findOpen.value = true
  void nextTick(() => findInputEl.value?.focus())
}

function closeFind() {
  findOpen.value = false
  findText.value = ''
  findRanges = []
  CSSx?.highlights?.delete('note-find')
  CSSx?.highlights?.delete('note-find-cur')
}

function rebuildFind() {
  findRanges = []
  const q = findText.value.trim()
  if (q && editorEl.value && HighlightCtor) {
    const walker = document.createTreeWalker(editorEl.value, NodeFilter.SHOW_TEXT)
    const lower = q.toLowerCase()
    let node = walker.nextNode() as Text | null
    while (node) {
      const tl = node.data.toLowerCase()
      let i = tl.indexOf(lower)
      while (i >= 0 && editorEl.value) {
        const r = document.createRange()
        r.setStart(node, i)
        r.setEnd(node, i + q.length)
        findRanges.push(r)
        i = tl.indexOf(lower, i + q.length)
      }
      node = walker.nextNode() as Text | null
    }
  }
  findIdx.value = 0
  applyFindHighlights()
}

function applyFindHighlights() {
  if (!CSSx?.highlights || !HighlightCtor) return
  CSSx.highlights.delete('note-find-cur')
  if (findRanges.length) {
    CSSx.highlights.set('note-find', new HighlightCtor(findRanges))
    const cur = findRanges[Math.min(findIdx.value, findRanges.length - 1)]
    if (cur) CSSx.highlights.set('note-find-cur', new HighlightCtor([cur]))
  } else {
    CSSx.highlights.delete('note-find')
  }
}

function findNext(dir: 1 | -1) {
  const n = findRanges.length
  if (!n) return
  findIdx.value = (findIdx.value + dir + n) % n
  applyFindHighlights()
  const r = findRanges[findIdx.value]
  ;(r.startContainer.parentElement as HTMLElement | null)?.scrollIntoView({ block: 'nearest' })
}

// ---- L-18 链接：小窗输入地址（WebView2 里 window.prompt 不可靠），仅 HTTP/HTTPS ----
const linkPop = ref<{ x: number; y: number } | null>(null)
const linkUrl = ref('')
const linkInputEl = ref<HTMLInputElement | null>(null)
let savedRange: Range | null = null

function openLinkPop() {
  const sel = window.getSelection()
  if (!sel || sel.isCollapsed || sel.type !== 'Range' || !editorEl.value) {
    ui.notify('请先选中要加链接的文字')
    return
  }
  savedRange = sel.getRangeAt(0).cloneRange()
  const rect = sel.getRangeAt(0).getBoundingClientRect()
  const host = editorEl.value.getBoundingClientRect()
  linkPop.value = {
    x: Math.max(2, rect.left - host.left + editorEl.value.scrollLeft),
    y: Math.max(2, rect.top - host.top + editorEl.value.scrollTop - 34),
  }
  linkUrl.value = ''
  void nextTick(() => linkInputEl.value?.focus())
}

function confirmLink() {
  const url = linkUrl.value.trim()
  if (!/^https?:\/\/.+/i.test(url)) {
    ui.notify('链接地址要以 http:// 或 https:// 开头')
    return
  }
  const sel = window.getSelection()
  sel?.removeAllRanges()
  if (savedRange) sel?.addRange(savedRange)
  document.execCommand('createLink', false, url)
  linkPop.value = null
  scheduleSave()
}

/** 插入图片（L-16）：PNG/JPEG/WebP ≤10MB，以 base64 存进正文 */
// ---- L-16 图片：粘贴 / 拖入 / 文件选择，PNG/JPEG/WebP ≤10MB，base64 进正文 ----
async function insertImageFile(file: File, mime: string) {
  if (file.size > 10 * 1024 * 1024) {
    ui.notify('图片不能超过 10MB')
    return
  }
  const buf = new Uint8Array(await file.arrayBuffer())
  let binary = ''
  for (let i = 0; i < buf.length; i += 0x8000) binary += String.fromCharCode(...buf.subarray(i, i + 0x8000))
  editorEl.value?.focus()
  document.execCommand('insertImage', false, `data:${mime};base64,${btoa(binary)}`)
  scheduleSave()
}

function onEditorPaste(event: ClipboardEvent) {
  const items = event.clipboardData?.items
  if (!items) return
  for (const item of items) {
    if (/^image\/(png|jpeg|webp)$/.test(item.type)) {
      const file = item.getAsFile()
      if (!file) continue
      event.preventDefault()
      void insertImageFile(file, item.type)
      return
    }
  }
}

function onEditorDragover(event: DragEvent) {
  event.preventDefault()
}

function onEditorDrop(event: DragEvent) {
  event.preventDefault()
  const img = [...(event.dataTransfer?.files ?? [])].find((f) => /^image\/(png|jpeg|webp)$/.test(f.type))
  if (img) void insertImageFile(img, img.type)
}

async function pickImage() {
  const { open } = await import('@tauri-apps/plugin-dialog')
  const picked = await open({
    title: '插入图片',
    multiple: false,
    filters: [{ name: '图片', extensions: ['png', 'jpg', 'jpeg', 'webp'] }],
  })
  if (!picked || Array.isArray(picked)) return
  const bytes = await import('@tauri-apps/plugin-fs').then((fs) => fs.readFile(picked))
  if (bytes.byteLength > 10 * 1024 * 1024) {
    ui.notify('图片不能超过 10MB')
    return
  }
  const ext = picked.toLowerCase().split('.').pop() ?? 'png'
  const mime = ext === 'jpg' ? 'image/jpeg' : ext === 'webp' ? 'image/webp' : 'image/png'
  let binary = ''
  const chunk = 0x8000
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk))
  }
  const base64 = btoa(binary)
  editorEl.value?.focus()
  document.execCommand('insertImage', false, `data:${mime};base64,${base64}`)
  scheduleSave()
}

// ---- L-11 格式刷：选中带格式文字后点刷，再选中目标文字套用；双击连续用，Esc 结束 ----
const paintMode = ref(false)
const paintSticky = ref(false)
const paintChars = { bold: false, italic: false, underline: false, strike: false }
const paintBlock = ref('')

function togglePaint(sticky: boolean) {
  if (paintMode.value) {
    stopPaint()
    return
  }
  const sel = window.getSelection()
  if (!sel) return
  paintChars.bold = document.queryCommandState('bold')
  paintChars.italic = document.queryCommandState('italic')
  paintChars.underline = document.queryCommandState('underline')
  paintChars.strike = document.queryCommandState('strikeThrough')
  // 光标在段落里（未选中）= 刷段落样式；选中文字 = 只刷字符样式
  paintBlock.value = sel.isCollapsed ? blockFormat(getBlock(sel.anchorNode)) : ''
  paintMode.value = true
  paintSticky.value = sticky
  document.body.classList.add('fmt-painting')
  if (sel.isCollapsed && !paintBlock.value) ui.notify('光标要放在带格式的文字或段落里')
}

function stopPaint() {
  paintMode.value = false
  paintSticky.value = false
  paintBlock.value = ''
  document.body.classList.remove('fmt-painting')
}

function blockFormat(block: HTMLElement | null): string {
  if (!block) return ''
  if (/^H[1-3]$/.test(block.tagName)) return block.tagName.toLowerCase()
  if (block.tagName === 'BLOCKQUOTE') return 'blockquote'
  if (block.tagName === 'PRE') return 'pre'
  return 'p'
}

function onEditorMouseup() {
  if (!paintMode.value) return
  const sel = window.getSelection()
  if (!sel) return
  if (sel.isCollapsed) {
    // 刷段落样式：光标点到目标段落即可
    if (!paintBlock.value) return
    const target = getBlock(sel.anchorNode)
    if (target && blockFormat(target) !== paintBlock.value) {
      document.execCommand('formatBlock', false, paintBlock.value)
      scheduleSave()
    }
  } else {
    // 刷字符样式：和目标现状不同的才切换
    const want: [string, boolean][] = [
      ['bold', paintChars.bold],
      ['italic', paintChars.italic],
      ['underline', paintChars.underline],
      ['strikeThrough', paintChars.strike],
    ]
    for (const [cmd, desired] of want) {
      if (desired !== document.queryCommandState(cmd)) document.execCommand(cmd)
    }
    scheduleSave()
  }
  if (!paintSticky.value) stopPaint()
}

async function load() {
  const list = await api.notes.list()
  const found = list.find((n) => n.id === props.noteId)
  if (!found) {
    ui.notify('便签不存在或已删除')
    emit('close')
    return
  }
  note.value = found
  kind.value = found.kind
  void loadAttachments()
  if (found.kind === 'doc') {
    await nextTick()
    if (editorEl.value) editorEl.value.innerHTML = found.content
    rebuildOutline()
  } else {
    records.value = await api.notes.records(found.id)
  }
  loaded = true
}

/** 切换便签（侧栏点了另一个页签，组件不重挂）：先把旧便签待保存的内容落库，再清掉本便签的临时状态载入新的 */
watch(
  () => props.noteId,
  async (next, prev) => {
    if (!next || next === prev) return
    window.clearTimeout(saveTimer)
    window.clearTimeout(retryTimer)
    // note.value 还是旧便签，save() 写的就是它；保险起见失败不拦切换
    if (loaded && note.value) await save().catch(() => {})
    loaded = false
    saveState.value = ''
    closeFind()
    if (paintMode.value) stopPaint()
    histOpen.value = false
    atOpen.value = false
    tableOpen.value = false
    cellColorOpen.value = false
    fontColorOpen.value = false
    tagsOpen.value = false
    imgPop.value = null
    popImg = null
    previewSrc.value = ''
    linkPop.value = null
    outlineOpen.value = false
    recContent.value = ''
    recWhen.value = ''
    recOutlineOpen.value = false
    recFolded.value = new Set()
    await load()
  },
)

/** 自动保存（L-04）：改动后 600ms 落库；保存失败自动重试一次 */
function scheduleSave() {
  if (!loaded || !note.value) return
  saveState.value = 'saving'
  rebuildOutline()
  if (findOpen.value) rebuildFind()
  window.clearTimeout(saveTimer)
  saveTimer = window.setTimeout(() => save(), 600)
}

async function save() {
  if (!note.value) return
  const title = note.value.title
  try {
    if (kind.value === 'doc' && editorEl.value) {
      // 折叠状态（L-09）只留在当前会话，不写进内容
      const clone = editorEl.value.cloneNode(true) as HTMLElement
      clone.querySelectorAll('[data-folded]').forEach((el) => (el as HTMLElement).removeAttribute('data-folded'))
      clone.querySelectorAll<HTMLElement>('[style]').forEach((el) => {
        if (el.style.display === 'none') el.style.removeProperty('display')
      })
      await api.notes.update(note.value.id, { content: clone.innerHTML, title })
    } else {
      await api.notes.update(note.value.id, { title })
    }
    saveState.value = 'saved'
    void checkConflict()
  } catch (error) {
    saveState.value = 'saving'
    ui.notify(messageOf(error))
    retryTimer = window.setTimeout(() => void save(), 2000)
  }
}

onMounted(() => {
  window.clearTimeout(saveTimer)
  window.clearTimeout(retryTimer)
  void load()
  void loadTags()
  void loadAttachments()
  void api.fonts.list().then((list) => (fonts.value = list)).catch(() => {})
  document.addEventListener('mousedown', onDocMousedown)
  document.addEventListener('selectionchange', trackTable)
})

onUnmounted(() => {
  window.clearTimeout(saveTimer)
  window.clearTimeout(retryTimer)
  closeFind()
  document.removeEventListener('mousedown', onDocMousedown)
  document.removeEventListener('selectionchange', trackTable)
})

/** 格式工具栏（L-05/L-06 基础项）：document.execCommand 走 WebView2 内置行为 */
function fmt(command: string, value?: string) {
  editorEl.value?.focus()
  document.execCommand(command, false, value)
  scheduleSave()
}

/** 快捷键（L-08 标题输入 / L-14 缩进与 Esc / L-20 查找） */
function onEditorKeydown(event: KeyboardEvent) {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'f') {
    event.preventDefault()
    openFind()
    return
  }
  if (event.key === 'Tab') {
    event.preventDefault()
    document.execCommand(event.shiftKey ? 'outdent' : 'indent')
    scheduleSave()
    return
  }
  if (event.key === 'Escape') {
    closeFind()
    linkPop.value = null
    atOpen.value = false
    stopPaint()
    toolbarEl.value?.focus()
    return
  }
  if (event.key === '@' && !event.ctrlKey && !event.metaKey) {
    // 等字符落进正文后，把光标位置记下来弹出选择器
    window.setTimeout(() => {
      const sel = window.getSelection()
      if (sel && sel.rangeCount && editorEl.value?.contains(sel.anchorNode)) openAtPicker()
    }, 0)
  }
  if (event.key !== 'Enter') return
  const sel = window.getSelection()
  if (!sel || !sel.isCollapsed) return
  const block = getBlock(sel.anchorNode)
  if (!block) return
  const m = /^(#{1,3})\s*$/.exec(block.textContent ?? '')
  if (!m) return
  event.preventDefault()
  block.textContent = ''
  document.execCommand('formatBlock', false, m[1].length === 1 ? 'h1' : m[1].length === 2 ? 'h2' : 'h3')
  scheduleSave()
}

function getBlock(node: Node | null): HTMLElement | null {
  let cur: Node | null = node
  while (cur && cur !== editorEl.value) {
    if (cur instanceof HTMLElement && ['P', 'H1', 'H2', 'H3', 'LI', 'BLOCKQUOTE', 'DIV'].includes(cur.tagName)) return cur
    cur = cur.parentElement
  }
  return editorEl.value
}

// ---- 时间轴便签的记录（M-01 基础版）----
async function addRecord() {
  const content = recContent.value.trim()
  if (!content || !note.value) return
  const happenedAt = normalizeWhen(recWhen.value)
  const record = await api.notes.addRecord(note.value.id, { happenedAt, content, remindAt: null })
  records.value = [record, ...records.value]
  recContent.value = ''
  recWhen.value = ''
}

function normalizeWhen(input: string): string {
  if (input) return input.replace('T', ' ')
  const d = new Date()
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')} ${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`
}

async function deleteRecord(recordId: string) {
  if (!note.value) return
  await api.notes.deleteRecord(note.value.id, recordId)
  records.value = records.value.filter((r) => r.id !== recordId)
}
</script>

<template>
  <div class="note-doc">
    <header class="head">
      <input v-if="note" v-model="note.title" class="title" placeholder="便签名称" @input="scheduleSave" />
      <span class="save-state">{{ saveState === 'saving' ? '保存中' : saveState === 'saved' ? '已保存' : '' }}</span>
      <button class="head-btn" title="本地历史（最近 48 个版本）" @click="openHistory">⏱</button>
      <button class="head-btn" title="在独立窗口打开" @click="emit('openWindow')">⧉</button>
      <button class="head-close" title="关闭" @click="emit('close')"><Icon name="close" :size="14" /></button>
    </header>

    <!-- doc 普通便签：格式工具栏 + 查找条 + 正文编辑区 -->
    <template v-if="kind === 'doc'">
      <div ref="toolbarEl" class="toolbar" tabindex="-1">
        <button class="tb" title="加粗" @click="fmt('bold')"><b>B</b></button>
        <button class="tb" title="斜体" @click="fmt('italic')"><i>I</i></button>
        <button class="tb" title="下划线" @click="fmt('underline')"><u>U</u></button>
        <button class="tb" title="删除线" @click="fmt('strikeThrough')"><s>S</s></button>
        <span class="tb-sep" />
        <select class="tb-select" title="标题等级" @change="fmt('formatBlock', ($event.target as HTMLSelectElement).value)">
          <option value="p">正文</option>
          <option value="h1">标题 1</option>
          <option value="h2">标题 2</option>
          <option value="h3">标题 3</option>
        </select>
        <select class="tb-select" title="字号" @change="applyInline('fontSize', ($event.target as HTMLSelectElement).value)">
          <option value="">字号</option>
          <option v-for="s in ['12px', '13px', '14px', '16px', '18px', '20px', '24px', '30px']" :key="s" :value="s">{{ parseInt(s) }}</option>
        </select>
        <select class="tb-select wide" title="字体" @change="applyInline('fontFamily', ($event.target as HTMLSelectElement).value)">
          <option value="">字体</option>
          <option v-for="f in fonts" :key="f" :value="`&quot;${f}&quot;`">{{ f }}</option>
        </select>
        <div class="tb-color-wrap">
          <button class="tb" title="文字颜色" @click="fontColorOpen = !fontColorOpen">A<span class="a-bar" /></button>
          <div v-if="fontColorOpen" class="color-pop" @mousedown.stop>
            <ColorPicker :color="null" @commit="(hex) => { if (hex) applyInline('color', hex); fontColorOpen = false }" />
          </div>
          <div v-if="tagsOpen" class="color-pop tags-pop" @mousedown.stop>
            <button v-for="t in allTags" :key="t.id" class="tg-row" :class="{ on: tagIds.includes(t.id) }" @click="toggleTag(t)">
              <i class="tg-dot" :style="{ background: t.color ?? 'var(--text-3)' }" />{{ t.name }}<i v-if="tagIds.includes(t.id)" class="tg-check">✓</i>
            </button>
            <p v-if="!allTags.length" class="none">还没有标签</p>
            <div class="tg-new">
              <input v-model="newTagName" class="tg-input" placeholder="新标签" @keydown.enter.prevent="addTag" />
              <button class="tg-add" @click="addTag">添加</button>
            </div>
          </div>
        </div>
        <button class="tb" title="无序列表" @click="fmt('insertUnorderedList')">•</button>
        <button class="tb" title="编号列表" @click="fmt('insertOrderedList')">1.</button>
        <button class="tb" title="复选框列表（勾选状态随便签保存）" @click="insertChecklist">☑</button>
        <button class="tb" title="引用" @click="fmt('formatBlock', 'blockquote')">“”</button>
        <button class="tb" title="代码块" @click="fmt('formatBlock', 'pre')">&lt;/&gt;</button>
        <button class="tb" title="分隔线" @click="insertHr"><b>—</b></button>
        <div class="tb-color-wrap">
          <button class="tb" title="插入表格（最多 10×10）" @click="tableOpen = !tableOpen">▦</button>
          <div v-if="tableOpen" class="color-pop grid-pop" @mousedown.stop>
            <div class="grid" @mouseleave="gridHover = { r: 0, c: 0 }">
              <i
                v-for="n in 100"
                :key="n"
                class="g-cell"
                :class="{ on: rowOf(n) <= gridHover.r && colOf(n) <= gridHover.c }"
                @mouseenter="gridHover = { r: rowOf(n), c: colOf(n) }"
                @click="insertTable(gridHover.r, gridHover.c)"
              />
            </div>
            <p class="grid-hint">{{ gridHover.r }} × {{ gridHover.c }}</p>
          </div>
        </div>
        <button class="tb" title="链接（HTTP/HTTPS）" @click="openLinkPop"><Icon name="search" :size="12" /></button>
        <span class="tb-sep" />
        <button class="tb" title="添加附件（Word/Excel/PPT/PDF/TXT/压缩包/音视频，总量≤30MB）" @click="addAttachments">📎</button>
        <button class="tb" title="便签标签（选择或新建）" @click="tagsOpen = !tagsOpen">标</button>
        <button class="tb" title="把选中文字生成待办" @click="makeTodo">办</button>
        <span class="tb-sep" />
        <button class="tb" title="查找（Ctrl+F）" @click="findOpen ? closeFind() : openFind()"><Icon name="filter" :size="12" /></button>
        <button class="tb" title="大纲" @click="outlineOpen = !outlineOpen">☰</button>
        <span class="tb-sep" />
        <button class="tb" title="插入图片（PNG/JPEG/WebP，≤10MB）" @click="pickImage"><Icon name="plus" :size="12" /></button>
        <button
          class="tb"
          :class="{ painting: paintMode }"
          title="格式刷：选中带格式文字后点我，再选目标文字；双击连续使用，Esc 结束"
          @click="togglePaint(false)"
          @dblclick="togglePaint(true)"
        >✢</button>
        <button class="tb" title="清除格式" @click="fmt('removeFormat')">×</button>
      </div>

      <!-- L-15 表格工具条：光标在表格里时出现 -->
      <div v-if="kind === 'doc' && inTable" class="table-bar">
        <button title="在下方插入行" @click="addRow(true)">＋行</button>
        <button title="在右侧插入列" @click="addCol(true)">＋列</button>
        <button title="删除当前行" @click="delRow">删行</button>
        <button title="删除当前列" @click="delCol">删列</button>
        <button title="合并当前格与右边的格" @click="mergeRight">合并</button>
        <button title="拆分合并过的格" @click="splitCell">拆分</button>
        <span class="bar-sep" />
        <button title="单元格背景" @click="cellColorOpen = !cellColorOpen">背景</button>
        <button title="清空当前格" @click="clearCell">清空</button>
        <button title="删除整个表格" @click="delTable">删表格</button>
        <div v-if="cellColorOpen" class="bg-pop" @mousedown.stop>
          <button v-for="c in ['#ffffff', '#ffe08a', '#a8e6cf', '#9ad7ff', '#ffb3c7', '#e2a14a', '#c9b6f2', '#212730']" :key="c" class="bg-sw" :style="{ background: c }" @click="setCellBg(c)" />
          <button class="bg-sw none" title="清除背景" @click="clearCellBg">×</button>
        </div>
      </div>

      <div v-if="note?.tags.length" class="tags-row">
        <span v-for="name in note.tags" :key="name" class="tag-chip">
          <i class="tg-dot" :style="{ background: allTags.find((t) => t.name === name)?.color ?? 'var(--text-3)' }" />{{ name }}
        </span>
      </div>

      <div v-if="attachList.length" class="attach-strip">
        <div v-for="a in attachList" :key="a.name" class="attach" :title="`${a.name}（${fmtSize(a.size)}）`">
          <span class="at-ic">{{ attachIcon(a.name) }}</span>
          <span class="at-name">{{ a.name }}</span>
          <span class="at-size">{{ fmtSize(a.size) }}</span>
          <span class="at-ops">
            <button title="打开" @click="openAttachment(a.name)">打开</button>
            <button title="另存为" @click="saveAsAttachment(a.name)">另存</button>
            <button title="删除附件" @click="removeAttachment(a.name)">删</button>
          </span>
        </div>
      </div>

      <div v-if="findOpen" class="find-bar">
        <input
          ref="findInputEl"
          v-model="findText"
          class="find-input"
          placeholder="查找正文文字…"
          @input="rebuildFind"
          @keydown.enter.prevent="findNext($event.shiftKey ? -1 : 1)"
          @keydown.esc="closeFind"
        />
        <span class="find-count">{{ findText.trim() ? `${findIdx + 1}/${findRanges.length}` : '' }}</span>
        <button class="tb" title="上一个（Shift+Enter）" @click="findNext(-1)">↑</button>
        <button class="tb" title="下一个（Enter）" @click="findNext(1)">↓</button>
        <button class="tb" title="关闭查找" @click="closeFind">×</button>
      </div>

      <div class="editor-wrap">
        <div
          ref="editorEl"
          class="editor"
          contenteditable="true"
          @input="scheduleSave"
          @keydown="onEditorKeydown"
          @click="onEditorClick"
          @mouseover="onEditorMouseover"
          @mouseleave="onEditorMouseleave"
          @paste="onEditorPaste"
          @mousedown="onEditorMousedown"
          @dragover="onEditorDragover"
          @drop="onEditorDrop"
          @mouseup="onEditorMouseup"
        ></div>

        <!-- L-09 标题折叠箭头 -->
        <button
          v-if="foldArrow"
          class="fold-arrow"
          :class="{ folded: foldArrow.folded }"
          :style="{ top: `${foldArrow.y}px` }"
          :title="foldArrow.folded ? '展开' : '收起'"
          @mousedown.prevent
          @click="toggleFold"
        >▸</button>

        <!-- L-16 图片缩放/预览/删除 -->
        <div v-if="imgPop" class="img-pop" :style="{ left: `${imgPop.x}px`, top: `${imgPop.y}px` }">
          <button class="ip-btn" title="缩小" @click="imgScale(-10)">−</button>
          <span class="ip-pct">{{ imgPop.pct }}%</span>
          <button class="ip-btn" title="放大" @click="imgScale(10)">＋</button>
          <span class="ip-sep" />
          <button class="ip-btn wide" title="复制到剪贴板，可粘贴到外部文档" @click="imgCopy">复制</button>
          <button class="ip-btn wide" @click="previewSrc = popImg?.src || ''">预览</button>
          <button class="ip-btn wide danger" @click="imgRemove">删除</button>
        </div>
        <div v-if="previewSrc" class="img-preview" @click="previewSrc = ''">
          <img :src="previewSrc" alt="预览" />
        </div>

        <!-- 图片拖拽缩放手柄 -->
        <div
          v-if="imgPop"
          class="img-handle"
          :style="{ left: `${handlePos.x}px`, top: `${handlePos.y}px` }"
          title="拖动缩放"
          @pointerdown="startResize"
          @pointermove="onResizeMove"
          @pointerup="endResize"
          @pointercancel="endResize"
        />

        <!-- L-19 @ 关联选择器 -->
        <div v-if="atOpen" class="at-pop" :style="{ left: `${atPos.x}px`, top: `${atPos.y}px` }">
          <input v-model="atQuery" class="at-input" placeholder="搜索待办或便签…" @input="searchAt" @keydown.enter.prevent="atItems[0] && pickAt(atItems[0])" />
          <button v-for="(item, i) in atItems" :key="item.kind + item.id" class="at-item" :class="{ kind: item.kind }" @click="pickAt(item)">
            <span class="at-kind">{{ item.kind === 'todo' ? '☑' : '📝' }}</span>{{ item.title }}
          </button>
          <p v-if="!atItems.length" class="none">没有匹配的待办或便签</p>
        </div>

        <!-- L-22 本地历史面板 -->
        <div v-if="histOpen" class="hist-panel">
          <div class="ol-head"><span>本地历史（最近 48 个）</span><button title="关闭" @click="histOpen = false">×</button></div>
          <button v-for="h in history" :key="h.id" class="hist-row" @click="restoreHistory(h.id)">
            {{ h.createdAt.replace('T', ' ').slice(0, 16) }} <span class="hist-go">恢复</span>
          </button>
          <p v-if="!history.length" class="none">还没有历史版本，改动保存后会自动留存</p>
        </div>

        <!-- L-18 链接小窗 -->
        <div v-if="linkPop" class="link-pop" :style="{ left: `${linkPop.x}px`, top: `${linkPop.y}px` }">
          <input
            ref="linkInputEl"
            v-model="linkUrl"
            class="link-input"
            placeholder="https://…"
            @keydown.enter.prevent="confirmLink"
            @keydown.esc="linkPop = null"
          />
          <button class="lk-ok" @click="confirmLink">确定</button>
          <button class="lk-no" @click="linkPop = null">取消</button>
        </div>

        <!-- L-10 大纲 -->
        <div v-if="outlineOpen" class="outline">
          <div class="ol-head">
            <span>大纲</span>
            <button title="全部收起" @click="foldAll(true)">收起</button>
            <button title="全部展开" @click="foldAll(false)">展开</button>
            <button title="关闭大纲" @click="outlineOpen = false">×</button>
          </div>
          <div v-for="(o, i) in outline" :key="i" class="ol-item" :class="`lv${o.level}`" @click="jumpTo(o)">{{ o.text }}</div>
          <p v-if="!outline.length" class="none">正文里还没有标题</p>
        </div>
      </div>
    </template>

    <!-- timeline 时间轴便签：记录列表 + 新增（M-01） -->
    <template v-else>
      <div class="rec-add">
        <textarea v-model="recContent" class="rec-input" rows="2" placeholder="记录一条…"></textarea>
        <div class="rec-row">
          <input v-model="recWhen" type="datetime-local" class="rec-when" />
          <button class="rec-save" :disabled="!recContent.trim()" @click="addRecord">保存</button>
          <button class="rec-outline-btn" title="日期大纲：按日期定位、全部展开/收起" @click="recOutlineOpen = !recOutlineOpen">大纲</button>
        </div>
        <div v-if="recOutlineOpen" class="rec-outline">
          <div class="ro-head">
            <span class="ro-title">按日期定位</span>
            <button @click="recFoldAll(false)">全部展开</button>
            <button @click="recFoldAll(true)">全部收起</button>
            <button title="关闭大纲" @click="recOutlineOpen = false">×</button>
          </div>
          <div v-for="g in recordGroups" :key="'ro' + g.date" class="ro-item" @click="recJump(g.date)">
            {{ recDateLabel(g.date) }}<span class="ro-count">{{ g.items.length }}</span>
          </div>
          <p v-if="!recordGroups.length" class="none">还没有记录</p>
        </div>
      </div>
      <div class="rec-list">
        <template v-for="g in recordGroups" :key="g.date">
          <button class="rec-day" :data-rec-group="g.date" @click="toggleRecGroup(g.date)">
            <Icon :name="recFolded.has(g.date) ? 'chevron-right' : 'chevron-down'" :size="12" />
            <span class="rec-day-label">{{ recDateLabel(g.date) }}</span>
            <span class="rec-day-count">{{ g.items.length }}</span>
          </button>
          <template v-if="!recFolded.has(g.date)">
            <div v-for="record in g.items" :key="record.id" class="rec-item">
              <span class="rec-time">{{ record.happenedAt.slice(11, 16) }}</span>
              <p class="rec-content">{{ record.content }}</p>
              <button class="rec-del" title="删除记录" @click="deleteRecord(record.id)"><Icon name="trash" :size="12" /></button>
            </div>
          </template>
        </template>
        <p v-if="!records.length" class="none">还没有记录。</p>
      </div>
    </template>
  </div>
</template>

<style scoped>
.note-doc {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  overflow: hidden;
  background: var(--surface-panel);
}

.head {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 10px 12px 6px;
}

.title {
  flex: 1;
  min-width: 0;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--text-1);
  font-family: var(--app-font);
  font-size: calc(15px * var(--scale));
  font-weight: 700;
}

.save-state {
  flex: none;
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
}

.head-close {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  border-radius: calc(5px * var(--scale));
  color: var(--text-3);
}

.head-close:hover {
  background: var(--hover);
  color: var(--text-1);
}

.toolbar {
  display: flex;
  flex: none;
  align-items: center;
  gap: 2px;
  padding: 4px 10px;
  border-bottom: 1px solid var(--line);
  outline: none;
}

.tb {
  display: grid;
  place-items: center;
  min-width: 24px;
  height: 24px;
  border-radius: calc(5px * var(--scale));
  color: var(--text-2);
  font-size: 12px;
}

.tb:hover {
  background: var(--hover);
  color: var(--text-1);
}

/* L-11 格式刷激活态与光标 */
.tb.painting {
  background: var(--accent);
  color: var(--on-accent);
}

:global(body.fmt-painting) .editor {
  cursor: crosshair;
}

.tb-sep {
  width: 1px;
  height: 16px;
  margin: 0 4px;
  background: var(--line);
}

.tb-select {
  height: 24px;
  border: 0;
  background: transparent;
  color: var(--text-2);
  font-size: 11.5px;
}

.tb-select.wide {
  max-width: 96px;
}

.tb-color-wrap {
  position: relative;
}

.a-bar {
  position: absolute;
  left: 6px;
  right: 6px;
  bottom: 4px;
  height: 2px;
  background: var(--accent-strong);
}

.color-pop {
  position: absolute;
  left: 0;
  top: 28px;
  z-index: 50;
  padding: 8px;
  border: 1px solid var(--line);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 6px 18px rgba(0, 0, 0, 0.15);
}

.find-bar {
  display: flex;
  flex: none;
  align-items: center;
  gap: 4px;
  padding: 4px 10px;
  border-bottom: 1px solid var(--line);
  background: color-mix(in srgb, var(--accent) 6%, transparent);
}

.find-input {
  flex: 1;
  min-width: 0;
  height: 24px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(6px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 11.5px;
  padding: 0 8px;
  outline: none;
}

.find-count {
  flex: none;
  min-width: 36px;
  text-align: center;
  color: var(--text-3);
  font-size: 10.5px;
}

.editor-wrap {
  position: relative;
  display: flex;
  flex: 1;
  min-height: 0;
}

.editor {
  flex: 1;
  min-height: 0;
  padding: 10px 14px;
  overflow-y: auto;
  color: var(--text-1);
  font-family: var(--app-font);
  font-size: calc(13px * var(--body-scale, 1));
  line-height: 1.6;
  outline: none;
  -webkit-user-select: text;
  user-select: text;
}

/* L-09 标题折叠箭头：悬在标题左侧的窄条里 */
.fold-arrow {
  position: absolute;
  left: 1px;
  display: grid;
  place-items: center;
  width: 14px;
  height: 14px;
  border-radius: calc(4px * var(--scale));
  color: var(--text-3);
  font-size: 10px;
  line-height: 1;
  z-index: 5;
}

.fold-arrow:hover {
  background: var(--hover);
  color: var(--text-1);
}

.fold-arrow.folded {
  transform: rotate(0deg);
  color: var(--accent-strong);
}

/* L-16 图片工具条与大图预览 */
.img-pop {
  position: absolute;
  z-index: 30;
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 3px 5px;
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 4px 14px rgba(0, 0, 0, 0.14);
}

.ip-btn {
  display: grid;
  place-items: center;
  min-width: 20px;
  height: 20px;
  padding: 0 4px;
  border: 0;
  border-radius: calc(5px * var(--scale));
  color: var(--text-2);
  font-size: 12px;
}

.ip-btn:hover {
  background: var(--hover);
  color: var(--text-1);
}

.ip-btn.wide {
  padding: 0 8px;
  font-size: 11px;
}

.ip-btn.danger {
  color: #d4552e;
}

.ip-pct {
  min-width: 34px;
  text-align: center;
  color: var(--text-2);
  font-size: 11px;
}

.ip-sep {
  width: 1px;
  height: 14px;
  margin: 0 2px;
  background: var(--line);
}

.img-preview {
  position: fixed;
  inset: 0;
  z-index: 80;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0, 0, 0, 0.55);
  cursor: zoom-out;
}

.img-preview img {
  max-width: 88vw;
  max-height: 88vh;
  border-radius: calc(8px * var(--scale));
}

/* L-21 便签标签 */
.tags-row {
  display: flex;
  flex: none;
  flex-wrap: wrap;
  gap: 6px;
  padding: 4px 12px 0;
}

.tag-chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 1px 8px;
  border-radius: 999px;
  background: var(--hover);
  color: var(--text-2);
  font-size: 10.5px;
}

.tg-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  display: inline-block;
}

.tags-pop {
  width: 180px;
  max-height: 260px;
  overflow-y: auto;
}

.tg-row {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  padding: 5px 8px;
  border: 0;
  border-radius: calc(5px * var(--scale));
  background: transparent;
  color: var(--text-2);
  font-size: 11.5px;
  text-align: left;
}

.tg-row:hover {
  background: var(--hover);
}

.tg-row.on {
  color: var(--accent-strong);
}

.tg-check {
  margin-left: auto;
}

.tg-new {
  display: flex;
  gap: 4px;
  padding: 6px 4px 2px;
  border-top: 1px solid var(--line);
  margin-top: 4px;
}

.tg-input {
  flex: 1;
  min-width: 0;
  height: 24px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(5px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 11px;
  padding: 0 6px;
  outline: none;
}

.tg-add {
  height: 24px;
  padding: 0 8px;
  border: 0;
  border-radius: calc(5px * var(--scale));
  background: var(--accent);
  color: var(--on-accent);
  font-size: 11px;
}

/* L-15 表格 */
.editor :deep(.note-table) {
  border-collapse: collapse;
  margin: 0.4em 0;
  table-layout: fixed;
}

.editor :deep(.note-table td) {
  border: 1px solid var(--line-strong);
  padding: 6px 8px;
  min-width: 40px;
  min-height: 26px;
  vertical-align: top;
  font-size: 1em;
}

.table-bar {
  display: flex;
  flex: none;
  align-items: center;
  gap: 2px;
  padding: 3px 10px;
  border-bottom: 1px solid var(--line);
  background: color-mix(in srgb, var(--accent) 6%, transparent);
  position: relative;
}

.table-bar button {
  height: 22px;
  padding: 0 8px;
  border: 0;
  border-radius: calc(5px * var(--scale));
  background: transparent;
  color: var(--text-2);
  font-size: 11px;
}

.table-bar button:hover {
  background: var(--hover);
  color: var(--text-1);
}

.bar-sep {
  width: 1px;
  height: 14px;
  margin: 0 4px;
  background: var(--line);
}

.grid-pop {
  width: auto;
}

.grid {
  display: grid;
  grid-template-columns: repeat(10, 14px);
  gap: 2px;
}

.g-cell {
  width: 14px;
  height: 14px;
  border: 1px solid var(--line-strong);
  border-radius: 2px;
  background: var(--surface-input);
}

.g-cell.on {
  background: color-mix(in srgb, var(--accent) 40%, transparent);
  border-color: var(--accent);
}

.grid-hint {
  margin: 6px 0 0;
  text-align: center;
  color: var(--text-3);
  font-size: 10.5px;
}

.bg-pop {
  position: absolute;
  left: 50%;
  top: 26px;
  z-index: 45;
  display: grid;
  grid-template-columns: repeat(5, 22px);
  gap: 4px;
  padding: 6px;
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 4px 14px rgba(0, 0, 0, 0.14);
}

.bg-sw {
  width: 22px;
  height: 22px;
  border: 1px solid var(--line-strong);
  border-radius: calc(4px * var(--scale));
}

.bg-sw.none {
  display: grid;
  place-items: center;
  color: var(--text-2);
}

/* L-17 附件条 */
.attach-strip {
  display: flex;
  flex: none;
  flex-wrap: wrap;
  gap: 6px;
  padding: 6px 12px;
  border-bottom: 1px solid var(--line);
}

.attach {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  max-width: 260px;
  padding: 4px 10px;
  border: 1px solid var(--line);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-input);
  font-size: 11px;
}

.at-ic {
  font-size: 12px;
}

.at-name {
  max-width: 120px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-1);
}

.at-size {
  color: var(--text-3);
  font-size: 10px;
}

.at-ops {
  display: none;
  gap: 4px;
}

.attach:hover .at-ops {
  display: inline-flex;
}

.at-ops button {
  border: 0;
  background: transparent;
  color: var(--accent-strong);
  font-size: 10.5px;
}

.head-btn {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  border-radius: calc(5px * var(--scale));
  color: var(--text-3);
  font-size: 12px;
}

.head-btn:hover {
  background: var(--hover);
  color: var(--text-1);
}

/* L-19 @ 关联 */
.editor :deep(.at-ref) {
  color: var(--accent-strong);
  background: color-mix(in srgb, var(--accent) 10%, transparent);
  border-radius: 4px;
  padding: 0 3px;
  cursor: pointer;
  user-select: none;
}

.at-pop {
  position: absolute;
  z-index: 40;
  width: 240px;
  max-height: 240px;
  overflow-y: auto;
  padding: 4px;
  border: 1px solid var(--line);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 6px 18px rgba(0, 0, 0, 0.14);
}

.at-input {
  width: 100%;
  height: 24px;
  margin-bottom: 4px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(5px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 11.5px;
  padding: 0 6px;
  outline: none;
}

.at-item {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  padding: 5px 8px;
  border: 0;
  border-radius: calc(5px * var(--scale));
  background: transparent;
  color: var(--text-2);
  font-size: 11.5px;
  text-align: left;
}

.at-item:hover {
  background: var(--hover);
  color: var(--text-1);
}

.at-kind {
  font-size: 11px;
}

/* L-22 历史面板 */
.hist-panel {
  position: absolute;
  right: 6px;
  top: 8px;
  bottom: 8px;
  width: 220px;
  z-index: 25;
  overflow-y: auto;
  padding: 4px;
  border: 1px solid var(--line);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 6px 18px rgba(0, 0, 0, 0.12);
}

.hist-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  width: 100%;
  padding: 6px 8px;
  border: 0;
  border-radius: calc(5px * var(--scale));
  background: transparent;
  color: var(--text-2);
  font-size: 11px;
  text-align: left;
}

.hist-row:hover {
  background: var(--hover);
  color: var(--text-1);
}

.hist-go {
  color: var(--accent-strong);
}

/* 图片拖拽缩放手柄 */
.toolbar {
  position: relative;
}

.img-handle {
  position: absolute;
  z-index: 31;
  width: 14px;
  height: 14px;
  border: 2px solid var(--accent);
  border-radius: 3px;
  background: var(--surface-panel);
  cursor: nwse-resize;
  touch-action: none;
}

/* L-18 链接小窗 */
.link-pop {
  position: absolute;
  z-index: 30;
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 4px;
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 4px 14px rgba(0, 0, 0, 0.14);
}

.link-input {
  width: 190px;
  height: 24px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(5px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 11px;
  padding: 0 6px;
  outline: none;
}

.lk-ok,
.lk-no {
  height: 24px;
  padding: 0 8px;
  border: 0;
  border-radius: calc(5px * var(--scale));
  font-size: 11px;
}

.lk-ok {
  background: var(--accent);
  color: var(--on-accent);
}

.lk-no {
  background: var(--hover);
  color: var(--text-2);
}

/* L-10 大纲 */
.outline {
  position: absolute;
  right: 6px;
  top: 8px;
  bottom: 8px;
  width: 158px;
  z-index: 20;
  display: flex;
  flex-direction: column;
  overflow-y: auto;
  border: 1px solid var(--line);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 6px 18px rgba(0, 0, 0, 0.12);
  padding: 4px;
}

.ol-head {
  display: flex;
  flex: none;
  align-items: center;
  gap: 2px;
  padding: 2px 4px 6px;
  color: var(--text-2);
  font-size: 11px;
  font-weight: 700;
}

.ol-head span {
  flex: 1;
}

.ol-head button {
  padding: 1px 5px;
  border-radius: calc(4px * var(--scale));
  color: var(--text-3);
  font-size: 10.5px;
}

.ol-head button:hover {
  background: var(--hover);
  color: var(--text-1);
}

.ol-item {
  padding: 3px 6px;
  border-radius: calc(5px * var(--scale));
  color: var(--text-2);
  font-size: 11.5px;
  line-height: 1.4;
  cursor: pointer;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ol-item:hover {
  background: var(--hover);
  color: var(--text-1);
}

.ol-item.lv1 {
  font-weight: 700;
  color: var(--text-1);
}

.ol-item.lv2 {
  padding-left: 16px;
}

.ol-item.lv3 {
  padding-left: 26px;
  font-size: 11px;
}

.editor :deep(h1) { font-size: 1.5em; margin: 0.6em 0 0.3em; }
.editor :deep(h2) { font-size: 1.3em; margin: 0.5em 0 0.3em; }
.editor :deep(h3) { font-size: 1.15em; margin: 0.5em 0 0.3em; }
.editor :deep(ul), .editor :deep(ol) { padding-left: 1.4em; }
.editor :deep(blockquote) { margin: 0.4em 0; padding-left: 10px; border-left: 3px solid var(--line-strong); color: var(--text-2); }
.editor :deep(pre) {
  margin: 0.4em 0;
  padding: 8px 10px;
  border-radius: calc(6px * var(--scale));
  background: color-mix(in srgb, var(--text-1) 8%, transparent);
  font-family: Consolas, monospace;
  font-size: 0.92em;
}

.editor :deep(hr) {
  border: 0;
  border-top: 1px solid var(--line-strong);
  margin: 0.8em 0;
}

.editor :deep(img) {
  max-width: 100%;
  border-radius: calc(6px * var(--scale));
}

/* 悬停图片：主题色描边提示可缩放 */
.editor :deep(img:hover) {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
  cursor: nwse-resize;
}

.editor :deep(a) {
  color: var(--accent-strong);
}

/* L-13 复选框列表 */
.editor :deep(.checklist) {
  list-style: none;
  padding-left: 0.2em;
  margin: 0.3em 0;
}

.editor :deep(.checklist li) {
  display: flex;
  align-items: baseline;
  gap: 6px;
  margin: 2px 0;
}

.editor :deep(.ck-box) {
  flex: none;
  display: inline-block;
  width: 13px;
  height: 13px;
  border: 1.5px solid var(--text-3);
  border-radius: 3px;
  vertical-align: -2px;
  cursor: pointer;
  position: relative;
  top: 1px;
}

.editor :deep(li[data-checked='1']) {
  color: var(--text-3);
  text-decoration: line-through;
}

.editor :deep(li[data-checked='1'] .ck-box) {
  border-color: var(--accent);
  background: var(--accent);
}

.editor :deep(li[data-checked='1'] .ck-box)::after {
  content: '';
  position: absolute;
  left: 3px;
  top: 0px;
  width: 4px;
  height: 8px;
  border: solid var(--on-accent);
  border-width: 0 1.5px 1.5px 0;
  transform: rotate(45deg);
}

/* L-10 大纲跳转闪烁 */
.editor :deep(.ol-flash) {
  animation: ol-flash 1.2s ease;
}

@keyframes ol-flash {
  0%, 60% { background: color-mix(in srgb, var(--accent) 18%, transparent); }
  100% { background: transparent; }
}

/* L-20 查找高亮（Custom Highlight API，全局伪元素） */
:global(::highlight(note-find)) {
  background: color-mix(in srgb, #ffd500 45%, transparent);
}

:global(::highlight(note-find-cur)) {
  background: var(--accent);
  color: var(--on-accent);
}

.rec-add {
  flex: none;
  padding: 8px 12px;
  border-bottom: 1px solid var(--line);
}

.rec-input {
  width: 100%;
  padding: 6px 8px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(7px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-family: var(--app-font);
  font-size: 12px;
  resize: none;
}

.rec-row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 6px;
}

.rec-when {
  flex: 1;
  height: 24px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(6px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 11px;
}

.rec-save {
  height: 24px;
  padding: 0 10px;
  border: 0;
  border-radius: calc(6px * var(--scale));
  background: var(--accent);
  color: var(--on-accent);
  font-size: 11px;
}

.rec-save:disabled {
  opacity: 0.4;
}

/* 时间轴日期分组（本次更新） */
.rec-day {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  margin-top: 10px;
  padding: 5px 8px;
  border-radius: calc(6px * var(--scale));
  background: var(--surface-muted);
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
  font-weight: 600;
  text-align: left;
}

.rec-day:hover {
  color: var(--text-1);
}

.rec-day-count {
  margin-left: auto;
  color: var(--text-3);
  font-weight: 400;
}

.rec-outline-btn {
  flex: none;
  margin-left: auto;
  padding: 2px 10px;
  border: 1px solid var(--line);
  border-radius: calc(6px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.rec-outline-btn:hover {
  background: var(--hover);
  color: var(--text-1);
}

.rec-outline {
  margin-top: 8px;
  padding: 8px;
  border: 1px solid var(--line);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-raised);
}

.ro-head {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 6px;
}

.ro-title {
  flex: 1;
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
  font-weight: 600;
}

.ro-head button {
  padding: 2px 8px;
  border: 1px solid var(--line);
  border-radius: calc(5px * var(--scale));
  color: var(--text-2);
  font-size: calc(10.5px * var(--scale));
}

.ro-head button:hover {
  background: var(--hover);
  color: var(--text-1);
}

.ro-item {
  display: flex;
  align-items: center;
  padding: 4px 6px;
  border-radius: calc(5px * var(--scale));
  color: var(--text-1);
  font-size: calc(11.5px * var(--scale));
  cursor: pointer;
}

.ro-item:hover {
  background: var(--hover);
}

.ro-count {
  margin-left: auto;
  color: var(--text-3);
}

.rec-list {
  flex: 1;
  min-height: 0;
  padding: 6px 12px;
  overflow-y: auto;
}

.rec-item {
  position: relative;
  padding: 6px 8px;
  border-bottom: 1px solid color-mix(in srgb, var(--line) 50%, transparent);
}

.rec-time {
  color: var(--text-3);
  font-size: 10.5px;
}

.rec-content {
  margin: 2px 0 0;
  color: var(--text-1);
  font-size: 12px;
  white-space: pre-wrap;
}

.rec-del {
  position: absolute;
  right: 4px;
  top: 6px;
  display: none;
  place-items: center;
  width: 20px;
  height: 20px;
  border-radius: calc(5px * var(--scale));
  color: var(--text-3);
}

.rec-item:hover .rec-del {
  display: grid;
}

.rec-del:hover {
  background: var(--hover);
  color: var(--text-1);
}

.none {
  margin: 10px 4px;
  color: var(--text-3);
  font-size: 11px;
}
</style>
