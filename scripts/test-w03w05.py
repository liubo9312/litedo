"""W-03/W-05 回归：可阅读副本导出、启动自动备份、恢复说明读走。用法: python -I scripts/test-w03w05.py"""
import json
import sys
import time
import urllib.request

sys.path.insert(0, 'scripts')
import websocket

INV = 'window.__TAURI_INTERNALS__.invoke'
HTML_PATH = 'D:/ZCodeData/.zcode/workspace/1795484045088-cb67d39a-6fcb-4e79-b868-2cbd7297e872/test-readable.html'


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
main = next(p for p in targets() if eval_target(p['webSocketDebuggerUrl'], "!!document.querySelector('.nav .tab')") is True)
w = main['webSocketDebuggerUrl']

# 1. 可阅读副本导出
print('导出副本:', eval_target(w, f"(async () => {{ await {INV}('export_readable', {{ path: '{HTML_PATH}' }}); return 'ok' }})()"))
html = open(HTML_PATH, encoding='utf-8').read()
print('副本含标题:', 'LiteDo 可阅读副本' in html)
print('副本含用户待办:', '低调低调' in html or '444' in html)
print('副本含声明:', '不能导回应用恢复' in html)
print('副本含清单分组:', '<h2>' in html)

# 2. 启动自动备份存在
import os
data_dir = eval_target(w, f"(async () => {{ return await {INV}('data_dir') }})()")
print('数据目录:', data_dir)
auto = [f for f in os.listdir(os.path.join(data_dir, 'backups')) if f.startswith('litedo-auto-')] if os.path.isdir(os.path.join(data_dir, 'backups')) else []
print('自动备份:', sorted(auto))

# 3. 恢复说明：写一个假标记 → consume 读走并删除
notice_path = os.path.join(data_dir, 'recovery-notice.txt')
open(notice_path, 'w', encoding='utf-8').write('测试恢复说明')
print('读走说明:', eval_target(w, f"(async () => {{ return await {INV}('consume_recovery_notice') }})()"))
print('标记已删:', not os.path.exists(notice_path))
print('再次读为空:', eval_target(w, f"(async () => {{ return await {INV}('consume_recovery_notice') }})()"))

# 清理
os.remove(HTML_PATH)
print('done')
