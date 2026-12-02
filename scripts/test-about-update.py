"""R-10 回归：关于页版本/检查更新/自动提醒/上次检查时间。用法: python -I scripts/test-about-update.py"""
import base64
import json
import sys
import time
import urllib.request

sys.path.insert(0, 'scripts')
import websocket


def eval_target(ws_url, expr):
    ws = websocket.create_connection(ws_url, timeout=12)
    ws.send(json.dumps({'id': 1, 'method': 'Runtime.evaluate', 'params': {'expression': expr, 'returnByValue': True, 'awaitPromise': True}}))
    while True:
        msg = json.loads(ws.recv())
        if msg.get('id') == 1:
            ws.close()
            return msg['result'].get('result', {}).get('value')


def targets():
    return [p for p in json.load(urllib.request.urlopen('http://127.0.0.1:9222/json')) if p.get('type') == 'page']


# 找主面板
main = None
for p in targets():
    if eval_target(p['webSocketDebuggerUrl'], "!!document.querySelector('.nav .tab')") is True:
        main = p
        break
if main is None:
    sys.exit('主面板没找到')

# 开设置窗口
eval_target(main['webSocketDebuggerUrl'], "(async () => { await window.__TAURI_INTERNALS__.invoke('settings_window_toggle'); return 1 })()")
time.sleep(2.5)
settings = None
for p in targets():
    if eval_target(p['webSocketDebuggerUrl'], "!!document.querySelector('.side-item')") is True:
        settings = p
        break
if settings is None:
    sys.exit('设置窗口没开')

w = settings['webSocketDebuggerUrl']
m = main['webSocketDebuggerUrl']

# 切到关于
print('点关于:', eval_target(w, "[...document.querySelectorAll('.side-item')].find(b => b.textContent.includes('关于')).click() ?? 'clicked'"))
time.sleep(0.5)
print('当前版本:', eval_target(w, "[...document.querySelectorAll('.row')].find(r => r.textContent.includes('当前版本'))?.textContent.replace('当前版本', '').trim()"))
print('自动提醒初始:', eval_target(w, "(() => { const r = [...document.querySelectorAll('.row')].find(r => r.textContent.includes('自动提醒新版本')); return r.querySelector('.switch').classList.contains('on') })()"))
print('上次检查初始:', eval_target(w, "[...document.querySelectorAll('.row')].find(r => r.textContent.includes('上次检查时间'))?.textContent.replace('上次检查时间', '').trim()"))

# 点检查更新
print('点检查:', eval_target(w, "[...document.querySelectorAll('button')].find(b => b.textContent.includes('检查更新')).click() ?? 'clicked'"))
time.sleep(1)
print('按钮结果:', eval_target(w, "[...document.querySelectorAll('button')].find(b => ['已是最新版本', '检查更新', '正在检查…'].some(t => b.textContent === t))?.textContent"))
print('上次检查(后):', eval_target(w, "[...document.querySelectorAll('.row')].find(r => r.textContent.includes('上次检查时间'))?.textContent.replace('上次检查时间', '').trim()"))

# 打开自动提醒
eval_target(w, "(() => { const r = [...document.querySelectorAll('.row')].find(r => r.textContent.includes('自动提醒新版本')); r.querySelector('.switch').click(); return 1 })()")
time.sleep(0.8)
print('自动提醒(后):', eval_target(w, "(() => { const r = [...document.querySelectorAll('.row')].find(r => r.textContent.includes('自动提醒新版本')); return r.querySelector('.switch').classList.contains('on') })()"))
# 设置值读回
print('设置读回:', eval_target(m, "(async () => { const st = await window.__TAURI_INTERNALS__.invoke('settings_get'); return 'autoRemind=' + st.updateAutoRemind + ' lastCheck=' + (st.updateLastCheck || 'null').slice(0, 16) })()"))

# 截图 + 清理（关掉自动提醒、收主面板、隐藏设置窗口）
eval_target(settings['webSocketDebuggerUrl'], "(() => { const r = [...document.querySelectorAll('.row')].find(r => r.textContent.includes('自动提醒新版本')); r.querySelector('.switch').click(); return 1 })()")
shot = eval_target(w, "(() => { window.scrollTo(0, 0); return 1 })()")
d = None
ws = websocket.create_connection(w, timeout=12)
ws.send(json.dumps({'id': 9, 'method': 'Page.captureScreenshot', 'params': {'format': 'png'}}))
while True:
    msg = json.loads(ws.recv())
    if msg.get('id') == 9:
        d = msg['result']['data']
        break
open('../shots-litedo/about-update.png', 'wb').write(base64.b64decode(d))
eval_target(m, "(async () => { await window.__TAURI_INTERNALS__.invoke('settings_window_hide'); return 1 })()")
eval_target(m, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_collapse', { stripWidth: 56 }); return 1 })()")
print('done')
