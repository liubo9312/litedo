"""上半/下半落点规则验证 + 清单顺序恢复（3333|222）。
便签测到底（底线），清单测回原序。结束时便签留在 一|二|三 顺序。
用法: python -I scripts/test-rail-drag-halves.py
"""
import json
import sys
import time
import urllib.request

sys.path.insert(0, 'scripts')
import websocket

INV = 'window.__TAURI_INTERNALS__.invoke'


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

    def drag_to(self, sx, sy, tx, ty, hold=0.6):
        self._send('Input.dispatchMouseEvent', {'type': 'mousePressed', 'x': sx, 'y': sy, 'button': 'left', 'clickCount': 1})
        time.sleep(hold)
        probe = {}
        for i in range(1, 7):
            self._send('Input.dispatchMouseEvent', {'type': 'mouseMoved', 'x': sx + (tx - sx) * i / 6, 'y': sy + (ty - sy) * i / 6, 'button': 'left', 'buttons': 1})
            time.sleep(0.04)
        time.sleep(0.2)
        probe['line'] = self._send('Runtime.evaluate', {'expression': "!!document.querySelector('.rail .drop-line')", 'returnByValue': True})['result']['result'].get('value')
        probe['bottom'] = self._send('Runtime.evaluate', {'expression': "!!document.querySelector('.rail .drop-line.bottom')", 'returnByValue': True})['result']['result'].get('value')
        probe['ghost'] = self._send('Runtime.evaluate', {'expression': "document.querySelector('.rail .drag-ghost')?.style.transform || 'none'", 'returnByValue': True})['result']['result'].get('value')
        probe['shift'] = self._send('Runtime.evaluate', {'expression': "[...document.querySelectorAll('.rail .drag-ghost')].length === 1 ? 'ghost-only' : ([...document.querySelectorAll('.rail .tab')].filter(t => t.style.transform && !t.classList.contains('drag-ghost')).length + ' siblings shifted')", 'returnByValue': True})['result']['result'].get('value')
        self._send('Input.dispatchMouseEvent', {'type': 'mouseReleased', 'x': tx, 'y': ty, 'button': 'left', 'clickCount': 1})
        time.sleep(1.0)
        return probe


time.sleep(2)
main = next(p for p in targets() if eval_target(p['webSocketDebuggerUrl'], "window.__LITEDO_WINDOW ?? 'none'") == 'main')
w = main['webSocketDebuggerUrl']

# 同步后的新代码需要重载页面
ws0 = websocket.create_connection(w, timeout=12)
ws0.send(json.dumps({'id': 2, 'method': 'Page.reload', 'params': {'ignoreCache': True}}))
time.sleep(4)
ws0.close()
eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_expand'); return 1 })()")
time.sleep(1.2)

g = Gesture(w)


def rects_of(sel):
    return eval_target(w, f"[...document.querySelectorAll('{sel}')].map(b => {{ const r = b.getBoundingClientRect(); return {{ x: r.left + r.width / 2, y: r.top + r.height / 2, h: r.height }} }})")


def names(sel):
    return eval_target(w, f"[...document.querySelectorAll('{sel} .list-name')].map(e => e.textContent.trim())")


# ============ 便签：验证下半部 = 到末尾 ============
print('== 便签：一(1) 拖到 三 的下半部 → 应到末尾 ==')
print('前:', names('.rail .note-tab'))
nr = rects_of('.rail .note-tab')
p = g.drag_to(nr[1]['x'], nr[1]['y'], nr[2]['x'], nr[2]['y'] + nr[2]['h'] * 0.3)
after = names('.rail .note-tab')
print('后:', after, '（期望 二|三|一）底线渲染:', p['bottom'], '浮起跟随:', p['ghost'], '让位:', p['shift'])
ok_end = after == ['拖动测试二', '拖动测试三', '拖动测试一']

print('== 便签：一(2) 拖回 二 的上半部 → 回到顶部 ==')
nr = rects_of('.rail .note-tab')
p = g.drag_to(nr[2]['x'], nr[2]['y'], nr[0]['x'], nr[0]['y'] - nr[0]['h'] * 0.3)
after = names('.rail .note-tab')
print('后:', after, '（期望 一|二|三）')
ok_top = after == ['拖动测试一', '拖动测试二', '拖动测试三']

# ============ 清单：恢复 3333|222 ============
print('== 清单：恢复原顺序 3333|222 ==')
cur = names('.rail .pinned')
print('当前:', cur)
if cur != ['3333', '222']:
    lr = rects_of('.rail .pinned')
    idx = cur.index('3333')
    if idx > 0:
        # 3333 不在最上：拖到当前第一名的上半部
        p = g.drag_to(lr[idx]['x'], lr[idx]['y'], lr[0]['x'], lr[0]['y'] - lr[0]['h'] * 0.3)
    else:
        # 3333 在最上但顺序仍不对：把第二名拖到它下半部
        p = g.drag_to(lr[1]['x'], lr[1]['y'], lr[0]['x'], lr[0]['y'] + lr[0]['h'] * 0.3)
    cur = names('.rail .pinned')
print('恢复后:', cur, '（期望 3333|222）')
ok_list = cur == ['3333', '222']

# 数据库侧核对
lists = eval_target(w, f"(async () => {{ return await {INV}('lists_list') }})()")
print('后端清单顺序:', [(l.get('name'), l.get('pinned')) for l in lists])

print('=== 结果: 便签到末尾', 'PASS' if ok_end else 'FAIL', '/ 便签回顶部', 'PASS' if ok_top else 'FAIL', '/ 清单恢复', 'PASS' if ok_list else 'FAIL')
print('done — 测试便签保留，可直接手动长按试拖')
