"""面板透明度可读性回归：深浅切换 + 字色固定。用法: python -I scripts/test-opacity-ink.py"""
import base64
import json
import sys
import time
import urllib.request

sys.path.insert(0, 'scripts')
import websocket

INV = 'window.__TAURI_INTERNALS__.invoke'


def eval_target(ws_url, expr):
    ws = websocket.create_connection(ws_url, timeout=15)
    ws.send(json.dumps({'id': 1, 'method': 'Runtime.evaluate', 'params': {'expression': expr, 'returnByValue': True, 'awaitPromise': True}}))
    while True:
        msg = json.loads(ws.recv())
        if msg.get('id') == 1:
            ws.close()
            return msg['result'].get('result', {}).get('value')


def targets():
    return [p for p in json.load(urllib.request.urlopen('http://127.0.0.1:9222/json')) if p.get('type') == 'page']


def shot(ws_url, path):
    ws = websocket.create_connection(ws_url, timeout=12)
    ws.send(json.dumps({'id': 9, 'method': 'Page.captureScreenshot', 'params': {'format': 'png'}}))
    while True:
        msg = json.loads(ws.recv())
        if msg.get('id') == 9:
            ws.close()
            open(path, 'wb').write(base64.b64decode(msg['result']['data']))
            return


time.sleep(4)
main = next(p for p in targets() if eval_target(p['webSocketDebuggerUrl'], "!!document.querySelector('.nav .tab')") is True)
w = main['webSocketDebuggerUrl']
eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_expand'); return 1 })()")
time.sleep(1.2)

title_color = "(() => { const t = document.querySelector('.list .item .row .title'); return getComputedStyle(t).color })()"

# 1. 100% → 深色字（用户定案：任何透明度都用皮肤墨色）
eval_target(w, f"(async () => {{ await {INV}('settings_patch', {{ changes: {{ opacity: 1 }} }}); return 1 }})()")
time.sleep(1)
print('100% 标题色(应深):', eval_target(w, title_color))

# 2. 10% → 深色字
eval_target(w, f"(async () => {{ await {INV}('settings_patch', {{ changes: {{ opacity: 0.1 }} }}); return 1 }})()")
time.sleep(1)
print('10% 标题色(应深):', eval_target(w, title_color))
shot(w, '../shots-litedo/panel-fade-10.png')

# 3. 固定字色（绿色）→ 任何透明度都用它
eval_target(w, f"(async () => {{ await {INV}('settings_patch', {{ changes: {{ fontColor: '#a8e6cf' }} }}); return 1 }})()")
time.sleep(1)
print('固定绿色 + 10% 标题色:', eval_target(w, title_color))
shot(w, '../shots-litedo/panel-fixedcolor-10.png')

# 4. 清掉固定字色
eval_target(w, f"(async () => {{ await {INV}('settings_patch', {{ changes: {{ fontColor: null }} }}); return 1 }})()")
time.sleep(1)

# 5. 恢复用户常用状态：透明度 10%（用户刚才设的）
print('面板收回:', eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_collapse', { stripWidth: 56 }); return 1 })()"))
print('done')
