"""V 组回归：检索窗口、搜索、筛选、导出文件生成。用法: python -I scripts/test-search-export.py"""
import base64
import json
import os
import sys
import time
import urllib.request

sys.path.insert(0, 'scripts')
import websocket

INV = 'window.__TAURI_INTERNALS__.invoke'
OUT_HTML = 'D:/ZCodeData/.zcode/workspace/1795484045088-cb67d39a-6fcb-4e79-b868-2cbd7297e872/test-export.html'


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
wm = main['webSocketDebuggerUrl']

# 打开检索窗口
eval_target(wm, f"(async () => {{ await {INV}('search_export_toggle'); return 1 }})()")
time.sleep(2.5)
wsx = next(p['webSocketDebuggerUrl'] for p in targets() if eval_target(p['webSocketDebuggerUrl'], "!!document.querySelector('.sx')") is True)
print('窗口标题:', eval_target(wsx, "document.title"))

# 直接调 search_todos 验证后端检索
print('搜索"重复":', eval_target(wsx, f"(async () => {{ const r = await {INV}('search_todos', {{ query: {{ search: '重复', start: null, end: null, tag: '', status: '', priority: null }} }}); return r.length }})()"))
print('已完成筛选:', eval_target(wsx, f"(async () => {{ const r = await {INV}('search_todos', {{ query: {{ search: '', start: null, end: null, tag: '', status: 'done', priority: null }} }}); return r.length + '/' + r.every(t => t.done) }})()"))
print('时间段筛选:', eval_target(wsx, f"(async () => {{ const r = await {INV}('search_todos', {{ query: {{ search: '', start: '2026-11-01', end: '2026-11-30', tag: '', status: '', priority: null }} }}); return r.length + '/' + r.every(t => !t.dueDate || (t.dueDate >= '2026-11-01' && t.dueDate <= '2026-11-30')) }})()"))

# 导出 HTML 到测试路径
rows = eval_target(wsx, f"(async () => {{ return await {INV}('search_todos', {{ query: {{ search: '', start: null, end: null, tag: '', status: '', priority: null }} }}) }})()")
sel = json.dumps(rows[:3])
print('导出 3 条 HTML:', eval_target(wsx, f"(async () => {{ await {INV}('export_search_results', {{ rows: {sel}, format: 'html', path: '{OUT_HTML}' }}); return 1 }})()"))
html = open(OUT_HTML, encoding='utf-8').read()
print('HTML 含标题表:', '<h1>LiteDo 检索导出</h1>' in html and '<table>' in html)
os.remove(OUT_HTML)

# 导出 CSV
csv_path = OUT_HTML.replace('.html', '.csv')
print('导出 CSV:', eval_target(wsx, f"(async () => {{ await {INV}('export_search_results', {{ rows: {sel}, format: 'csv', path: '{csv_path}' }}); return 1 }})()"))
csv = open(csv_path, encoding='utf-8-sig').read()
print('CSV 含表头:', csv.startswith('标题,'))
os.remove(csv_path)

# UI 层：勾选第一行 → 全选状态变化
print('结果行数:', eval_target(wsx, "document.querySelectorAll('.rows .row').length"))
eval_target(wsx, "document.querySelector('.rows .row input[type=checkbox]').click()")
time.sleep(0.3)
print('勾选计数:', eval_target(wsx, "document.querySelector('.count').textContent"))
eval_target(wsx, "[...document.querySelectorAll('button')].find(b => b.textContent === '重置筛选').click()")
time.sleep(0.4)

# 收尾
eval_target(wm, f"(async () => {{ await {INV}('search_export_hide', {{}}); return 1 }})()")
print('done')
