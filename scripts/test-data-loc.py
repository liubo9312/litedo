"""数据位置迁移 阶段一：迁移到 data-mig 并触发重启（应用会退出，栈随之退出）。
之后用 bash 重启栈再跑阶段二验证生效。用法: python -X utf8 -I scripts/test-data-loc.py migrate
"""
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

mode = sys.argv[1] if len(sys.argv) > 1 else 'migrate'
pages = [p for p in json.load(urllib.request.urlopen('http://127.0.0.1:9222/json')) if p.get('type') == 'page']
main = next(p for p in pages if eval_target(p['webSocketDebuggerUrl'], "window.__LITEDO_WINDOW ?? 'none'") == 'main')
w = main['webSocketDebuggerUrl']

if mode == 'migrate':
    print(eval_target(w, """
    (async () => {
      try {
        await window.__TAURI_INTERNALS__.invoke('window_expand')
        await window.__TAURI_INTERNALS__.invoke('settings_patch', { changes: { onboarded: true, dataLocAsked: true, autoCollapse: false } })
        const target = 'D:/ZCodeData/.zcode/workspace/1795484045088-cb67d39a-6fcb-4e79-b868-2cbd7297e872/litedo/src-tauri/target/debug/data-mig'
        const r = await window.__TAURI_INTERNALS__.invoke('data_migrate_and_use', { newDir: target })
        return { target: r, restartInitiated: true }
      } catch (e) {
        return 'ERR ' + String(e).slice(0, 200)
      }
    })()
    """, 12))
elif mode == 'verify':
    print('迁移后 data_dir:', eval_target(w, "(async () => { try { return await window.__TAURI_INTERNALS__.invoke('data_dir') } catch (e) { return 'ERR' } })()", 12))
    print('迁移后便签数:', eval_target(w, "(async () => { try { const l = await window.__TAURI_INTERNALS__.invoke('notes_list'); return l.length } catch (e) { return 'ERR' } })()", 12))
    print('data_location:', eval_target(w, "(async () => { try { return await window.__TAURI_INTERNALS__.invoke('data_location') } catch (e) { return 'ERR' } })()", 12))
