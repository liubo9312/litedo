import re
"""PDF 系统打印导出 + 应用内快捷键。运行目录 = litedo/"""

# ---------- 后端：search_print_html ----------
p = 'src-tauri/src/commands.rs'
s = open(p, encoding='utf-8').read()
old = "// ---- E-09 待办模板 ----"
new = """// ---- PDF 走系统打印（WebView2 打印对话框里有“另存为 PDF”）----

#[tauri::command]
pub fn search_print_html(rows: Vec<crate::search_export_data::SearchRow>) -> AppResult<String> {
    let generated = crate::timeutil::now_stamp();
    Ok(crate::search_export_data::render_html(&rows, &generated))
}

// ---- E-09 待办模板 ----"""
assert old in s, 'commands anchor'
s = s.replace(old, new, 1)
open(p, 'w', encoding='utf-8').write(s)

# lib.rs 注册
p = 'src-tauri/src/lib.rs'
s = open(p, encoding='utf-8').read()
if 'search_print_html' not in s:
    old = '            commands::template_list,'
    new = '            commands::template_list,\n            commands::search_print_html,'
    assert old in s, 'lib register'
    s = s.replace(old, new, 1)
    open(p, 'w', encoding='utf-8').write(s)

# render_html 可见性：search_export_data.rs 的 render_html 是 pub 吗
p = 'src-tauri/src/search_export_data.rs'
s = open(p, encoding='utf-8').read()
if not re.search(r'pub fn render_html', s):
    s = s.replace('fn render_html(', 'pub fn render_html(', 1)
    open(p, 'w', encoding='utf-8').write(s)
    print('render_html made pub')
else:
    print('render_html already pub')

# ---------- api.ts：printHtml ----------
p = 'src/lib/api.ts'
s = open(p, encoding='utf-8').read()
old = "    exportResults: (rows: SearchRow[], format: string, path: string) => call<number>('export_search_results', { rows, format, path }),"
new = """    exportResults: (rows: SearchRow[], format: string, path: string) => call<number>('export_search_results', { rows, format, path }),
    /** PDF 走系统打印：返回打印用 HTML，前端放进 iframe 调打印对话框 */
    printHtml: (rows: SearchRow[]) => call<string>('search_print_html', { rows }),"""
assert old in s, 'api searchExport anchor'
s = s.replace(old, new, 1)
open(p, 'w', encoding='utf-8').write(s)

# ---------- SearchExportApp.vue ----------
p = 'src/searchexport/SearchExportApp.vue'
s = open(p, encoding='utf-8').read()
old = "          <option value=\"pdf\" disabled>PDF 文档（后续版本提供）</option>"
new = "          <option value=\"pdf\">PDF 文档（系统打印，可另存为 PDF）</option>"
assert old in s, 'pdf option anchor'
s = s.replace(old, new, 1)

old = """async function doExport() {
  const chosen = rows.value.filter((row) => checked.value.has(row.id))
  if (!chosen.length) {
    ui.notify('请先勾选要导出的待办')
    return
  }
  const { save } = await import('@tauri-apps/plugin-dialog')"""
new = """async function doExport() {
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
  const { save } = await import('@tauri-apps/plugin-dialog')"""
assert old in s, 'doExport anchor'
s = s.replace(old, new, 1)
open(p, 'w', encoding='utf-8').write(s)

# FORMAT_OPTIONS 里补 pdf 条目（供 ext/label 查找）
p = 'src/searchexport/SearchExportApp.vue'
s = open(p, encoding='utf-8').read()
old = "  { value: 'txt', label: '纯文本清单', ext: 'txt' },\n]"
new = "  { value: 'txt', label: '纯文本清单', ext: 'txt' },\n  { value: 'pdf', label: 'PDF 文档', ext: 'pdf' },\n]"
if old in s:
    s = s.replace(old, new, 1)
    open(p, 'w', encoding='utf-8').write(s)
    print('FORMAT_OPTIONS extended')
else:
    print('FORMAT_OPTIONS already has pdf or pattern differs')

# ---------- 应用内快捷键：App.vue 全局 keydown ----------
p = 'src/App.vue'
s = open(p, encoding='utf-8').read()
hook = "function invokeListReminders() {"
new_fn = """// 应用内快捷键（输入框/富文本区域不接管）：n 新建、/ 聚焦输入、1/2/3/4 切视图、t 回今天、c 日历、q 检索导出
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

function invokeListReminders() {"""
assert hook in s, 'App keydown anchor'
s = s.replace(hook, new_fn, 1)

# 挂监听：找 onMounted 区里的现有监听模式
m = re.search(r'onMounted\(\(\) => \{', s)
assert m, 'App onMounted'
insert_at = s.find('\n', m.start()) + 1
s = s[:insert_at] + "  window.addEventListener('keydown', onAppKeydown)\n" + s[insert_at:]
# 卸载：找 onUnmounted
m2 = re.search(r'onUnmounted\(\(\) => \{', s)
if m2:
    insert2 = s.find('\n', m2.start()) + 1
    s = s[:insert2] + "  window.removeEventListener('keydown', onAppKeydown)\n" + s[insert2:]
open(p, 'w', encoding='utf-8').write(s)
print('shortcuts wired')
