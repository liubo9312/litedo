"""便签库（N 组面板内视图）+ 图片缩放验证。
用法: python -I scripts/test-note-library.py
"""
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


def dbv(sql, args=()):
    db = sqlite3.connect(DB, timeout=3)
    rows = db.execute(sql, args).fetchall()
    db.close()
    return rows


time.sleep(3)
main = next(p for p in targets() if eval_target(p['webSocketDebuggerUrl'], "window.__LITEDO_WINDOW ?? 'none'") == 'main')
w = main['webSocketDebuggerUrl']
d = Driver(w)

eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_expand'); return 1 })()")
time.sleep(1.2)

print('迁移版本(应11):', dbv('pragma user_version')[0][0])

# 清场：删掉全部便签和分组（测试残留），重建带图演示便签
eval_target(w, """(async () => {
  const inv = window.__TAURI_INTERNALS__.invoke
  for (const n of await inv('notes_list')) await inv('notes_purge', { id: n.id })
  for (const g of await inv('note_groups_list')) await inv('note_group_delete', { id: g.id })
  const png = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=='
  const n = await inv('notes_create', { kind: 'doc', title: '功能演示' })
  await inv('notes_update', { id: n.id, patch: { content: '<p>带图演示。</p><img src="' + png + '">' } })
  return 1
})()""")
time.sleep(0.5)

# 0) 点页签栏的「便签库」进入面板内视图
r = eval_target(w, "(() => { const b = document.querySelector('.rail .library'); if (!b) return null; const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
d.click(r['x'], r['y'])
time.sleep(0.8)
ok = {}
ok['open'] = eval_target(w, "!!document.querySelector('.library')")
print(f"1) 点便签库进面板视图: {'PASS' if ok['open'] else 'FAIL'}")

# 1) 新建分组弹窗
r = eval_target(w, "(() => { const b = [...document.querySelectorAll('.library .pill')].find(x => x.textContent.includes('新建分组')); const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
d.click(r['x'], r['y'])
time.sleep(0.4)
eval_target(w, "(() => { const i = document.querySelector('.dialog .d-input'); i.value = '测试分组'; i.dispatchEvent(new Event('input', { bubbles: true })) })()")
eval_target(w, "[...document.querySelectorAll('.dialog .d-btn')].find(b => b.textContent.includes('确认添加'))?.click()")
time.sleep(0.6)
ok['group'] = eval_target(w, "[...document.querySelectorAll('.group-row .gname')].some(e => e.textContent.trim().endsWith('测试分组'))")
print(f"2) 新建分组出现: {'PASS' if ok['group'] else 'FAIL'}")

# 2) 新建便签弹窗 → 创建并打开
r = eval_target(w, "(() => { const b = [...document.querySelectorAll('.library .pill')].find(x => x.textContent.includes('新建便签')); const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
d.click(r['x'], r['y'])
time.sleep(0.4)
eval_target(w, "(() => { const i = document.querySelector('.dialog .d-input'); i.value = '库测试'; i.dispatchEvent(new Event('input', { bubbles: true })) })()")
eval_target(w, "[...document.querySelectorAll('.dialog .d-btn')].find(b => b.textContent.includes('创建并打开'))?.click()")
time.sleep(1.0)
ok['create'] = eval_target(w, "!!document.querySelector('.note-doc .editor')")
print(f"3) 创建便签并自动打开编辑器: {'PASS' if ok['create'] else 'FAIL'}")

# 关编辑器回列表
eval_target(w, "document.querySelector('.head-close')?.click()")
time.sleep(0.5)
eval_target(w, "document.querySelector('.rail .library')?.click()")
time.sleep(0.6)
ok['back'] = eval_target(w, "(() => { const c = [...document.querySelectorAll('.card .card-title')].some(e => e.textContent.includes('库测试')); return c })()")
print(f"4) 卡片出现在未分组: {'PASS' if ok['back'] else 'FAIL'}")

# 3) 卡片侧边开关：关掉 → 页签消失 + 落库
tab_before = eval_target(w, "document.querySelectorAll('.rail .note-tab').length")
tgt = eval_target(w, "(() => { const c = [...document.querySelectorAll('.library .card')].find(x => x.querySelector('.card-title')?.textContent.includes('库测试')); if (!c) return null; const s = c.querySelector('.card-switch'); const rc = s.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2, title: c.querySelector('.card-title').textContent.trim() } })()")
print('  目标卡片:', tgt and tgt['title'])
d.click(tgt['x'], tgt['y'])
time.sleep(0.8)
tab_after = eval_target(w, "document.querySelectorAll('.rail .note-tab').length")
side_db = dbv("select show_side from notes where title = '库测试'")[0][0]
ok['side'] = tab_after == tab_before - 1 and side_db == 0
print(f"5) 卡片开关收起侧边(页签 {tab_before}→{tab_after}, 库测试落库 {side_db}): {'PASS' if ok['side'] else 'FAIL'}")
d.click(tgt['x'], tgt['y'])
time.sleep(0.6)

# 4) 搜索
eval_target(w, "(() => { const i = document.querySelector('.library .search'); i.value = '库测试'; i.dispatchEvent(new Event('input', { bubbles: true })) })()")
time.sleep(0.4)
vis = eval_target(w, "[...document.querySelectorAll('.card .card-title')].map(e => e.textContent.trim()).length")
ok['search'] = vis == 1
print(f"6) 搜索过滤(剩 {vis} 张): {'PASS' if ok['search'] else 'FAIL'}")
eval_target(w, "(() => { const i = document.querySelector('.library .search'); i.value = ''; i.dispatchEvent(new Event('input', { bubbles: true })) })()")

# 5b) 图片缩放：打开功能演示便签，点图片出工具条，− 到 90%，落库
ws0 = websocket.create_connection(w, timeout=12)
ws0.send(json.dumps({'id': 2, 'method': 'Page.reload', 'params': {'ignoreCache': True}}))
time.sleep(4)
ws0.close()
eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_expand'); return 1 })()")
time.sleep(1.0)
tab = eval_target(w, "(() => { const t = [...document.querySelectorAll('.rail .note-tab')].find(x => x.textContent.includes('功能演示')); if (!t) return null; const rc = t.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
assert tab, '功能演示页签没找到'
d.click(tab['x'], tab['y'])
time.sleep(0.8)
ir = eval_target(w, "(() => { const i = document.querySelector('.editor img'); if (!i) return null; const rc = i.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
d.click(ir['x'], ir['y'])
time.sleep(0.4)
pop = eval_target(w, "!!document.querySelector('.img-pop')")
pct0 = eval_target(w, "document.querySelector('.ip-pct')?.textContent.trim()")
r = eval_target(w, "(() => { const b = document.querySelector('.img-pop .ip-btn'); const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
d.click(r['x'], r['y'])
time.sleep(0.3)
pct1 = eval_target(w, "document.querySelector('.ip-pct')?.textContent.trim()")
time.sleep(1.2)
width_db = dbv("select content from notes where title = '功能演示'")[0][0]
ok['img'] = pop and pct0 == '100%' and pct1 == '90%' and 'width: 90%' in width_db
print(f"9) 图片缩放(工具条={pop}, {pct0}→{pct1}, 落库含 width 90%={('width: 90%' in width_db)}): {'PASS' if ok['img'] else 'FAIL'}")

print('=== 便签库批结果:', {k: ('PASS' if v else 'FAIL') for k, v in ok.items()})

# 6) 批量删除：只勾「库测试」，更多菜单→删除→确认（真实点击）
eval_target(w, "(() => { const c = [...document.querySelectorAll('.library .card')].find(x => x.querySelector('.card-title')?.textContent.includes('库测试')); c.querySelector('.card-check')?.click() })()")
time.sleep(0.2)
eval_target(w, "document.querySelector('.library .pill.more')?.click()")
time.sleep(0.3)
eval_target(w, "[...document.querySelectorAll('.library .menu .mi')].find(b => b.textContent.includes('删除'))?.click()")
time.sleep(0.5)
confirm_btn = eval_target(w, "(() => { const b = [...document.querySelectorAll('.dialog .dialog-btn')].find(x => x.textContent.includes('删除')); if (!b) return null; const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
if confirm_btn:
    d.click(confirm_btn['x'], confirm_btn['y'])
time.sleep(0.8)
gone = eval_target(w, "[...document.querySelectorAll('.library .card .card-title')].some(e => e.textContent.includes('库测试'))")
still_backend = eval_target(w, "(async () => (await window.__TAURI_INTERNALS__.invoke('notes_list')).some(n => n.title === '库测试'))()")
demo_alive = eval_target(w, "(async () => (await window.__TAURI_INTERNALS__.invoke('notes_list')).some(n => n.title === '功能演示'))()")
ok['delete'] = not gone and not still_backend and demo_alive
print(f"6) 批量删除(库测试 DOM={gone}, 后端={still_backend}, 演示便签保留={demo_alive}): {'PASS' if ok['delete'] else 'FAIL'}")

print('=== 便签库批结果:', {k: ('PASS' if v else 'FAIL') for k, v in ok.items()})
