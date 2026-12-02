"""给 NoteDocument.vue 加 L-15 表格功能。"""
P = 'src/components/NoteDocument.vue'
s = open(P, encoding='utf-8').read()

# ===== 脚本部分 =====
old = "// ---- L-23 生成待办：选中的文字生成一条关联待办 ----"
new = """// ---- L-15 表格：插入(≤10×10)/增删行列/合并拆分/单元格背景/清空/删表格/拖列宽行高 ----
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
  if (Math.abs(event.clientX - r.right) <= 6 && r.width > 60) {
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

// ---- L-23 生成待办：选中的文字生成一条关联待办 ----"""
assert old in s, 'script anchor'
s = s.replace(old, new, 1)

old = "  document.addEventListener('mousedown', onDocMousedown)\n})"
new = "  document.addEventListener('mousedown', onDocMousedown)\n  document.addEventListener('selectionchange', trackTable)\n})"
assert old in s, 'mount anchor'
s = s.replace(old, new, 1)

old = "  document.removeEventListener('mousedown', onDocMousedown)\n})"
new = "  document.removeEventListener('mousedown', onDocMousedown)\n  document.removeEventListener('selectionchange', trackTable)\n})"
assert old in s, 'unmount anchor'
s = s.replace(old, new, 1)

# ===== 模板 =====
old = '          @mousedown="onImageMousedown"'
new = '          @mousedown="onEditorMousedown"'
assert old in s, 'editor mousedown anchor'
s = s.replace(old, new, 1)

old = '''        <button class="tb" title="分隔线" @click="insertHr"><b>—</b></button>'''
new = '''        <button class="tb" title="分隔线" @click="insertHr"><b>—</b></button>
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
        </div>'''
assert old in s, 'table button anchor'
s = s.replace(old, new, 1)

old = '''      <div v-if="note?.tags.length" class="tags-row">'''
new = '''      <!-- L-15 表格工具条：光标在表格里时出现 -->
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

      <div v-if="note?.tags.length" class="tags-row">'''
assert old in s, 'table bar anchor'
s = s.replace(old, new, 1)

# ===== 样式 =====
old = "/* 图片拖拽缩放手柄 */"
new = """/* L-15 表格 */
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

/* 图片拖拽缩放手柄 */"""
assert old in s, 'css anchor'
s = s.replace(old, new, 1)

open(P, 'w', encoding='utf-8').write(s)
print('tables patched')
