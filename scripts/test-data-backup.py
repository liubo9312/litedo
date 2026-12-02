"""R-09/W-01 回归：数据页渲染、data_dir、导出快照可用。用法: python -I scripts/test-data-backup.py"""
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


main = None
for p in targets():
    if eval_target(p['webSocketDebuggerUrl'], "!!document.querySelector('.nav .tab')") is True:
        main = p
        break
if main is None:
    sys.exit('主面板没找到')

eval_target(main['webSocketDebuggerUrl'], f"(async () => {{ await {INV}('settings_window_toggle'); return 1 }})()")
time.sleep(2.5)
settings = None
for p in targets():
    if eval_target(p['webSocketDebuggerUrl'], "!!document.querySelector('.side-item')") is True:
        settings = p
        break
w = settings['webSocketDebuggerUrl'] if settings else None
if not w:
    sys.exit('设置窗口没开')

print('点数据:', eval_target(w, "[...document.querySelectorAll('.side-item')].find(b => b.textContent.includes('数据')).click() ?? 'clicked'"))
time.sleep(0.5)
print('导出按钮:', eval_target(w, "[...document.querySelectorAll('button')].some(b => b.textContent === '导出备份')"))
print('数据位置:', eval_target(w, f"(async () => {{ return await {INV}('data_dir') }})()"))
print('复制路径 toast:', eval_target(w, "(() => { [...document.querySelectorAll('button')].find(b => b.textContent === '复制路径').click(); return 1 })()"))
time.sleep(0.6)
print('toast 文本:', eval_target(w, "document.querySelector('.toast')?.textContent ?? '无'"))

# 直接验证备份命令：导出到工作区的临时文件
backup_path = 'D:/ZCodeData/.zcode/workspace/1795484045088-cb67d39a-6fcb-4e79-b868-2cbd7297e872/test-backup.db'
print('导出结果:', eval_target(w, f"(async () => {{ try {{ await {INV}('backup_export', {{ path: '{backup_path}' }}); return 'ok' }} catch (e) {{ return 'fail: ' + String(e) }} }})()"))

d = eval_target(w, "1")
ws = websocket.create_connection(w, timeout=12)
ws.send(json.dumps({'id': 9, 'method': 'Page.captureScreenshot', 'params': {'format': 'png'}}))
while True:
    msg = json.loads(ws.recv())
    if msg.get('id') == 9:
        d = msg['result']['data']
        break
open('../shots-litedo/settings-data.png', 'wb').write(base64.b64decode(d))

# 打开目录会弹资源管理器，跳过；收尾：隐藏设置窗口
eval_target(main['webSocketDebuggerUrl'], f"(async () => {{ await {INV}('settings_window_hide'); return 1 }})()")
print('done')
