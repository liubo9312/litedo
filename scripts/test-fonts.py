"""Q-05/Q-06 回归：字体下拉生效、十类颜色生效、恢复默认。用法: python -I scripts/test-fonts.py"""
import base64
import json
import sys
import time
import urllib.request

sys.path.insert(0, 'scripts')
import websocket

MAIN_IDX = 0  # CDP 目标顺序每次启动可能不同，先找出来


def find_targets():
    pages = [p for p in json.load(urllib.request.urlopen('http://127.0.0.1:9222/json')) if p.get('type') == 'page']
    main_idx = None
    settings_idx = None
    for i, p in enumerate(pages):
        ws = websocket.create_connection(p['webSocketDebuggerUrl'], timeout=8)
        ws.send(json.dumps({'id': 1, 'method': 'Runtime.evaluate', 'params': {'expression': "!!document.querySelector('.side-item') ? 'settings' : 'main'", 'returnByValue': True}}))
        while True:
            msg = json.loads(ws.recv())
            if msg.get('id') == 1:
                kind = msg['result'].get('result', {}).get('value')
                break
        ws.close()
        if kind == 'settings':
            settings_idx = i
        else:
            main_idx = i
    return main_idx, settings_idx


def eval_on(idx, expr):
    pages = [p for p in json.load(urllib.request.urlopen('http://127.0.0.1:9222/json')) if p.get('type') == 'page']
    ws = websocket.create_connection(pages[idx]['webSocketDebuggerUrl'], timeout=12)
    ws.send(json.dumps({'id': 1, 'method': 'Runtime.evaluate', 'params': {'expression': expr, 'returnByValue': True, 'awaitPromise': True}}))
    while True:
        msg = json.loads(ws.recv())
        if msg.get('id') == 1:
            ws.close()
            value = msg['result'].get('result', {}).get('value')
            if isinstance(value, str) and (value.startswith('脚本出错') or 'TypeError' in value):
                raise RuntimeError(value)
            return value


def shot(idx, path):
    pages = [p for p in json.load(urllib.request.urlopen('http://127.0.0.1:9222/json')) if p.get('type') == 'page']
    ws = websocket.create_connection(pages[idx]['webSocketDebuggerUrl'], timeout=12)
    ws.send(json.dumps({'id': 1, 'method': 'Page.captureScreenshot', 'params': {'format': 'png'}}))
    while True:
        msg = json.loads(ws.recv())
        if msg.get('id') == 1:
            ws.close()
            open(path, 'wb').write(base64.b64decode(msg['result']['data']))
            return


main_idx, settings_idx = find_targets()

# 设置窗口没开就先开
if settings_idx is None:
    eval_on(main_idx, "(async () => { await window.__TAURI_INTERNALS__.invoke('settings_window_toggle'); return 1 })()")
    time.sleep(2.5)
    main_idx, settings_idx = find_targets()

# 主面板展开，保证能看到待办行
eval_on(main_idx, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_expand'); return 1 })()")
time.sleep(1.5)

# 1. 字体下拉选 微软雅黑
eval_on(settings_idx, "[...document.querySelectorAll('.side-item')].find(b => b.textContent.includes('面板设置')).click()")
time.sleep(0.4)
r = eval_on(settings_idx, "(() => { const sel = [...document.querySelectorAll('select.control')].find(s => [...s.options].some(o => o.textContent === '微软雅黑')); if (!sel) return 'no-sel'; const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set; setter.call(sel, '微软雅黑'); sel.dispatchEvent(new Event('change', { bubbles: true })); return 'ok' })()")
print('选微软雅黑:', r)
time.sleep(1)
title_font = eval_on(main_idx, "getComputedStyle(document.querySelector('.list .item .row .title')).fontFamily.slice(0, 40)")
print('主面板标题字体:', title_font)

# 2. 字体颜色自定义：待办标题选第一格色板（砖红）
eval_on(settings_idx, "(() => { const sel = [...document.querySelectorAll('select.control')].find(s => [...s.options].some(o => o.textContent === '跟随皮肤')); const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set; setter.call(sel, 'custom'); sel.dispatchEvent(new Event('change', { bubbles: true })); return 1 })()")
time.sleep(0.8)
print('颜色行数:', eval_on(settings_idx, "document.querySelectorAll('.font-color-row').length"))
r = eval_on(settings_idx, "(() => { const row = [...document.querySelectorAll('.font-color-row')].find(x => x.textContent.includes('待办标题')); row.querySelector('.color-dot').click(); return 1 })()")
time.sleep(0.4)
r = eval_on(settings_idx, "(() => { const row = [...document.querySelectorAll('.font-color-row')].find(x => x.textContent.includes('待办标题')); row.querySelector('.swatch').click(); return 1 })()")
time.sleep(1)
title_color = eval_on(main_idx, "getComputedStyle(document.querySelector('.list .item .row .title:not(.done .title)')).color")
print('主面板标题颜色(应为色板第一格):', title_color)
shot(main_idx, '../shots-litedo/font-color-applied.png')
shot(settings_idx, '../shots-litedo/settings-font-colors.png')

# 3. 恢复默认字体和字号
eval_on(settings_idx, "[...document.querySelectorAll('button')].find(b => b.textContent.includes('恢复默认字体和字号')).click()")
time.sleep(1)
after = eval_on(main_idx, "(() => { const t = document.querySelector('.list .item .row .title'); return getComputedStyle(t).fontFamily.slice(0, 30) + ' / ' + getComputedStyle(t).color })()")
print('恢复后字体/颜色:', after)
state = eval_on(main_idx, "(async () => { const st = await window.__TAURI_INTERNALS__.invoke('settings_get'); return st.fontFamily + '|' + (st.fontColors === null ? 'null' : 'obj') })()")
print('恢复后设置值:', state)

# 主面板收回右缘
eval_on(main_idx, "(async () => { await window.__TAURI_INTERNALS__.invoke('window_collapse', { stripWidth: 56 }); return 1 })()")
print('done')
