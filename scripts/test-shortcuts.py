"""S 组回归：快捷键页渲染、捕获组合键、Esc 取消、S-03 校验、恢复默认。用法: python -I scripts/test-shortcuts.py"""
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


time.sleep(4)
settings_ws = None
for p in targets():
    if eval_target(p['webSocketDebuggerUrl'], "!!document.querySelector('.side-item')") is True:
        settings_ws = p['webSocketDebuggerUrl']
        break
if not settings_ws:
    main = next(p for p in targets() if eval_target(p['webSocketDebuggerUrl'], "!!document.querySelector('.nav .tab')") is True)
    eval_target(main['webSocketDebuggerUrl'], f"(async () => {{ await {INV}('settings_window_toggle'); return 1 }})()")
    time.sleep(2.5)
    settings_ws = next(p['webSocketDebuggerUrl'] for p in targets() if eval_target(p['webSocketDebuggerUrl'], "!!document.querySelector('.side-item')") is True)

w = settings_ws
print('切快捷键分类:', eval_target(w, "[...document.querySelectorAll('.side-item')].find(b => b.textContent.includes('快捷键')).click() ?? 'clicked'"))
time.sleep(0.5)
print('行数:', eval_target(w, "(() => { return [...document.querySelectorAll('.row')].filter(r => r.querySelector('.key-chip')).length })()"))
print('当前组合键:', eval_target(w, "[...document.querySelectorAll('.key-chip')].map(b => b.textContent.trim()).join(' | ')"))

# 捕获：点第一个芯片进入监听，派发 Ctrl+Alt+K
eval_target(w, "document.querySelector('.key-chip').click()")
time.sleep(0.3)
print('捕获态:', eval_target(w, "document.querySelector('.key-chip').textContent.trim()"))
eval_target(w, "document.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, altKey: true, bubbles: true, cancelable: true }))")
time.sleep(0.8)
print('捕获后:', eval_target(w, "document.querySelector('.key-chip').textContent.trim()"))
print('设置读回:', eval_target(w, f"(async () => {{ const st = await {INV}('settings_get'); return JSON.stringify(st.shortcuts) }})()"))

# 不带修饰键的普通键应被忽略（S-03）
eval_target(w, "document.querySelector('.key-chip').click()")
time.sleep(0.3)
eval_target(w, "document.dispatchEvent(new KeyboardEvent('keydown', { key: 'g', bubbles: true, cancelable: true }))")
time.sleep(0.5)
print('纯字母被忽略(仍在捕获):', eval_target(w, "document.querySelector('.key-chip').textContent.trim()"))

# Esc 取消
eval_target(w, "document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))")
time.sleep(0.4)
print('Esc 后恢复显示:', eval_target(w, "document.querySelector('.key-chip').textContent.trim()"))

# 恢复默认
eval_target(w, "(() => { [...document.querySelectorAll('button')].find(b => b.textContent === '全部恢复默认').click(); return 1 })()")
time.sleep(1)
print('恢复后读回:', eval_target(w, f"(async () => {{ const st = await {INV}('settings_get'); return JSON.stringify(st.shortcuts) }})()"))

d = None
ws = websocket.create_connection(w, timeout=12)
ws.send(json.dumps({'id': 9, 'method': 'Page.captureScreenshot', 'params': {'format': 'png'}}))
while True:
    msg = json.loads(ws.recv())
    if msg.get('id') == 9:
        d = msg['result']['data']
        break
open('../shots-litedo/settings-shortcuts.png', 'wb').write(base64.b64decode(d))
eval_target(main_ws := None, "1") if False else None
print('done')
