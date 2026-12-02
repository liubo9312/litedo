"""J-02 UI 回归：编辑弹窗选自定义 → 填表单 → 确认 → 规则以 JSON 存库。用法: python -I scripts/test-custom-ui.py"""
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


time.sleep(3)
main = next(p for p in targets() if eval_target(p['webSocketDebuggerUrl'], "!!document.querySelector('.nav .tab')") is True)
w = main['webSocketDebuggerUrl']

# 清理同名 + 建一条待办 + 双击打开编辑弹窗
eval_target(w, f"(async () => {{ for (const t of await {INV}('todos_list', {{ view: 'all' }})) if (t.title === '自定义UI测试') await {INV}('todo_purge', {{ id: t.id }}); await {INV}('todo_create', {{ input: {{ title: '自定义UI测试', dueDate: '2026-11-26' }} }}); return 1 }})()")
time.sleep(1)
eval_target(w, "[...document.querySelectorAll('.item .row')].find(r => r.textContent.includes('自定义UI测试')).querySelector('.title').dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))")
time.sleep(1.2)
print('弹窗开:', eval_target(w, "!!document.querySelector('.dialog')"))

# 打开重复弹层，点自定义
eval_target(w, "[...document.querySelectorAll('.card')].find(c => c.textContent.includes('重复')).querySelector('.card-value').click()")
time.sleep(0.5)
eval_target(w, "[...document.querySelectorAll('.pop-item')].find(b => b.textContent.includes('自定义')).click()")
time.sleep(0.5)
print('子表单开:', eval_target(w, "!!document.querySelector('.custom-form')"))

# 方式=按星期（默认），勾周一、周五
eval_target(w, "[...document.querySelectorAll('.custom-week .week-chip')][0].click()")
eval_target(w, "[...document.querySelectorAll('.custom-week .week-chip')][4].click()")
time.sleep(0.3)
preview = eval_target(w, "document.querySelector('.custom-preview')?.textContent ?? '无'")
print('接下来预览:', preview)

# 确定
eval_target(w, "[...document.querySelectorAll('.pop-foot .btn.primary')].find(b => b.textContent === '确定').click()")
time.sleep(1)
rule = eval_target(w, f"(async () => {{ const l = await {INV}('todos_list', {{ view: 'all' }}); return JSON.stringify(l.find(t => t.title === '自定义UI测试')?.repeatRule ?? null) }})()")
print('存库规则:', rule)
parsed = json.loads(json.loads(rule)) if rule and rule != 'null' else {}
print('解析校验:', parsed.get('kind'), parsed.get('mode'), parsed.get('weekdays'))

# 清理
eval_target(w, f"(async () => {{ const t = await {INV}('todos_list', {{ view: 'all' }}); const row = t.find(x => x.title === '自定义UI测试'); if (row) await {INV}('todo_purge', {{ id: row.id }}); return 1 }})()")
eval_target(w, "document.querySelector('.dialog > .head .close')?.click()")
print('done')
