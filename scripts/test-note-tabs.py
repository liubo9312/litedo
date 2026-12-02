"""便签页签显示 + 拖动排序 + 便签库验证。用法: python -I scripts/test-note-tabs.py"""
import json
import sys
import time
import urllib.request

sys.path.insert(0, 'scripts')
import websocket

INV = 'window.__TAURI_INTERNALS__.invoke'


def eval_target(ws_url, expr):
    ws = websocket.create_connection(ws_url, timeout=20)
    ws.send(json.dumps({'id': 1, 'method': 'Runtime.evaluate', 'params': {'expression': expr, 'returnByValue': True, 'awaitPromise': True}}))
    ws.settimeout(10)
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


time.sleep(3)
main = next(p for p in targets() if eval_target(p['webSocketDebuggerUrl'], "window.__LITEDO_WINDOW ?? 'none'") == 'main')
w = main['webSocketDebuggerUrl']

# 强制重载主面板页面
ws2 = websocket.create_connection(w, timeout=12)
ws2.send(json.dumps({'id': 2, 'method': 'Page.reload', 'params': {'ignoreCache': True}}))
time.sleep(4)
ws2.close()

eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_expand'); return 1 })()")
time.sleep(1.2)

eval_target(w, f"(async () => {{ await {INV}('notes_create', {{ kind: 'doc', title: '排序A' }}); await {INV}('notes_create', {{ kind: 'doc', title: '排序B' }}); return 1 }})()")
time.sleep(1)

print('note-tab 数:', eval_target(w, "document.querySelectorAll('.rail .note-tab').length"))
print('页签名:', eval_target(w, "[...document.querySelectorAll('.rail .note-tab .list-name')].map(e => e.textContent.trim()).join(' | ')"))

# 排序
eval_target(w, f"(async () => {{ const l = await {INV}('notes_list'); const ids = l.filter(n => n.title.startsWith('排序')).map(n => n.id); const moved = ids.pop(); ids.unshift(moved); await {INV}('notes_reorder', {{ ids }}); return 1 }})()")
time.sleep(1.5)
print('排序后:', eval_target(w, "[...document.querySelectorAll('.rail .note-tab .list-name')].map(e => e.textContent.trim()).join(' | ')"))

# 便签库
eval_target(w, "document.querySelector('.rail .manager .library').click()")
time.sleep(0.4)
print('便签库下拉:', eval_target(w, "[...document.querySelectorAll('.rail-menu .rail-menu-item')].map(b => b.textContent.trim()).filter(t => t !== '恢复默认宽度').join(' | ')"))

# 清理
eval_target(w, f"(async () => {{ const l = await {INV}('notes_list'); for (const n of l) if (n.title.startsWith('排序')) await {INV}('notes_purge', {{ id: n.id }}); return 1 }})()")
eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_collapse', { stripWidth: 56 }); return 1 })()")
print('done')
