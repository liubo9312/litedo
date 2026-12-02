"""便签页签长按拖动排序——终版验证：干净状态 + 页面重载 + 每步数据库核对。
用法: python -I scripts/test-note-drag-final.py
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


def db_titles():
    db = sqlite3.connect(DB, timeout=3)
    rows = db.execute("select title, pin_order, deleted_at is null from notes").fetchall()
    db.close()
    return rows


time.sleep(2)
main = next(p for p in targets() if eval_target(p['webSocketDebuggerUrl'], "window.__LITEDO_WINDOW ?? 'none'") == 'main')
w = main['webSocketDebuggerUrl']

# 0) 清空 + 建三条
eval_target(w, f"(async () => {{ const l = await {INV}('notes_list'); for (const n of l) await {INV}('notes_purge', {{ id: n.id }}); return 1 }})()")
eval_target(w, f"(async () => {{ await {INV}('notes_create', {{ kind: 'doc', title: '甲' }}); await {INV}('notes_create', {{ kind: 'doc', title: '乙' }}); await {INV}('notes_create', {{ kind: 'doc', title: '丙' }}); return 1 }})()")
time.sleep(0.4)
print('建后数据库:', db_titles())

# 1) 重载页面让 store 全新加载
ws0 = websocket.create_connection(w, timeout=12)
ws0.send(json.dumps({'id': 2, 'method': 'Page.reload', 'params': {'ignoreCache': True}}))
time.sleep(4)
ws0.close()

eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_expand'); return 1 })()")
time.sleep(1.2)
before = eval_target(w, "[...document.querySelectorAll('.rail .note-tab .list-name')].map(e => e.textContent.trim()).join(' | ')")
print('排序前(页面):', before)
rects = eval_target(w, "[...document.querySelectorAll('.rail .note-tab')].map(b => { const r = b.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 } })")
assert rects and len(rects) >= 3, f'页签不足: {rects}'

sx, sy = rects[0]['x'], rects[0]['y']
tx, ty = rects[2]['x'], rects[2]['y']

inp_ws = websocket.create_connection(w, timeout=15)
mid = [100]


def send(method, params):
    mid[0] += 1
    inp_ws.send(json.dumps({'id': mid[0], 'method': method, 'params': params}))
    inp_ws.settimeout(12)
    while True:
        m = json.loads(inp_ws.recv())
        if m.get('id') == mid[0]:
            return m


def shot(path):
    msg = send('Page.captureScreenshot', {'format': 'png'})
    with open(path, 'wb') as f:
        f.write(base64.b64decode(msg['result']['data']))


# 2) 按下第一个页签，长按 600ms（>400ms 阈值）
send('Input.dispatchMouseEvent', {'type': 'mousePressed', 'x': sx, 'y': sy, 'button': 'left', 'clickCount': 1})
time.sleep(0.6)
print('长按后: 落位线=', eval_target(w, "!!document.querySelector('.rail .drop-line')"), ' body=', eval_target(w, "document.body.className"))
shot('../shots-litedo/note-drag-final-1-held.png')

# 3) 分步拖到第三个页签
for i in range(1, 7):
    send('Input.dispatchMouseEvent', {'type': 'mouseMoved', 'x': sx + (tx - sx) * i / 6, 'y': sy + (ty - sy) * i / 6, 'button': 'left', 'buttons': 1})
    time.sleep(0.04)
time.sleep(0.25)
print('拖动中: 落位线=', eval_target(w, "!!document.querySelector('.rail .drop-line')"), ' body=', eval_target(w, "document.body.className"))
shot('../shots-litedo/note-drag-final-2-mid.png')

# 4) 松手
send('Input.dispatchMouseEvent', {'type': 'mouseReleased', 'x': tx, 'y': ty, 'button': 'left', 'clickCount': 1})
time.sleep(1.2)

after = eval_target(w, "[...document.querySelectorAll('.rail .note-tab .list-name')].map(e => e.textContent.trim()).join(' | ')")
print('排序后(页面):', after)
print('排序后(数据库):', db_titles())
names = [s.strip() for s in after.split('|')]
print('结果:', 'PASS' if names == ['乙', '甲', '丙'] else 'FAIL')
print('编辑器误开:', eval_target(w, "document.querySelector('.note-document') ? '开了(BAD)' : '没开(OK)'"))

# 5) 清理 + 收起
eval_target(w, f"(async () => {{ const l = await {INV}('notes_list'); for (const n of l) await {INV}('notes_purge', {{ id: n.id }}); return 1 }})()")
time.sleep(0.4)
print('清理后数据库:', db_titles())
eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_collapse', { stripWidth: 56 }); return 1 })()")
print('done')
