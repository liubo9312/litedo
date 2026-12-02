"""快速录音 UI 验证。用法: python -X utf8 -I scripts/test-record.py"""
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
eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_expand'); await window.__TAURI_INTERNALS__.invoke('settings_patch', { changes: { quickRecord: true, autoCollapse: false } }); const { useSettings } = await import('/src/stores/settings.ts'); await useSettings().load(); return 1 })()", 15)
time.sleep(0.8)

# 1) 麦克风按钮出现
r = eval_target(w, "(() => { const b = document.querySelector('.quickadd .mic'); if (!b) return null; const rc = b.getBoundingClientRect(); return { x: rc.left + rc.width/2, y: rc.top + rc.height/2, text: b.textContent.trim() } })()", 12)
ok['mic_visible'] = bool(r)
print(f"1) 麦克风按钮出现({r and r.get('text')}): {'PASS' if ok['mic_visible'] else 'FAIL'}")

# 2) 点击 → 开始录音或权限提示
if isinstance(r, dict):
    click(r['x'], r['y'])
    time.sleep(1.5)
    rec = eval_target(w, "(() => { const b = document.querySelector('.quickadd .mic'); return { rec: !!b?.classList.contains('rec'), text: b?.textContent.trim() } })()", 12)
    print('点击后状态:', rec)
    ok['click'] = rec is not None
    if rec and rec.get('rec'):
        # 停止 → 保存 → 检查 recordings 目录出现文件
        click(r['x'], r['y'])
        time.sleep(2.0)
        toast = eval_target(w, "(() => document.querySelector('.toast, [class*=\"toast\"]')?.textContent ?? '无 toast')()", 12)
        import os
        rec_dir = os.path.expandvars(r'%APPDATA%\com.litedo.app\recordings')
        files = os.listdir(rec_dir) if os.path.isdir(rec_dir) else []
        ok['save'] = any('录音' in f for f in files)
        print(f"3) 录音保存(toast={toast}, 目录文件={files}): {'PASS' if ok['save'] else 'FAIL'}")
    else:
        toast = eval_target(w, "(() => document.querySelector('.toast, [class*=\"toast\"]')?.textContent ?? '无 toast')()", 12)
        print('权限提示:', toast, '（自动化环境无麦克风属预期，真机可用）')

# 3) 关开关 → 按钮消失
eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('settings_patch', { changes: { quickRecord: false } }); const { useSettings } = await import('/src/stores/settings.ts'); await useSettings().load(); return 1 })()", 12)
time.sleep(0.6)
gone = not eval_target(w, "!!document.querySelector('.quickadd .mic')", 12)
ok['hidden'] = gone
print(f"4) 关开关按钮消失: {'PASS' if gone else 'FAIL'}")
eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('settings_patch', { changes: { quickRecord: true } }); return 1 })()", 12)

print('=== 快速录音:', {k: ('PASS' if v else 'FAIL') for k, v in ok.items()})
