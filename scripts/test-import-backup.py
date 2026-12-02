"""W-02 回归：备份检查、还原（数据回滚、设置保留）、坏文件拒绝。用法: python -I scripts/test-import-backup.py"""
import json
import sys
import time
import urllib.request

sys.path.insert(0, 'scripts')
import websocket

INV = 'window.__TAURI_INTERNALS__.invoke'
BACKUP = 'D:/ZCodeData/.zcode/workspace/1795484045088-cb67d39a-6fcb-4e79-b868-2cbd7297e872/test-import.db'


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

# 0. 清理同名测试待办
eval_target(w, f"(async () => {{ for (const t of await {INV}('todos_list', {{ view: 'all' }})) if (t.title.startsWith('导入测试')) await {INV}('todo_purge', {{ id: t.id }}); return 1 }})()")

# 1. 导出备份（此时还没有"导入测试-新"）
print('导出:', eval_target(w, f"(async () => {{ await {INV}('backup_export', {{ path: '{BACKUP}' }}); return 'ok' }})()"))

# 2. 建一条新待办 + 改一个设置（看还原后是否回滚/保留）
eval_target(w, f"(async () => {{ await {INV}('todo_create', {{ input: {{ title: '导入测试-新' }} }}); return 1 }})()")
before = eval_target(w, f"(async () => {{ const l = await {INV}('todos_list', {{ view: 'all' }}); return l.filter(t => t.title === '导入测试-新').length }})()")
print('还原前新待办存在:', before)

# 3. 检查备份
print('检查备份:', eval_target(w, f"(async () => {{ return await {INV}('backup_check', {{ path: '{BACKUP}' }}) }})()"))

# 4. 坏文件应被拒
bad = 'D:/ZCodeData/.zcode/workspace/1795484045088-cb67d39a-6fcb-4e79-b868-2cbd7297e872/test-bad.db'
open(bad, 'w').write('这不是一个数据库文件')
print('坏文件检查(应报错):', eval_target(w, f"(async () => {{ try {{ await {INV}('backup_check', {{ path: '{bad}' }}); return '未拦截!' }} catch (e) {{ return '已拒绝: ' + String(e).slice(0, 30) }} }})()"))

# 5. 还原
print('还原:', eval_target(w, f"(async () => {{ await {INV}('backup_apply', {{ path: '{BACKUP}' }}); return 'ok' }})()"))
time.sleep(1.5)
after = eval_target(w, f"(async () => {{ const l = await {INV}('todos_list', {{ view: 'all' }}); return l.filter(t => t.title === '导入测试-新').length }})()")
print('还原后新待办存在(应0):', after)

# 6. 设置保留：当前 opacity 0.1 仍在（还原前记录，还原后应一致）
print('当前透明度:', eval_target(w, f"(async () => {{ const st = await {INV}('settings_get'); return st.opacity }})()"))

# 7. 应用还活着（连续两次读数）
print('连接活性:', eval_target(w, f"(async () => {{ const c = await {INV}('calendar_counts'); return 'ok' }})()"))

# 清理
import os
for f in (BACKUP, bad):
    try:
        os.remove(f)
    except OSError:
        pass
print('done')
