"""漫游引导验证。用法: python -X utf8 -I scripts/test-tour.py"""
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

pages = [p for p in json.load(urllib.request.urlopen('http://127.0.0.1:9222/json')) if p.get('type') == 'page']
main = next(p for p in pages if eval_target(p['webSocketDebuggerUrl'], "window.__LITEDO_WINDOW ?? 'none'") == 'main')
w = main['webSocketDebuggerUrl']

ok = {}
# 复位 onboarded=false → 重载 → 引导出现且洞对准输入框
eval_target(w, "(async () => { await window.__TAURI_INTERNALS__.invoke('settings_patch', { changes: { onboarded: false } }); return 1 })()", 12)
ws0 = __import__('websocket').create_connection(w, timeout=12)
ws0.send(json.dumps({'id': 2, 'method': 'Page.reload', 'params': {'ignoreCache': True}}))
time.sleep(4)
ws0.close()
time.sleep(1.0)

r = eval_target(w, """
(() => {
  const hole = document.querySelector('.ob-hole')
  const qa = document.querySelector('.quickadd')?.getBoundingClientRect()
  if (!hole) return null
  const hr = hole.getBoundingClientRect()
  return { hole: [Math.round(hr.left), Math.round(hr.top), Math.round(hr.width), Math.round(hr.height)], aligns: qa ? Math.abs(hr.left - (qa.left - 8)) < 3 && hr.width > 30 : false, title: document.querySelector('.ob-title')?.textContent, w: window.innerWidth, h: window.innerHeight }
})()
""", 15)
print('聚光状态:', r)
ok['spotlight'] = isinstance(r, dict) and r.get('aligns')
print(f"1) 聚光对准输入框: {'PASS' if ok['spotlight'] else 'FAIL'}")

# 步进检查四步标题
titles = []
for i in range(4):
    t = eval_target(w, "document.querySelector('.ob-title')?.textContent ?? null", 12)
    titles.append(t)
    eval_target(w, "document.querySelector('.ob-hole')?.click()", 12)
    time.sleep(0.35)
print('四步标题:', titles)
ok['steps'] = titles == ['这里添加待办', '左侧是页签栏', '右上角调外观', '× 是隐藏到托盘']
print(f"2) 四步步进: {'PASS' if ok['steps'] else 'FAIL'}")

r = eval_target(w, "(async () => { const s = await window.__TAURI_INTERNALS__.invoke('settings_get'); return { onboarded: s.onboarded, gone: !document.querySelector('.ob-root') } })()", 12)
ok['finish'] = isinstance(r, dict) and r.get('onboarded') is True and r.get('gone') is True
print(f"3) 走完落库({r}): {'PASS' if ok['finish'] else 'FAIL'}")

# 设置里的“重新查看引导”
r = eval_target(w, "(async () => { try { await window.__TAURI_INTERNALS__.invoke('settings_window_toggle'); return 1 } catch (e) { return 0 } })()", 12)
time.sleep(2)
spage = next((p for p in targets() if eval_target(p['webSocketDebuggerUrl'], "window.__LITEDO_WINDOW ?? 'none'") == 'settings-window'), None)
if spage:
    sw = spage['webSocketDebuggerUrl']
    eval_target(sw, "(() => { const item = [...document.querySelectorAll('.side-item')].find(x => x.textContent.includes('通用')); if (item) item.click(); return 1 })()")
    time.sleep(0.5)
    r = eval_target(sw, """
    (async () => {
      const row = [...document.querySelectorAll('.row')].find(x => x.textContent.includes('使用引导'))
      if (!row) return 'no-row'
      row.querySelector('.pill-btn')?.click()
      await new Promise(r2 => setTimeout(r2, 500))
      return 'clicked'
    })()
    """, 15)
    # 主页面应重新出现引导
    r2 = eval_target(w, "!!document.querySelector('.ob-hole')", 15)
    ok['replay'] = bool(r2)
    print(f"4) 设置里重新查看引导({bool(r2)}): {'PASS' if ok['replay'] else 'FAIL'}")
    eval_target(w, "(() => { const b = [...document.querySelectorAll('.ob-foot button')].find(x => x.textContent.includes('跳过')); if (b) b.click(); return 1 })()", 12)
    eval_target(w, "(async () => { try { await window.__TAURI_INTERNALS__.invoke('settings_window_hide'); return 1 } catch (e) { return 0 } })()", 12)

print('=== 漫游引导:', {k: ('PASS' if v else 'FAIL') for k, v in ok.items()})
