# 通过 WebView2 的远程调试端口操作 LiteDo 的界面：查页面结构、模拟输入和点击、截图。
#
# 程序要用环境变量 WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222 启动。
#
# 用法：
#   python -I cdp.py <端口> [in <网址里包含的字样>] eval "<一段 JS，返回可转成 JSON 的值>"
#   python -I cdp.py <端口> [in …] shot <输出.png>
#   python -I cdp.py <端口> [in …] rect "<选择器>"                 元素的位置和大小
#   python -I cdp.py <端口> [in …] click "<选择器>" [右键]
#   python -I cdp.py <端口> [in …] move <x> <y>                    只把鼠标移到某个位置，不点击
#   python -I cdp.py <端口> [in …] type "<选择器>" "<文字>"          清空后输入文字
#   python -I cdp.py <端口> [in …] key <Enter|Escape|Tab>
#   python -I cdp.py <端口> [in …] call <命令名> '<JSON 参数>'    直接调用 Rust 端的命令，比如 call settings_patch '{"changes":{"autoCollapse":true}}'
#
# “in …” 用来选定窗口，按网址或页面标题里包含的字样匹配：比如 in 日历视图 选日历视图；不写就是列表里的第一个页面。
# 也可以写窗口种类：in main（主面板）、in calendar（日历视图）、in sentinel（完全隐藏时的感应条）。
# 主面板和感应条的标题都叫 LiteDo，按标题匹配会先选到感应条，所以要操作主面板时一定写 in main。

import base64
import json
import sys
import time
import urllib.request

import websocket  # websocket-client

KEYS = {
    'Enter': (13, 'Enter', '\r'),
    'Escape': (27, 'Escape', None),
    'Tab': (9, 'Tab', None),
}


KINDS = ('main', 'calendar', 'sentinel', 'settings-window', 'tag-manager', 'search-export')


def connect(port, match=''):
    targets = json.load(urllib.request.urlopen(f'http://127.0.0.1:{port}/json', timeout=5))
    pages = [t for t in targets if t.get('type') == 'page' and 'webSocketDebuggerUrl' in t]
    if match in KINDS:
        # 按窗口种类选：Rust 端创建窗口时注入的 __LITEDO_WINDOW 说明这一份页面在哪个窗口里
        for target in pages:
            ws = websocket.create_connection(target['webSocketDebuggerUrl'], suppress_origin=True)
            ws.send(json.dumps({'id': 0, 'method': 'Runtime.evaluate', 'params': {'expression': 'window.__LITEDO_WINDOW', 'returnByValue': True}}))
            while True:
                message = json.loads(ws.recv())
                if message.get('id') == 0:
                    break
            if message.get('result', {}).get('result', {}).get('value') == match:
                return ws
            ws.close()
        raise SystemExit(f'没有找到 {match} 窗口的页面，程序启动了吗？')
    if match:
        pages = [t for t in pages if match in t.get('url', '') or match in t.get('title', '')]
    if not pages:
        raise SystemExit(f'没有找到可调试的页面（{match or "任意"}），程序启动了吗？')
    return websocket.create_connection(pages[0]['webSocketDebuggerUrl'], suppress_origin=True)


class Session:
    def __init__(self, port, match=''):
        self.ws = connect(port, match)
        self.seq = 0
        self.wait = 0.35

    def send(self, method, **params):
        self.seq += 1
        self.ws.send(json.dumps({'id': self.seq, 'method': method, 'params': params}))
        while True:
            message = json.loads(self.ws.recv())
            if message.get('id') == self.seq:
                if 'error' in message:
                    raise SystemExit(f'{method} 失败：{message["error"]}')
                return message.get('result', {})

    def eval(self, script):
        result = self.send('Runtime.evaluate', expression=script, returnByValue=True, awaitPromise=True)
        if 'exceptionDetails' in result:
            detail = result['exceptionDetails']
            raise SystemExit('脚本出错：' + json.dumps(detail.get('exception', {}).get('description', detail.get('text')), ensure_ascii=False))
        return result.get('result', {}).get('value')

    def center(self, selector):
        rect = self.eval(
            '(() => { const el = document.querySelector(%s); if (!el) return null;'
            'const r = el.getBoundingClientRect(); return {x: r.left + r.width / 2, y: r.top + r.height / 2, w: r.width, h: r.height}; })()'
            % json.dumps(selector)
        )
        if not rect:
            raise SystemExit(f'找不到元素：{selector}')
        return rect

    def move(self, x, y):
        self.send('Input.dispatchMouseEvent', type='mouseMoved', x=x, y=y)

    def click(self, selector, button='left'):
        rect = self.center(selector)
        x, y = rect['x'], rect['y']
        base = {'x': x, 'y': y, 'button': button}
        self.move(x, y)
        self.send('Input.dispatchMouseEvent', type='mousePressed', clickCount=1, **base)
        self.send('Input.dispatchMouseEvent', type='mouseReleased', clickCount=1, **base)
        return rect

    def type(self, selector, text):
        self.click(selector)
        # 全选后输入，替换掉原有内容
        self.send('Input.dispatchKeyEvent', type='keyDown', key='a', code='KeyA', modifiers=2, windowsVirtualKeyCode=65)
        self.send('Input.dispatchKeyEvent', type='keyUp', key='a', code='KeyA', modifiers=2, windowsVirtualKeyCode=65)
        self.send('Input.insertText', text=text)

    def key(self, name):
        virtual_key, key, text = KEYS[name]
        down = {'key': key, 'code': key, 'windowsVirtualKeyCode': virtual_key}
        if text:
            down['text'] = text
        self.send('Input.dispatchKeyEvent', type='keyDown', **down)
        self.send('Input.dispatchKeyEvent', type='keyUp', key=key, code=key, windowsVirtualKeyCode=virtual_key)


def main():
    args = sys.argv[1:]
    match = ''
    if len(args) > 1 and args[1] == 'in':
        match = args[2]
        args = args[:1] + args[3:]
    port, command, *rest = args
    session = Session(int(port), match)
    wait = 0.35
    if command == 'eval':
        value = session.eval(rest[0])
        print(json.dumps(value, ensure_ascii=False, indent=1))
    elif command == 'shot':
        data = session.send('Page.captureScreenshot', format='png')['data']
        with open(rest[0], 'wb') as handle:
            handle.write(base64.b64decode(data))
        print(f'saved {rest[0]}')
    elif command == 'rect':
        print(json.dumps(session.center(rest[0]), ensure_ascii=False))
    elif command == 'move':
        session.move(float(rest[0]), float(rest[1]))
        print('moved')
    elif command == 'click':
        button = 'right' if len(rest) > 1 and rest[1] == '右键' else 'left'
        print(json.dumps(session.click(rest[0], button), ensure_ascii=False))
    elif command == 'type':
        session.type(rest[0], rest[1])
        print('typed')
    elif command == 'key':
        session.key(rest[0])
        print('key sent')
    elif command == 'call':
        # 直接调用 Rust 端的命令（同 src-tauri/src/commands.rs 里的名字），参数用 JSON 写
        name = rest[0]
        args = json.loads(rest[1]) if len(rest) > 1 and rest[1].strip() else {}
        script = f'window.__TAURI_INTERNALS__.invoke({json.dumps(name)}, {json.dumps(args, ensure_ascii=False)})'
        print(json.dumps(session.eval(script), ensure_ascii=False, separators=(',', ':')))
    else:
        raise SystemExit(f'不认识的命令：{command}')
    time.sleep(wait)


if __name__ == '__main__':
    main()
