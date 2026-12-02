"""L-17 附件 / L-19 @关联 / L-22 历史 / L-24 独立窗口 验证。"""
import json, os, sqlite3, sys, time, urllib.request
sys.path.insert(0, 'scripts')
import websocket

def eval_target(ws_url, expr):
    ws = websocket.create_connection(ws_url, timeout=25)
    ws.send(json.dumps({'id': 1, 'method': 'Runtime.evaluate', 'params': {'expression': expr, 'returnByValue': True, 'awaitPromise': True}}))
    ws.settimeout(20)
    while True:
        try:
            msg = json.loads(ws.recv())
        except Exception:
            ws.close()
            return None
        if msg.get('id') == 1:
            ws.close()
            return msg['result'].get('result', {}).get('value')

def targets():
    return [p for p in json.load(urllib.request.urlopen('http://127.0.0.1:9222/json')) if p.get('type') == 'page']

def click(w, x, y):
    ws = websocket.create_connection(w, timeout=12)
    ws.send(json.dumps({'id': 500, 'method': 'Input.dispatchMouseEvent', 'params': {'type': 'mousePressed', 'x': x, 'y': y, 'button': 'left', 'clickCount': 1}}))
    time.sleep(0.04)
    ws.send(json.dumps({'id': 501, 'method': 'Input.dispatchMouseEvent', 'params': {'type': 'mouseReleased', 'x': x, 'y': y, 'button': 'left', 'clickCount': 1}}))
    ws.settimeout(5)
    try:
        while True:
            ws.recv()
    except Exception:
        pass

time.sleep(3)
main = next(p for p in targets() if eval_target(p['webSocketDebuggerUrl'], "window.__LITEDO_WINDOW ?? 'none'") == 'main')
w = main['webSocketDebuggerUrl']

eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_expand'); return 1 })()")
time.sleep(1.5)
for _ in range(6):
    if eval_target(w, "!!document.querySelector('.tool[title=更多]')"):
        break
    time.sleep(1.5)
for _ in range(8):
    r = eval_target(w, "(() => { const t = [...document.querySelectorAll('.rail .note-tab')].find(x => x.textContent.includes('功能演示')); if (!t) return null; const rc = t.getBoundingClientRect(); return { x: rc.left + rc.width/2, y: rc.top + rc.height/2 } })()")
    if r:
        break
    time.sleep(1.5)
assert r, '功能演示页签没出现'
click(w, r['x'], r['y'])
time.sleep(0.8)

ok = {}

# ===== L-17 附件 =====
# 准备两个测试文件
test_files = [os.path.abspath(f'../shots-litedo/attach-test-{i}.txt').replace(chr(92), '/') for i in (1, 2)]
for i, p in enumerate(test_files):
    with open(p, 'w', encoding='utf-8') as f:
        f.write('附件测试内容' * (i + 1))
paths = json.dumps(test_files)
r = eval_target(w, f"(async () => {{ try {{ return await window.__TAURI_INTERNALS__.invoke('note_attachment_add', {{ id: (await window.__TAURI_INTERNALS__.invoke('notes_list')).find(n => n.title === '功能演示').id, paths: {paths} }}) }} catch (e) {{ return 'ERR ' + e }} }})()")
ok['attach_add'] = isinstance(r, list) and len(r) == 2
print(f"L-17 附件添加(2 个): {'PASS' if ok['attach_add'] else f'FAIL {r}'}")
eval_target(w, "(async () => { const inv = window.__TAURI_INTERNALS__.invoke; const n = (await inv('notes_list')).find(x => x.title === '功能演示'); return 1 })()")
# 打开附件条：编辑器重新加载后附件条显示
ws0 = websocket.create_connection(w, timeout=12)
ws0.send(json.dumps({'id': 2, 'method': 'Page.reload', 'params': {'ignoreCache': True}}))
time.sleep(4)
ws0.close()
eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_expand'); return 1 })()")
time.sleep(1.0)
for _ in range(8):
    r = eval_target(w, "(() => { const t = [...document.querySelectorAll('.rail .note-tab')].find(x => x.textContent.includes('功能演示')); if (!t) return null; const rc = t.getBoundingClientRect(); return { x: rc.left + rc.width/2, y: rc.top + rc.height/2 } })()")
    if r:
        break
    time.sleep(1.5)
assert r, '功能演示页签没出现'
click(w, r['x'], r['y'])
time.sleep(0.8)
strip = eval_target(w, "[...document.querySelectorAll('.attach .at-name')].map(e => e.textContent)")
ok['attach_ui'] = len(strip) == 2
print(f"L-17 附件条显示({strip}): {'PASS' if ok['attach_ui'] else 'FAIL'}")

# ===== L-19 @ 关联 =====
c = eval_target(w, "(() => { const p = document.querySelector('.editor p'); if (!p) return null; const rc = p.getBoundingClientRect(); return { x: rc.left + rc.width/2, y: rc.top + rc.height/2 } })()")
click(w, c['x'], c['y'])
time.sleep(0.2)
ws2 = websocket.create_connection(w, timeout=12)
def key(code, key_name, text=''):
    ws2.send(json.dumps({'id': 600, 'method': 'Input.dispatchKeyEvent', 'params': {'type': 'keyDown', 'modifiers': [], 'windowsVirtualKeyCode': code, 'key': key_name, 'text': text or key_name}}))
    ws2.send(json.dumps({'id': 601, 'method': 'Input.dispatchKeyEvent', 'params': {'type': 'keyUp', 'modifiers': [], 'windowsVirtualKeyCode': code, 'key': key_name}}))
eval_target(w, "document.querySelector('.editor').dispatchEvent(new KeyboardEvent('keydown', { key: '@', bubbles: true }))")
time.sleep(0.4)
pop = eval_target(w, "!!document.querySelector('.at-pop')")
items = eval_target(w, "[...document.querySelectorAll('.at-item')].length")
# 搜索并选第一项
eval_target(w, "(() => { const i = document.querySelector('.at-input'); if (i) { i.value = '拖动'; i.dispatchEvent(new Event('input', { bubbles: true })) } })()")
time.sleep(0.5)
first = eval_target(w, "(() => { const b = document.querySelector('.at-item'); if (!b) return null; const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width/2, y: rc.top + rc.height/2 } })()")
if first:
    click(w, first['x'], first['y'])
time.sleep(0.4)
ref = eval_target(w, "(() => { const a = document.querySelector('.editor .at-ref'); return a ? a.textContent : null })()")
ok['at'] = bool(pop) and items > 0 and bool(ref) and str(ref).startswith('@')
print(f"L-19 @ 关联(弹层={pop}, 候选={items}, 插入={ref}): {'PASS' if ok['at'] else 'FAIL'}")

# ===== L-22 本地历史 =====
# 先改一下内容触发存档（保存时会自动加历史）
eval_target(w, "(() => { const ed = document.querySelector('.editor'); ed.focus(); document.execCommand('insertHTML', false, '历史标记'+Date.now()) })()")
time.sleep(1.4)
hist_btn = eval_target(w, "(() => { const b = document.querySelector('.head-btn[title*=\"本地历史\"]'); const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width/2, y: rc.top + rc.height/2 } })()")
click(w, hist_btn['x'], hist_btn['y'])
time.sleep(0.5)
rows = eval_target(w, "[...document.querySelectorAll('.hist-row')].length")
ok['hist'] = rows >= 1
print(f"L-22 历史面板({rows} 个版本): {'PASS' if ok['hist'] else 'FAIL'}")
# 恢复第一个版本
r = eval_target(w, "(() => { const b = document.querySelector('.hist-row'); const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width/2, y: rc.top + rc.height/2 } })()")
click(w, r['x'], r['y'])
time.sleep(1.2)
restored = eval_target(w, "!!document.querySelector('.editor') && !document.querySelector('.hist-panel')")
ok['restore'] = bool(restored)
print(f"L-22 恢复版本: {'PASS' if ok['restore'] else 'FAIL'}")

# ===== L-24 独立窗口 =====
nid = eval_target(w, "(async () => (await window.__TAURI_INTERNALS__.invoke('notes_list')).find(n => n.title === '功能演示').id)()")
eval_target(w, f"(async () => {{ await window.__TAURI_INTERNALS__.invoke('note_window_open', {{ id: '{nid}' }}); return 1 }})()")
time.sleep(3.5)
pages = targets()
nw = next((p for p in pages if eval_target(p['webSocketDebuggerUrl'], "window.__LITEDO_WINDOW ?? 'none'") == 'note-window'), None)
ok['window'] = nw is not None
print(f"L-24 独立窗口打开: {'PASS' if ok['window'] else 'FAIL'}")
if nw:
    nwtitle = eval_target(nw['webSocketDebuggerUrl'], "document.querySelector('.note-doc .title')?.value")
    ok['window_note'] = nwtitle == '功能演示'
    print(f"   窗口内便签({nwtitle}): {'PASS' if ok['window_note'] else 'FAIL'}")
    # 在独立窗口里改内容 → 主窗口下次保存时提示冲突（改完直接验证 DB 更新）
    eval_target(nw['webSocketDebuggerUrl'], "(() => { const ed = document.querySelector('.editor'); ed.focus(); document.execCommand('insertHTML', false, '独立窗口改动') })()")
    time.sleep(1.4)
    db = sqlite3.connect(r'C:\Users\Admin\AppData\Roaming\com.litedo.app\litedo.db', timeout=3)
    content = db.execute("select content from notes where id = ?", (nid,)).fetchone()[0]
    db.close()
    synced = '独立窗口改动' in content
    print(f"   独立窗口改动落库: {'PASS' if synced else 'FAIL'}")

print('=== L17/L19/L22/L24:', {k: ('PASS' if v else 'FAIL') for k, v in ok.items()})
