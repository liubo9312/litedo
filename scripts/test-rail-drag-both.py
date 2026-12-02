"""页签长按拖动排序组合验证：便签页签 + 清单页签（拖动后还原）。
结束时留 3 条测试便签（拖动测试一/二/三）供手动验证，面板保持展开。
用法: python -I scripts/test-rail-drag-both.py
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


class Gesture:
    """CDP Input 域长按拖动。"""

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

    def drag(self, sx, sy, tx, ty, hold=0.6):
        self._send('Input.dispatchMouseEvent', {'type': 'mousePressed', 'x': sx, 'y': sy, 'button': 'left', 'clickCount': 1})
        time.sleep(hold)
        line_during = None
        for i in range(1, 7):
            self._send('Input.dispatchMouseEvent', {'type': 'mouseMoved', 'x': sx + (tx - sx) * i / 6, 'y': sy + (ty - sy) * i / 6, 'button': 'left', 'buttons': 1})
            time.sleep(0.04)
        time.sleep(0.2)
        line_during = self._send('Runtime.evaluate', {'expression': "!!document.querySelector('.rail .drop-line')", 'returnByValue': True})['result']['result'].get('value')
        self._send('Input.dispatchMouseEvent', {'type': 'mouseReleased', 'x': tx, 'y': ty, 'button': 'left', 'clickCount': 1})
        time.sleep(1.0)
        return line_during


time.sleep(2)
main = next(p for p in targets() if eval_target(p['webSocketDebuggerUrl'], "window.__LITEDO_WINDOW ?? 'none'") == 'main')
w = main['webSocketDebuggerUrl']

# 0) 清空旧便签 + 建 3 条测试便签
eval_target(w, f"(async () => {{ const l = await {INV}('notes_list'); for (const n of l) await {INV}('notes_purge', {{ id: n.id }}); return 1 }})()")
eval_target(w, f"(async () => {{ await {INV}('notes_create', {{ kind: 'doc', title: '拖动测试一' }}); await {INV}('notes_create', {{ kind: 'doc', title: '拖动测试二' }}); await {INV}('notes_create', {{ kind: 'doc', title: '拖动测试三' }}); return 1 }})()")
time.sleep(0.4)

# 1) 重载页面让 store 全新加载
ws0 = websocket.create_connection(w, timeout=12)
ws0.send(json.dumps({'id': 2, 'method': 'Page.reload', 'params': {'ignoreCache': True}}))
time.sleep(4)
ws0.close()

eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_expand'); return 1 })()")
time.sleep(1.2)

g = Gesture(w)


def rects_of(sel):
    return eval_target(w, f"[...document.querySelectorAll('{sel}')].map(b => {{ const r = b.getBoundingClientRect(); return {{ x: r.left + r.width / 2, y: r.top + r.height / 2 }} }})")


# 2) 便签页签：把"一"拖到"三"前面
before = eval_target(w, "[...document.querySelectorAll('.rail .note-tab .list-name')].map(e => e.textContent.trim()).join(' | ')")
print('便签排序前:', before)
nr = rects_of('.rail .note-tab')
line1 = None
if nr and len(nr) >= 3:
    line1 = g.drag(nr[0]['x'], nr[0]['y'], nr[2]['x'], nr[2]['y'])
after = eval_target(w, "[...document.querySelectorAll('.rail .note-tab .list-name')].map(e => e.textContent.trim()).join(' | ')")
print('便签排序后:', after, '（期望 二 | 一 | 三） 拖动中落位线:', line1)
db = sqlite3.connect(DB, timeout=3)
print('便签 pin_order:', db.execute("select title, pin_order from notes order by pin_order").fetchall())
db.close()
ok_note = [s.strip() for s in after.split('|')] == ['拖动测试二', '拖动测试一', '拖动测试三']

# 3) 清单页签：拖动交换后还原（不动用户真实数据）
lbefore = eval_target(w, "[...document.querySelectorAll('.rail .pinned .list-name')].map(e => e.textContent.trim()).join(' | ')")
print('清单排序前:', lbefore)
ok_list = 'skipped'
lr = rects_of('.rail .pinned')
if lr and len(lr) >= 2:
    g.drag(lr[0]['x'], lr[0]['y'], lr[1]['x'], lr[1]['y'])
    lmid = eval_target(w, "[...document.querySelectorAll('.rail .pinned .list-name')].map(e => e.textContent.trim()).join(' | ')")
    print('清单交换后:', lmid)
    lr2 = rects_of('.rail .pinned')
    g.drag(lr2[1]['x'], lr2[1]['y'], lr2[0]['x'], lr2[0]['y'])
    lafter = eval_target(w, "[...document.querySelectorAll('.rail .pinned .list-name')].map(e => e.textContent.trim()).join(' | ')")
    print('清单还原后:', lafter, '（应与排序前一致）')
    ok_list = 'PASS' if lafter == lbefore else 'FAIL'

# 4) 留下测试便签，面板保持展开，供手动验证
print('=== 结果: 便签', 'PASS' if ok_note else 'FAIL', '/ 清单', ok_list)
print('当前便签页签:', eval_target(w, "[...document.querySelectorAll('.rail .note-tab .list-name')].map(e => e.textContent.trim()).join(' | ')"))
print('done — 测试便签已保留，可直接手动长按试拖')
