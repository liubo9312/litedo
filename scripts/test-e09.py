"""E-09 待办模板验证。用法: python -X utf8 -I scripts/test-e09.py"""
import json, sys, time, urllib.request
sys.path.insert(0, 'scripts')
import websocket

def eval_target(ws_url, expr, timeout=15):
    ws = websocket.create_connection(ws_url, timeout=timeout)
    ws.send(json.dumps({'id': 1, 'method': 'Runtime.evaluate', 'params': {'expression': expr, 'returnByValue': True, 'awaitPromise': True}}))
    ws.settimeout(timeout)
    while True:
        try:
            msg = json.loads(ws.recv())
        except Exception:
            ws.close()
            return 'TIMEOUT'
        if msg.get('id') == 1:
            ws.close()
            if 'exceptionDetails' in msg.get('result', {}):
                return 'EXC ' + str(msg['result']['exceptionDetails'])[:150]
            return msg['result'].get('result', {}).get('value')

pages = [p for p in json.load(urllib.request.urlopen('http://127.0.0.1:9222/json')) if p.get('type') == 'page']
main = next(p for p in pages if eval_target(p['webSocketDebuggerUrl'], "window.__LITEDO_WINDOW ?? 'none'") == 'main')
w = main['webSocketDebuggerUrl']
ws = __import__('websocket').create_connection(w, timeout=12)
mid = [100]
def send(method, params):
    mid[0] += 1
    ws.send(json.dumps({'id': mid[0], 'method': method, 'params': params}))
    ws.settimeout(12)
    while True:
        m = json.loads(ws.recv())
        if m.get('id') == mid[0]:
            return m
def click(x, y):
    send('Input.dispatchMouseEvent', {'type': 'mousePressed', 'x': x, 'y': y, 'button': 'left', 'clickCount': 1})
    send('Input.dispatchMouseEvent', {'type': 'mouseReleased', 'x': x, 'y': y, 'button': 'left', 'clickCount': 1})

ok = {}
eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_expand'); return 1 })()")
time.sleep(1.5)
for _ in range(6):
    if eval_target(w, "!!document.querySelector('.tool[title=更多]')"):
        break
    time.sleep(1.5)

more = eval_target(w, "(() => { const b = [...document.querySelectorAll('.tool')].find(x => x.title === '更多'); const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width/2, y: rc.top + rc.height/2 } })()")
click(more['x'], more['y'])
time.sleep(0.4)
r = eval_target(w, "(() => { const b = [...document.querySelectorAll('.menu-item')].find(x => x.textContent.includes('待办模板')); if (!b) return null; const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width/2, y: rc.top + rc.height/2 } })()")
click(r['x'], r['y'])
time.sleep(0.5)
ok['open'] = eval_target(w, "!!document.querySelector('.tm-card')")
print(f"1) 菜单打开模板弹窗: {'PASS' if ok['open'] else 'FAIL'}")

eval_target(w, "document.querySelector('.tm-new')?.click()")
time.sleep(0.3)
eval_target(w, """
(() => {
  const inputs = [...document.querySelectorAll('.tm-card .f-input')]
  const [nameI, titleI] = inputs
  nameI.value = '每周复盘'
  titleI.value = '每周复盘待办'
  nameI.dispatchEvent(new Event('input', { bubbles: true }))
  titleI.dispatchEvent(new Event('input', { bubbles: true }))
  const areas = [...document.querySelectorAll('.tm-card .f-area')]
  areas[0].value = '检查本周待办\\n整理下周计划'
  areas[0].dispatchEvent(new Event('input', { bubbles: true }))
  areas[1].value = '回顾要点'
  areas[1].dispatchEvent(new Event('input', { bubbles: true }))
  const tagI = inputs[inputs.length - 1]
  tagI.value = '复盘'
  tagI.dispatchEvent(new Event('input', { bubbles: true }))
  const sel = document.querySelector('.tm-card .f-select')
  sel.value = 'ndays'
  sel.dispatchEvent(new Event('change', { bubbles: true }))
  const num = document.querySelector('.tm-card .f-num')
  num.value = '7'
  num.dispatchEvent(new Event('input', { bubbles: true }))
  const pr = [...document.querySelectorAll('.tm-card .f-select')][1]
  pr.value = '1'
  pr.dispatchEvent(new Event('change', { bubbles: true }))
})()
""")
eval_target(w, "[...document.querySelectorAll('.f-btn')].find(b => b.textContent === '保存')?.click()")
time.sleep(0.6)
row = eval_target(w, "(() => { const r2 = [...document.querySelectorAll('.tm-row')].find(x => x.textContent.includes('每周复盘')); return r2 ? r2.querySelector('.tm-sub').textContent : null })()")
ok['create'] = bool(row)
print(f"2) 模板已建({row}): {'PASS' if ok['create'] else 'FAIL'}")

r = eval_target(w, "(() => { const r2 = [...document.querySelectorAll('.tm-row')].find(x => x.textContent.includes('每周复盘')); const b = r2.querySelector('.use'); const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width/2, y: rc.top + rc.height/2 } })()")
click(r['x'], r['y'])
time.sleep(1.2)
created = eval_target(w, "(async () => { const l = await window.__TAURI_INTERNALS__.invoke('todos_list', { view: 'unscheduled' }); const t = l.find(x => x.title === '每周复盘待办'); if (!t) return null; return { due: t.dueDate, steps: t.steps.length, pri: t.priority, tags: t.tags } })()")
ok['use'] = bool(created) and created['due'] and created['steps'] == 2 and created['pri'] == 1 and '复盘' in str(created['tags'])
print(f"3) 使用生成待办({created}): {'PASS' if ok['use'] else 'FAIL'}")

r = eval_target(w, "(async () => { const inv = window.__TAURI_INTERNALS__.invoke; const t = (await inv('template_list')).find(x => x.name === '每周复盘'); await inv('template_delete', { id: t.id }); const td = (await inv('todos_list', { view: 'unscheduled' })).find(x => x.title === '每周复盘待办'); if (td) await inv('todo_purge', { id: td.id }); const tg = await inv('tags_list'); for (const x of tg) if (x.name === '复盘') { try { await inv('tag_delete', { id: x.id }) } catch {} } return 'cleaned' })()")
print('4) 清理:', r)
print('=== E-09:', {k: ('PASS' if v else 'FAIL') for k, v in ok.items()})
