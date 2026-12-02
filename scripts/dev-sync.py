# 让开发服务器重新读取全部前端文件，核对它发出去的确实是磁盘上的代码，然后刷新各个窗口。
#
# 为什么要它：开发服务器靠文件监视发现改动，而在这台机器上它漏掉过用工具写入的修改
# （2026-11-25：App.vue 和 base.css 改完后，页面拿到的仍是旧代码，刷新也没用，只有 touch 一下才更新）。
# 所以每改完一批前端文件都跑一遍，不要只靠热更新。
#
# 用法：python -I dev-sync.py [调试端口=9222] [开发服务器=http://localhost:1420]
#   --no-reload  只同步和核对，不刷新窗口

import json
import os
import re
import sys
import time
import urllib.request

import websocket  # websocket-client

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(os.path.dirname(HERE), 'src')

DECL = re.compile(r'^\s*(?:export\s+)?(?:const|let|function|async function)\s+([A-Za-z_$][\w$]*)', re.M)


def sources():
    for folder, _, names in os.walk(SRC):
        for name in names:
            if name.endswith(('.vue', '.ts', '.css')):
                yield os.path.join(folder, name)


def declared(path):
    """脚本里声明的名字，或者样式里定义的变量：编译后一定会原样出现在发给页面的模块里。"""
    with open(path, encoding='utf-8') as handle:
        text = handle.read()
    if path.endswith('.css'):
        return sorted(set(re.findall(r'^\s*(--[\w-]+)\s*:', text, re.M)))
    if path.endswith('.vue'):
        match = re.search(r'<script[^>]*>(.*?)</script>', text, re.S)
        if not match:
            return []
        text = match.group(1)
    return sorted(set(DECL.findall(text)))


def served(base, path):
    # 时间戳要用整数：带小数点的话服务器会把小数部分当成文件后缀去解析
    url = base + '/src/' + os.path.relpath(path, SRC).replace(os.sep, '/')
    with urllib.request.urlopen(url + '?t=' + str(int(time.time())), timeout=10) as response:
        return response.read().decode('utf-8')


def sync():
    now = time.time()
    for path in sources():
        os.utime(path, (now, now))
    index = os.path.join(os.path.dirname(HERE), 'index.html')
    if os.path.exists(index):
        os.utime(index, (now, now))
    time.sleep(2)


def verify(base):
    stale = []
    for path in sources():
        try:
            text = served(base, path)
        except Exception as error:  # 某个文件有语法错误时服务器会直接报错，照样算作没同步
            stale.append((path, f'取不到：{error}'))
            continue
        missing = [name for name in declared(path) if name not in text]
        if missing:
            stale.append((path, '、'.join(missing[:6])))
    return stale


def reload(port):
    targets = json.load(urllib.request.urlopen(f'http://127.0.0.1:{port}/json', timeout=5))
    count = 0
    for target in targets:
        if target.get('type') != 'page':
            continue
        ws = websocket.create_connection(target['webSocketDebuggerUrl'], suppress_origin=True)
        ws.send(json.dumps({'id': 1, 'method': 'Page.reload', 'params': {}}))
        ws.recv()
        ws.close()
        count += 1
    return count


def main():
    args = [a for a in sys.argv[1:] if not a.startswith('--')]
    port = int(args[0]) if len(args) > 0 else 9222
    base = args[1] if len(args) > 1 else 'http://localhost:1420'
    sync()
    stale = verify(base)
    for path, why in stale:
        print('没同步：', os.path.relpath(path, os.path.dirname(HERE)), '→', why)
    if '--no-reload' not in sys.argv:
        print(f'刷新了 {reload(port)} 个窗口')
    print('全部前端文件都是最新的' if not stale else f'有 {len(stale)} 个文件和磁盘对不上')
    sys.exit(1 if stale else 0)


if __name__ == '__main__':
    main()
