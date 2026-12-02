"""便签库定点验证：侧边开关落库 + 批量删除确认（清场到空，断言过滤 deleted_at）。
结束时保留一张带图「功能演示」便签。
用法: python -X utf8 -I scripts/test-note-library-quick.py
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
    ws = websocket.create_connection(ws_url, timeout=25)
    ws.send(json.dumps({'id': 1, 'method': 'Runtime.evaluate', 'params': {'expression': expr, 'returnByValue': True, 'awaitPromise': True}}))
    ws.settimeout(20)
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


def db_alive(title):
    db = sqlite3.connect(DB, timeout=3)
    rows = db.execute("select show_side, archived from notes where title = ? and deleted_at is null", (title,)).fetchall()
    db.close()
    return rows


time.sleep(3)
main = next(p for p in targets() if eval_target(p['webSocketDebuggerUrl'], "window.__LITEDO_WINDOW ?? 'none'") == 'main')
w = main['webSocketDebuggerUrl']
d = Driver(w)

eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_expand'); return 1 })()")
time.sleep(1.0)

# 清场：循环清到空（含分组）
clean = eval_target(w, """(async () => {
  const inv = window.__TAURI_INTERNALS__.invoke
  for (let i = 0; i < 5; i++) {
    const l = await inv('notes_list')
    if (!l.length) break
    for (const n of l) await inv('notes_purge', { id: n.id })
  }
  for (let i = 0; i < 5; i++) {
    const g = await inv('note_groups_list')
    if (!g.length) break
    for (const x of g) await inv('note_group_delete', { id: x.id })
  }
  return (await inv('notes_list')).length
})()""")
print('清场后便签数:', clean)

# 重建带图演示便签（落在页签栏）
eval_target(w, """(async () => {
  const inv = window.__TAURI_INTERNALS__.invoke
  const png = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=='
  const n = await inv('notes_create', { kind: 'doc', title: '功能演示' })
  await inv('notes_update', { id: n.id, patch: { content: '<p>带图演示。</p><img src="' + png + '">' } })
  return 1
})()""")
time.sleep(0.4)

ws0 = websocket.create_connection(w, timeout=12)
ws0.send(json.dumps({'id': 2, 'method': 'Page.reload', 'params': {'ignoreCache': True}}))
time.sleep(4)
ws0.close()
eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_expand'); return 1 })()")
time.sleep(1.0)

# 进便签库
r = eval_target(w, "(() => { const b = document.querySelector('.rail .library'); const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
d.click(r['x'], r['y'])
time.sleep(0.8)

ok = {}

# A) 新建便签（走弹窗）→ 侧边开关 → 落库核对
r = eval_target(w, "(() => { const b = [...document.querySelectorAll('.library .pill')].find(x => x.textContent.includes('新建便签')); const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
d.click(r['x'], r['y'])
time.sleep(0.4)
eval_target(w, "(() => { const i = document.querySelector('.dialog .d-input'); i.value = '开关测试'; i.dispatchEvent(new Event('input', { bubbles: true })) })()")
eval_target(w, "[...document.querySelectorAll('.dialog .d-btn')].find(b => b.textContent.includes('创建并打开'))?.click()")
time.sleep(1.0)
eval_target(w, "document.querySelector('.head-close')?.click()")
time.sleep(0.5)
eval_target(w, "document.querySelector('.rail .library')?.click()")
time.sleep(0.8)
before = db_alive('开关测试')
r = eval_target(w, "(() => { const c = [...document.querySelectorAll('.library .card')].find(x => x.querySelector('.card-title')?.textContent.includes('开关测试')); const s = c.querySelector('.card-switch'); const rc = s.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
d.click(r['x'], r['y'])
time.sleep(1.0)
after = db_alive('开关测试')
ok['side'] = before and after and before[0][0] == 1 and after[0][0] == 0
print(f"A) 侧边开关落库({before} → {after}): {'PASS' if ok['side'] else 'FAIL'}")

# B) 勾选该卡片 → 更多→删除 → 确认 → 后端没了
eval_target(w, "(() => { const c = [...document.querySelectorAll('.library .card')].find(x => x.querySelector('.card-title')?.textContent.includes('开关测试')); c.querySelector('.card-check')?.click() })()")
time.sleep(0.2)
eval_target(w, "document.querySelector('.library .pill.more')?.click()")
time.sleep(0.3)
eval_target(w, "[...document.querySelectorAll('.library .menu .mi')].find(b => b.textContent.includes('删除'))?.click()")
time.sleep(0.5)
cb = eval_target(w, "(() => { const b = [...document.querySelectorAll('.dialog .dialog-btn')].find(x => x.textContent.includes('删除')); if (!b) return null; const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
if cb:
    d.click(cb['x'], cb['y'])
time.sleep(1.0)
left = db_alive('开关测试')
ok['delete'] = not left
print(f"B) 批量删除(存活行 {left}): {'PASS' if ok['delete'] else 'FAIL'}")

# C) 图片缩放落库：打开功能演示，点图 → − → 90% 落库
eval_target(w, "document.querySelector('.rail .library')?.click()")
time.sleep(0.3)
eval_target(w, "document.querySelector('.rail .note-tab .list-name')?.click()")
time.sleep(0.8)
ir = eval_target(w, "(() => { const i = document.querySelector('.editor img'); if (!i) return null; const rc = i.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
d.click(ir['x'], ir['y'])
time.sleep(0.4)
r = eval_target(w, "(() => { const b = document.querySelector('.img-pop .ip-btn'); const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width / 2, y: rc.top + rc.height / 2 } })()")
d.click(r['x'], r['y'])
time.sleep(1.3)
db = sqlite3.connect(DB, timeout=3)
content = db.execute("select content from notes where title = '功能演示' and deleted_at is null").fetchone()[0]
db.close()
ok['img'] = 'width: 90%' in content
print(f"C) 图片缩放落库(width 90%={('width: 90%' in content)}): {'PASS' if ok['img'] else 'FAIL'}")

print('=== 定点验证:', {k: ('PASS' if v else 'FAIL') for k, v in ok.items()})
