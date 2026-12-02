"""归档库验证。用法: python -X utf8 -I scripts/test-archive.py"""
import json, sys, time, urllib.request
sys.path.insert(0, 'scripts')
import websocket

def eval_target(ws_url, expr, timeout=20):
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
                return 'EXC ' + str(msg['result']['exceptionDetails'].get('exception', {}).get('description', ''))[:150]
            return msg['result'].get('result', {}).get('value')

def targets():
    return [p for p in json.load(urllib.request.urlopen('http://127.0.0.1:9222/json')) if p.get('type') == 'page']

main = next(p for p in targets() if eval_target(p['webSocketDebuggerUrl'], "window.__LITEDO_WINDOW ?? 'none'") == 'main')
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
time.sleep(1.2)
r = eval_target(w, "(() => { const b = document.querySelector('.rail .library'); const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width/2, y: rc.top + rc.height/2 } })()")
click(r['x'], r['y'])
time.sleep(0.8)
r = eval_target(w, "(() => { const b = document.querySelector('.library .pill.more'); const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width/2, y: rc.top + rc.height/2 } })()")
click(r['x'], r['y'])
time.sleep(0.3)
r = eval_target(w, "(() => { const b = [...document.querySelectorAll('.library .menu .mi')].find(x => x.textContent.includes('查看归档库')); if (!b) return null; const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width/2, y: rc.top + rc.height/2 } })()")
click(r['x'], r['y'])
time.sleep(0.5)
head = eval_target(w, "(() => { const h = document.querySelector('.archive-head'); return h ? h.textContent.trim() : null })()")
ok['open'] = bool(head)
print(f"1) 归档库打开({head}): {'PASS' if ok['open'] else 'FAIL'}")

eval_target(w, "(async () => { const inv = window.__TAURI_INTERNALS__.invoke; const n = await inv('notes_create', { kind: 'doc', title: '归档测试' }); await inv('notes_set_archived', { id: n.id, archived: true }); return n.id })(; const { useNotes } = await import('/src/stores/notes.ts'); await useNotes().load(); return 1 })()")
time.sleep(0.8)
eval_target(w, "(async () => { const { useNotes } = await import('/src/stores/notes.ts'); await useNotes().load(); return 1 })()", 15)
arch = eval_target(w, """(() => { const rows = [...document.querySelectorAll('.card.archive .card-title')].map(e => e.textContent.trim()); return rows.includes('归档测试') })()""")
ok['archive_list'] = bool(arch)
print(f"2) 归档便签出现在归档库({bool(arch)}): {'PASS' if ok['archive_list'] else 'FAIL'}")

r = eval_target(w, "(() => { const c = [...document.querySelectorAll('.card.archive')].find(x => x.textContent.includes('归档测试')); const b = [...c.querySelectorAll('.archive-ops button')].find(x => x.textContent === '恢复'); const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width/2, y: rc.top + rc.height/2 } })()")
click(r['x'], r['y'])
time.sleep(0.8)
restored = eval_target(w, "(async () => { const n = (await window.__TAURI_INTERNALS__.invoke('notes_list')).find(x => x.title === '归档测试'); return n ? n.archived : 'missing' })()", 12)
ok['restore'] = restored is False
print(f"3) 恢复归档(archived={restored}): {'PASS' if ok['restore'] else 'FAIL'}")

eval_target(w, "(async () => { const inv = window.__TAURI_INTERNALS__.invoke; const l = await inv('notes_list'); for (const n of l) if (n.title === '归档测试') await inv('notes_purge', { id: n.id }); return 1 })()", 12)
print('已清理')

print('=== 归档库:', {k: ('PASS' if v else 'FAIL') for k, v in ok.items()})
