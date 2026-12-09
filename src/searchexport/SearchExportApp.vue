<script setup lang="ts">
// 检索和导出窗口（V-01）：搜索 + 筛选（V-02）+ 勾选结果 + 导出（V-03/V-04）。
// 便签还没有，便签栏灰置；导出的是当时的内容副本（V-05）。
import { computed, onMounted, ref } from 'vue'
import { api, messageOf } from '../lib/api'
import { useSettings } from '../stores/settings'
import { useUi } from '../stores/ui'
import Icon from '../components/Icon.vue'
import Toast from '../components/Toast.vue'

const ui = useUi()
// 新窗口铁律：先 settings.load() 挂主题变量（不调 = 整窗白底无样式）
const settings = useSettings()

const search = ref('')
const start = ref('')
const end = ref('')
const tag = ref('')
const status = ref('')
const priority = ref<'' | '0' | '1' | '2' | '3'>('')
const rows = ref<Row[]>([])
const checked = ref<Set<string>>(new Set())
const loading = ref(false)

const tags = ref<{ id: string; name: string }[]>([])

interface Row {
  id: string
  title: string
  listName: string | null
  dueDate: string | null
  startTime: string | null
  priority: number
  done: boolean
  completedAt: string | null
  notes: string
  repeatRule: string | null
  tags: string[]
  stepTitles: string[]
}

async function runSearch() {
  loading.value = true
  const ok = await ui.perform(async () => {
    rows.value = await api.searchExport.search({
      search: search.value,
      start: start.value || null,
      end: end.value || null,
      tag: tag.value,
      status: status.value,
      priority: priority.value === '' ? null : Number(priority.value),
    })
    checked.value = new Set()
  })
  loading.value = false
  if (!ok) rows.value = []
}

function resetFilter() {
  search.value = ''
  start.value = ''
  end.value = ''
  tag.value = ''
  status.value = ''
  priority.value = ''
  void runSearch()
}

const allChecked = computed(() => rows.value.length > 0 && rows.value.every((row) => checked.value.has(row.id)))

function toggleAll() {
  checked.value = allChecked.value ? new Set() : new Set(rows.value.map((row) => row.id))
}

function toggleRow(id: string) {
  const next = new Set(checked.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  checked.value = next
}

const FORMAT_OPTIONS = [
  { value: 'html', label: 'HTML 图文文档', ext: 'html' },
  { value: 'doc', label: 'Word 文档', ext: 'doc' },
  { value: 'xls', label: 'Excel 工作簿', ext: 'xls' },
  { value: 'csv', label: 'CSV 表格', ext: 'csv' },
  { value: 'txt', label: '纯文本清单', ext: 'txt' },
  { value: 'pdf', label: 'PDF 文档', ext: 'pdf' },
]

const format = ref('html')
const exporting = ref(false)
const lastExport = ref<{ path: string } | null>(null)

async function doExport() {
  const chosen = rows.value.filter((row) => checked.value.has(row.id))
  if (!chosen.length) {
    ui.notify('请先勾选要导出的待办')
    return
  }
  // PDF：系统打印——打印对话框里选“另存为 PDF”即可
  if (format.value === 'pdf') {
    const html = await ui.perform(() => api.searchExport.printHtml(chosen))
    if (!html) return
    const iframe = document.createElement('iframe')
    iframe.setAttribute('aria-hidden', 'true')
    iframe.style.position = 'fixed'
    iframe.style.right = '0'
    iframe.style.bottom = '0'
    iframe.style.width = '0'
    iframe.style.height = '0'
    iframe.style.border = '0'
    iframe.srcdoc = String(html)
    iframe.onload = () => {
      iframe.contentWindow?.focus()
      iframe.contentWindow?.print()
      window.setTimeout(() => iframe.remove(), 60000)
    }
    document.body.appendChild(iframe)
    return
  }
  const { save } = await import('@tauri-apps/plugin-dialog')
  const fmt = FORMAT_OPTIONS.find((f) => f.value === format.value)!
  const stamp = new Date()
    .toLocaleString('sv-SE', { year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit' })
    .replace(/(\d{4}-\d{2}-\d{2}) (\d{2}):(\d{2})/, '$1-$2$3')
  const path = await save({
    title: '导出检索结果',
    defaultPath: `LiteDo-导出-${stamp}.${fmt.ext}`,
    filters: [{ name: fmt.label, extensions: [fmt.ext] }],
  })
  if (!path) return
  exporting.value = true
  const ok = await ui.perform(async () => {
    await api.searchExport.export(chosen, format.value, path)
  })
  exporting.value = false
  if (ok) {
    lastExport.value = { path }
    ui.notify(`已导出 ${chosen.length} 条到 ${path}`)
  }
}

async function openLast() {
  if (!lastExport.value) return
  await ui.perform(() => api.data.openPath(lastExport.value!.path))
}

async function openFolder() {
  if (!lastExport.value) return
  const dir = lastExport.value.path.replace(/[/\\][^/\\]+$/, '')
  await ui.perform(() => api.data.openPath(dir))
}

onMounted(async () => {
  document.title = '检索和导出'
  await settings.load()
  await runSearch()
  try {
    tags.value = await api.tags.list()
  } catch {
    tags.value = []
  }
})
</script>

<template>
  <div class="sx">
    <header class="bar" data-tauri-drag-region>
      <span class="bar-title" data-tauri-drag-region>检索和导出</span>
      <button class="close" title="关闭" @click="api.searchExport.hide()"><Icon name="close" :size="14" /></button>
    </header>

    <div class="body">
      <!-- 便签还没有：灰置占位（V-01 分两栏，便签就绪后开放） -->
      <p class="hint">搜索待办与便签，勾选结果后导出。便签功能就绪后开放便签检索。</p>

      <div class="search-row">
        <input
          v-model="search"
          class="search"
          placeholder="搜索标题、详情、子任务或标签…"
          @keydown.enter="runSearch"
        />
        <button class="pill-btn accent" @click="runSearch">检索</button>
      </div>

      <div class="filter-row">
        <label>时间段 <input v-model="start" type="date" @change="runSearch" /> <input v-model="end" type="date" @change="runSearch" /></label>
        <label>标签
          <select @change="tag = ($event.target as HTMLSelectElement).value; runSearch()">
            <option value="">全部</option>
            <option v-for="t in tags" :key="t.id" :value="t.name">{{ t.name }}</option>
          </select>
        </label>
        <label>状态
          <select @change="status = ($event.target as HTMLSelectElement).value; runSearch()">
            <option value="">全部</option>
            <option value="undone">未完成</option>
            <option value="done">已完成</option>
          </select>
        </label>
        <label>优先级
          <select @change="priority = ($event.target as HTMLSelectElement).value as any; runSearch()">
            <option value="">全部</option>
            <option value="1">高</option>
            <option value="2">中</option>
            <option value="3">低</option>
            <option value="0">无</option>
          </select>
        </label>
        <button class="pill-btn" @click="resetFilter">重置筛选</button>
      </div>

      <div class="result-head">
        <label class="check"><input type="checkbox" :checked="allChecked" @change="toggleAll" />全选</label>
        <span class="count">{{ checked.size }}/{{ rows.length }} 条被勾选</span>
      </div>

      <div class="rows">
        <p v-if="!rows.length && !loading" class="empty">没有符合条件的结果。</p>
        <label v-for="row in rows" :key="row.id" class="row" :class="{ done: row.done }">
          <input type="checkbox" :checked="checked.has(row.id)" @change="toggleRow(row.id)" />
          <span class="title">{{ row.title }}</span>
          <span class="meta">{{ row.listName ?? '未归清单' }}｜{{ row.dueDate ?? '待安排' }}{{ row.startTime ? ' ' + row.startTime : '' }}｜{{ row.done ? '已完成' : '未完成' }}</span>
        </label>
      </div>

      <div class="export-row">
        <select v-model="format" class="control">
          <option v-for="f in FORMAT_OPTIONS" :key="f.value" :value="f.value">{{ f.label }}</option>
          <option value="pdf">PDF 文档（系统打印，可另存为 PDF）</option>
        </select>
        <button class="pill-btn accent" :disabled="exporting || !checked.size" @click="doExport">{{ exporting ? '正在导出…' : '导出' }}</button>
        <template v-if="lastExport">
          <button class="pill-btn" @click="openLast">打开文件</button>
          <button class="pill-btn" @click="openFolder">打开文件夹</button>
        </template>
      </div>
    </div>

    <Toast />
  </div>
</template>

<style scoped>
.sx {
  display: flex;
  flex-direction: column;
  height: 100vh;
  background: var(--surface-panel);
  color: var(--text-1);
}

.bar {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: space-between;
  height: 40px;
  padding: 0 10px;
  border-bottom: 1px solid var(--line);
  background: var(--surface-title);
  -webkit-user-select: none;
  user-select: none;
}

.bar-title {
  color: var(--text-1);
  font-size: calc(13px * var(--scale));
  font-weight: 700;
}

.close {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  border-radius: calc(6px * var(--scale));
  color: var(--text-3);
}

.close:hover {
  background: var(--hover);
  color: var(--text-1);
}

.body {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
  padding: 12px 14px;
}

.hint {
  margin: 0 0 8px;
  color: var(--text-3);
  font-size: 11px;
}

.search-row {
  display: flex;
  gap: 8px;
  margin-bottom: 8px;
}

.search {
  flex: 1;
  height: 28px;
  padding: 0 10px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(7px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 12px;
}

.search:focus {
  outline: none;
  border-color: color-mix(in srgb, var(--accent) 45%, transparent);
}

.filter-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
  margin-bottom: 10px;
}

.filter-row label {
  display: flex;
  align-items: center;
  gap: 5px;
  color: var(--text-2);
  font-size: 11.5px;
  white-space: nowrap;
}

.filter-row select,
.filter-row input[type='date'] {
  height: 26px;
  padding: 0 6px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(7px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 11.5px;
}

.result-head {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 4px 2px 6px;
  border-bottom: 1px solid var(--line);
}

.check {
  display: flex;
  align-items: center;
  gap: 5px;
  color: var(--text-2);
  font-size: 11.5px;
}

.count {
  color: var(--text-3);
  font-size: 11px;
}

.rows {
  flex: 1;
  min-height: 0;
  margin: 4px 0;
  overflow-y: auto;
}

.empty {
  margin: 14px 4px;
  color: var(--text-3);
  font-size: 11.5px;
}

.row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 5px 6px;
  border-radius: calc(6px * var(--scale));
  font-size: 12px;
  cursor: pointer;
}

.row:hover {
  background: var(--hover);
}

.row .title {
  flex: none;
  max-width: 45%;
  overflow: hidden;
  color: var(--text-1);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.row.done .title {
  color: var(--completed-text);
  text-decoration: line-through;
}

.row .meta {
  overflow: hidden;
  color: var(--text-3);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.export-row {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 10px 0 0;
  border-top: 1px solid var(--line);
}

.export-row .control {
  height: 28px;
  padding: 0 8px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(7px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 11.5px;
}
</style>
