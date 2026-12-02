"""NoteDocument.vue：L-17 附件 / L-19 @关联 / L-22 历史 / L-24 冲突提示与独立窗口按钮。"""
P = 'src/components/NoteDocument.vue'
s = open(P, encoding='utf-8').read()

# ===== 脚本 =====
old = "// ---- L-23 生成待办：选中的文字生成一条关联待办 ----"
new = """// ---- L-17 附件：文件存数据目录，元数据随手签保存；总量上限 30MB ----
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

// ---- L-23 生成待办：选中的文字生成一条关联待办 ----"""
assert old in s, 'script anchor'
s = s.replace(old, new, 1)

# 挂载：附件加载
old = "  void loadTags()\n  void api.fonts.list()"
new = "  void loadTags()\n  void loadAttachments()\n  void api.fonts.list()"
assert old in s, 'mount2'
s = s.replace(old, new, 1)

# keydown：@ 触发选择器
old = """  if (event.key === 'Escape') {
    closeFind()
    linkPop.value = null
    stopPaint()
    toolbarEl.value?.focus()
    return
  }"""
new = """  if (event.key === 'Escape') {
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
  }"""
assert old in s, 'keydown'
s = s.replace(old, new, 1)

# click：@ 引用跳转
old = """  const img = target.closest?.('img')
  if (img && editorEl.value?.contains(img)) {
    showImgPop(img as HTMLImageElement)
    return
  }"""
new = """  const atRef = target.closest?.('.at-ref') as HTMLElement | null
  if (atRef) {
    jumpAtRef(atRef)
    return
  }
  const img = target.closest?.('img')
  if (img && editorEl.value?.contains(img)) {
    showImgPop(img as HTMLImageElement)
    return
  }"""
assert old in s, 'click anchor'
s = s.replace(old, new, 1)

# save：冲突检查
old = """    saveState.value = 'saved'
  } catch (error) {"""
new = """    saveState.value = 'saved'
    void checkConflict()
  } catch (error) {"""
assert old in s, 'save anchor'
s = s.replace(old, new, 1)

# ===== 模板 =====
# 标题栏加：独立窗口 / 历史
old = """      <span class="save-state">{{ saveState === 'saving' ? '保存中' : saveState === 'saved' ? '已保存' : '' }}</span>
      <button class="head-close" title="关闭" @click="emit('close')"><Icon name="close" :size="14" /></button>"""
new = """      <span class="save-state">{{ saveState === 'saving' ? '保存中' : saveState === 'saved' ? '已保存' : '' }}</span>
      <button class="head-btn" title="本地历史（最近 48 个版本）" @click="openHistory">⏱</button>
      <button class="head-btn" title="在独立窗口打开" @click="emit('openWindow')">⧉</button>
      <button class="head-close" title="关闭" @click="emit('close')"><Icon name="close" :size="14" /></button>"""
assert old in s, 'head anchor'
s = s.replace(old, new, 1)

# emits 声明加 openWindow
old = "const emit = defineEmits<{ close: [] }>()"
new = "const emit = defineEmits<{ close: []; openWindow: [] }>()"
assert old in s, 'emits anchor'
s = s.replace(old, new, 1)

# 附件条（工具栏上方）+ @ 弹层 + 历史面板
old = """      <div v-if="findOpen" class="find-bar">"""
new = """      <div v-if="attachList.length" class="attach-strip">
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

      <div v-if="findOpen" class="find-bar">"""
assert old in s, 'attach strip anchor'
s = s.replace(old, new, 1)

old = """        <button class="tb" title="便签标签（选择或新建）" @click="tagsOpen = !tagsOpen">标</button>"""
new = """        <button class="tb" title="添加附件（Word/Excel/PPT/PDF/TXT/压缩包/音视频，总量≤30MB）" @click="addAttachments">📎</button>
        <button class="tb" title="便签标签（选择或新建）" @click="tagsOpen = !tagsOpen">标</button>"""
assert old in s, 'attach button anchor'
s = s.replace(old, new, 1)

# 编辑器容器里加 @ 弹层 + 历史面板
old = """        <!-- L-18 链接小窗 -->"""
new = """        <!-- L-19 @ 关联选择器 -->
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

        <!-- L-18 链接小窗 -->"""
assert old in s, 'pops anchor'
s = s.replace(old, new, 1)

# ===== 样式 =====
old = "/* 图片拖拽缩放手柄 */"
new = """/* L-17 附件条 */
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

/* 图片拖拽缩放手柄 */"""
assert old in s, 'css anchor'
s = s.replace(old, new, 1)
open(P, 'w', encoding='utf-8').write(s)
print('NoteDocument patched')
