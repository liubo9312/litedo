"""便签编辑器结构批验证：自动保存修复 / 复选框 L-13 / 折叠 L-09 / 大纲 L-10 / 查找 L-20 / 链接 L-18。
结束时保留一张「功能演示」便签供手动查看。
用法: python -I scripts/test-note-editor-batch.py
"""
import base64
import json
import sqlite3
import sys
import time
import urllib.request

sys.path.insert(0, 'scripts')
import websocket

INV = 'window.__TAURI_INTERNALS__.invoke'
DB = r'C:\Users\Admin\AppData\Roaming\com.litedo.app\litedo.db'


def eval_target(ws_url, expr):
    ws = websocket.create_connection(ws_url, timeout=20)
    ws.send(json.dumps({'id': 1, 'method': 'Runtime.evaluate', 'params': {'expression': expr, 'returnByValue': True, 'awaitPromise': True}}))
    ws.settimeout(15)
    while True:
        try:
            msg = json.loads(ws.recv())
        except Exception:
            ws.close()
            return None
        if msg.get('id') == 1:
            ws.close()
            return msg['result'].get('result', {}).get('value')


def targets():
    return [p for p in json.load(urllib.request.urlopen('http://127.0.0.1:9222/json')) if p.get('type') == 'page']


class Driver:
    def __init__(self, ws_url):
        self.ws = websocket.create_connection(ws_url, timeout=15)
        self.mid = [100]

    def _send(self, method, params):
        self.mid[0] += 1
        self.ws.send(json.dumps({'id': self.mid[0], 'method': method, 'params': params}))
        self.ws.settimeout(12)
        while True:
            m = json.loads(self.ws.recv())
            if m.get('id') == self.mid[0]:
                return m

    def click(self, x, y):
        self._send('Input.dispatchMouseEvent', {'type': 'mousePressed', 'x': x, 'y': y, 'button': 'left', 'clickCount': 1})
        self._send('Input.dispatchMouseEvent', {'type': 'mouseReleased', 'x': x, 'y': y, 'button': 'left', 'clickCount': 1})

    def move(self, x, y):
        self._send('Input.dispatchMouseEvent', {'type': 'mouseMoved', 'x': x, 'y': y})


def db_content(title):
    db = sqlite3.connect(DB, timeout=3)
    row = db.execute("select content from notes where title = ?", (title,)).fetchone()
    db.close()
    return row[0] if row else None


time.sleep(2)
main = next(p for p in targets() if eval_target(p['webSocketDebuggerUrl'], "window.__LITEDO_WINDOW ?? 'none'") == 'main')
w = main['webSocketDebuggerUrl']
d = Driver(w)

# 0) 准备：清掉旧的功能演示，建新的，重载，点开
eval_target(w, f"(async () => {{ const l = await {INV}('notes_list'); for (const n of l) if (n.title === '功能演示') await {INV}('notes_purge', {{ id: n.id }}); await {INV}('notes_create', {{ kind: 'doc', title: '功能演示' }}); return 1 }})()")
ws0 = websocket.create_connection(w, timeout=12)
ws0.send(json.dumps({'id': 2, 'method': 'Page.reload', 'params': {'ignoreCache': True}}))
time.sleep(4)
ws0.close()
eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_expand'); return 1 })()")
time.sleep(1.2)

tab_rects = eval_target(w, "[...document.querySelectorAll('.rail .note-tab')].map(b => ({ t: b.querySelector('.list-name')?.textContent.trim(), x: b.getBoundingClientRect().left + b.getBoundingClientRect().width / 2, y: b.getBoundingClientRect().top + b.getBoundingClientRect().height / 2 }))")
demo = next((r for r in tab_rects if r['t'] == '功能演示'), None)
assert demo, f'功能演示页签没找到: {tab_rects}'
d.click(demo['x'], demo['y'])
time.sleep(1.0)
print('编辑器出现:', eval_target(w, "!!document.querySelector('.note-doc .editor')"))

ok = {}

# 1) 自动保存修复：写入带标题的正文，落库核对
eval_target(w, """
(() => {
  const ed = document.querySelector('.note-doc .editor')
  ed.focus()
  document.execCommand('insertHTML', false, '<h1>第一章 计划</h1><p>这是引言段落，包含关键字预算。</p><h2>1.1 细节</h2><p>细节内容等着被折叠。</p>')
})()
""")
time.sleep(1.2)
content = db_content('功能演示') or ''
ok['autosave'] = '<h1>' in content and '预算' in content
print('1) 自动保存落库:', 'PASS' if ok['autosave'] else f'FAIL — {content[:80]}')

# 2) L-13 复选框：点工具栏插入，点勾选框完成，落库核对
r = eval_target(w, "(() => { const b = document.querySelector('.toolbar [title*=\"复选框列表\"]'); if (!b) return null; const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
d.click(r['x'], r['y'])
time.sleep(0.3)
r = eval_target(w, "(() => { const c = document.querySelector('.editor .ck-box'); if (!c) return null; const rc = c.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
d.click(r['x'], r['y'])
time.sleep(1.2)
checked = eval_target(w, "document.querySelector('.editor .checklist li')?.getAttribute('data-checked')")
content = db_content('功能演示') or ''
ok['checklist'] = checked == '1' and 'data-checked="1"' in content
print('2) L-13 复选框勾选+落库:', 'PASS' if ok['checklist'] else f'FAIL — checked={checked}')

# 3) L-09 折叠：悬停 h1 出箭头，点击后下面的段落隐藏，且落库内容不含 display:none
hr = eval_target(w, "(() => { const h = document.querySelector('.editor h1'); const rc = h.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
d.move(hr['x'], hr['y'])
time.sleep(0.3)
arrow = eval_target(w, "!!document.querySelector('.fold-arrow')")
ar = eval_target(w, "(() => { const a = document.querySelector('.fold-arrow'); if (!a) return null; const rc = a.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
if ar:
    d.move(ar['x'], ar['y'])  # 真实移动过去才有 mouseover/mouseleave，直接 teleport 的 press 不触发
    time.sleep(0.2)
    d.click(ar['x'], ar['y'])
time.sleep(1.2)
hidden = eval_target(w, "(() => { let h = document.querySelector('.editor h1').nextElementSibling; let anyHidden = false; while (h && !/^H[12]/.test(h.tagName)) { if (h.style.display === 'none') anyHidden = true; h = h.nextElementSibling } return anyHidden })()")
content = db_content('功能演示') or ''
ok['fold'] = bool(arrow) and bool(hidden) and 'display: none' not in content and 'display:none' not in content
print(f'3) L-09 折叠(箭头={arrow}, 段落隐藏={bool(hidden)}, 落库无折叠痕迹):', 'PASS' if ok['fold'] else 'FAIL')

# 4) L-10 大纲：打开面板有目录项，点击跳转有闪烁
r = eval_target(w, "(() => { const b = document.querySelector('.toolbar [title=\"大纲\"]'); const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
d.click(r['x'], r['y'])
time.sleep(0.3)
items = eval_target(w, "[...document.querySelectorAll('.outline .ol-item')].map(e => e.textContent.trim())")
d.click(eval_target(w, "(() => { const e = document.querySelector('.outline .ol-item'); const rc = e.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")['x'], eval_target(w, "(() => { const e = document.querySelector('.outline .ol-item'); const rc = e.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")['y'])
time.sleep(0.2)
flash = eval_target(w, "!!document.querySelector('.editor .ol-flash')")
ok['outline'] = items and len(items) >= 2 and flash
print(f'4) L-10 大纲(目录={items}, 跳转闪烁={flash}):', 'PASS' if ok['outline'] else 'FAIL')

# 5) L-20 查找：打开，搜"章"，计数出现，下一个会轮转
r = eval_target(w, "(() => { const b = document.querySelector('.toolbar [title*=\"查找\"]'); const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
d.click(r['x'], r['y'])
time.sleep(0.3)
eval_target(w, "(() => { const i = document.querySelector('.find-input'); i.value = '细节'; i.dispatchEvent(new Event('input', { bubbles: true })) })()")
time.sleep(0.3)
count1 = eval_target(w, "document.querySelector('.find-count')?.textContent.trim()")
eval_target(w, "document.querySelector('.find-bar [title*=\"下一个\"]').click()")
time.sleep(0.2)
count2 = eval_target(w, "document.querySelector('.find-count')?.textContent.trim()")
marks = eval_target(w, "!!document.querySelector('.editor mark')")
ok['find'] = count1 == '1/2' and count2 == '2/2' and not marks
print(f'5) L-20 查找(计数 {count1}→{count2}, 正文未被改动={not marks}):', 'PASS' if ok['find'] else 'FAIL')
eval_target(w, "document.querySelector('.find-bar [title*=\"关闭查找\"]').click()")

# 6) L-18 链接：选区 → 小窗 → https 地址 → 落库 <a>
eval_target(w, """
(() => {
  const p = [...document.querySelectorAll('.editor p')].find(x => x.textContent.includes('引言'))
  if (!p) return
  const sel = window.getSelection()
  const r = document.createRange()
  r.selectNodeContents(p)
  sel.removeAllRanges()
  sel.addRange(r)
})()
""")
r = eval_target(w, "(() => { const b = document.querySelector('.toolbar [title*=\"链接\"]'); const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
d.click(r['x'], r['y'])
time.sleep(0.3)
pop = eval_target(w, "!!document.querySelector('.link-pop')")
eval_target(w, "(() => { const i = document.querySelector('.link-input'); i.value = 'https://example.com'; i.dispatchEvent(new Event('input', { bubbles: true })) })()")
eval_target(w, "document.querySelector('.link-pop .lk-ok').click()")
time.sleep(1.2)
href = eval_target(w, "document.querySelector('.editor a')?.getAttribute('href')")
content = db_content('功能演示') or ''
ok['link'] = pop and href == 'https://example.com' and 'href="https://example.com"' in content
print(f'6) L-18 链接(小窗={pop}, href={href}, 落库={("href" in content)}):', 'PASS' if ok['link'] else 'FAIL')

# 7) L-14 Tab 缩进 + Esc 回工具栏（先展开折叠，保证段落可见）
eval_target(w, "document.querySelector('.outline .ol-head [title=\"全部展开\"]')?.click()")
eval_target(w, """
(() => {
  const p = [...document.querySelectorAll('.editor p')].find(x => x.style.display !== 'none') || [...document.querySelectorAll('.editor p')][0]
  const sel = window.getSelection()
  const r = document.createRange()
  r.setStart(p, 0)
  r.collapse(true)
  sel.removeAllRanges()
  sel.addRange(r)
  p.focus()
})()
""")
eval_target(w, "document.querySelector('.editor').dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true }))")
time.sleep(0.3)
indented = eval_target(w, "(() => { const ps = [...document.querySelectorAll('.editor p')].filter(x => x.style.display !== 'none'); const p = ps[0]; return p.tagName === 'BLOCKQUOTE' || (p.style.marginLeft || '') !== '' || p.closest('blockquote') !== null })()")
eval_target(w, "document.querySelector('.editor').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))")
time.sleep(0.2)
esc_focus = eval_target(w, "document.activeElement === document.querySelector('.toolbar')")
ok['keys'] = bool(indented) and bool(esc_focus)
print(f'7) L-14 Tab 缩进={bool(indented)}, Esc 回工具栏={bool(esc_focus)}:', 'PASS' if ok['keys'] else 'FAIL')

# 8) L-16 粘贴图片：合成 paste 事件带 PNG 文件 → 正文出现 base64 图并落库
eval_target(w, """
(async () => {
  const png = Uint8Array.from(atob('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=='), c => c.charCodeAt(0))
  const dt = new DataTransfer()
  dt.items.add(new File([png], 'dot.png', { type: 'image/png' }))
  const ev = new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true })
  document.querySelector('.editor').dispatchEvent(ev)
})()
""")
time.sleep(1.4)
img_ok = eval_target(w, "!!document.querySelector('.editor img')")
content = db_content('功能演示') or ''
ok['paste'] = bool(img_ok) and 'data:image/png;base64' in content
print(f'8) L-16 粘贴图片(编辑器有图={bool(img_ok)}, 落库含 base64={("data:image/png" in content)}):', 'PASS' if ok['paste'] else 'FAIL')

# 9) L-11 格式刷：加粗源文字 → 点刷 → 选目标文字 → mouseup → 目标变粗
eval_target(w, """
(() => {
  const ed = document.querySelector('.editor')
  ed.focus()
  const p = [...ed.querySelectorAll('p')].find(x => x.style.display !== 'none' && x.textContent.includes('细节'))
  if (!p) return 'no-target'
  const sel = window.getSelection()
  const r = document.createRange()
  r.selectNodeContents(p)
  sel.removeAllRanges()
  sel.addRange(r)
  document.execCommand('bold')
  return 'ok'
})()
""")
time.sleep(0.2)
r = eval_target(w, "(() => { const b = document.querySelector('.toolbar [title*=\"格式刷\"]'); const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
d.click(r['x'], r['y'])
time.sleep(0.2)
painting = eval_target(w, "document.body.classList.contains('fmt-painting')")
eval_target(w, """
(() => {
  const ed = document.querySelector('.editor')
  const ps = [...ed.querySelectorAll('p')].filter(x => x.style.display !== 'none')
  const p = ps.find(x => !x.querySelector('b, strong') && x.textContent.trim()) || ps[ps.length - 1]
  const sel = window.getSelection()
  const r = document.createRange()
  r.selectNodeContents(p)
  sel.removeAllRanges()
  sel.addRange(r)
})()
""")
eval_target(w, "document.querySelector('.editor').dispatchEvent(new MouseEvent('mouseup', { bubbles: true }))")
time.sleep(1.2)
target_bold = eval_target(w, "(() => { const ed = document.querySelector('.editor'); const ps = [...ed.querySelectorAll('p')]; return ps.some(p => p.querySelector('b, strong') && p.previousElementSibling === null ? false : p.querySelector('b, strong') && p !== ps[0]) })()")
still = eval_target(w, "document.body.classList.contains('fmt-painting')")
ok['paint'] = bool(painting) and bool(target_bold) and not still
print(f'9) L-11 格式刷(激活={painting}, 目标变粗={bool(target_bold)}, 单次用完自动结束={not still}):', 'PASS' if ok['paint'] else 'FAIL')

print('=== 结构批结果:', {k: ('PASS' if v else 'FAIL') for k, v in ok.items()})
