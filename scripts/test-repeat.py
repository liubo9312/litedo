"""E-05 回归：重复待办的逐日展开、逐日完成、周/月视图出现。用法: python -I scripts/test-repeat.py"""
import json
import sys
import time
import urllib.request

sys.path.insert(0, 'scripts')
import websocket

INV = 'window.__TAURI_INTERNALS__.invoke'


def eval_target(ws_url, expr):
    ws = websocket.create_connection(ws_url, timeout=15)
    ws.send(json.dumps({'id': 1, 'method': 'Runtime.evaluate', 'params': {'expression': expr, 'returnByValue': True, 'awaitPromise': True}}))
    while True:
        msg = json.loads(ws.recv())
        if msg.get('id') == 1:
            ws.close()
            return msg['result'].get('result', {}).get('value')


def targets():
    return [p for p in json.load(urllib.request.urlopen('http://127.0.0.1:9222/json')) if p.get('type') == 'page']


time.sleep(4)
main = next(p for p in targets() if eval_target(p['webSocketDebuggerUrl'], "!!document.querySelector('.nav .tab')") is True)
w = main['webSocketDebuggerUrl']

# 0. 清理旧测试数据
eval_target(w, f"(async () => {{ for (const t of await {INV}('todos_list', {{ view: 'all' }})) if (t.title == '重复测试-每天') await {INV}('todo_purge', {{ id: t.id }}); return 1 }})()")

# 1. 建一条每天重复的待办，安排在今天（2026-11-26 周四）
created = eval_target(w, f"(async () => {{ return await {INV}('todo_create', {{ input: {{ title: '重复测试-每天', dueDate: '2026-11-26', repeatRule: 'daily' }} }}) }})()")
rid = created.get('id') if isinstance(created, dict) else None
print('创建:', rid is not None)

# 2. 日历范围查询（11 月整月）：应展开出 11-26..11-30 的多天实例
cal = eval_target(w, f"(async () => {{ return await {INV}('todos_range', {{ start: '2026-11-24', end: '2026-11-30' }}) }})()")
days = sorted({t['dueDate'] for t in cal if t['title'] == '重复测试-每天'})
print('展开的日期:', days)

# 3. 完成今天那次（带出现日期）
print('完成今天:', eval_target(w, f"(async () => {{ await {INV}('todo_set_done', {{ id: '{rid}', done: true, day: '2026-11-26' }}); return 1 }})()"))
time.sleep(0.8)
cal2 = eval_target(w, f"(async () => {{ return await {INV}('todos_range', {{ start: '2026-11-24', end: '2026-11-30' }}) }})()")
state = {t['dueDate']: t['done'] for t in cal2 if t['title'] == '重复测试-每天'}
print('完成状态(26 应 true、27 应 false):', {k: state.get(k) for k in ('2026-11-26', '2026-11-27', '2026-11-28')})

# 4. 今天视图：重复测试应出现且已完成
today_list = eval_target(w, f"(async () => {{ return await {INV}('todos_list', {{ view: 'today' }}) }})()")
today_rows = [t for t in today_list if t['title'] == '重复测试-每天']
print('今天视图条数(应1，已完成):', len(today_rows), today_rows[0]['done'] if today_rows else '-')

# 5. 本周视图：周四到周日多次出现
week = eval_target(w, f"(async () => {{ return await {INV}('todos_list', {{ view: 'week' }}) }})()")
week_days = sorted({t['dueDate'] for t in week if t['title'] == '重复测试-每天'})
print('本周出现日期:', week_days)

# 6. 取消完成
eval_target(w, f"(async () => {{ await {INV}('todo_set_done', {{ id: '{rid}', done: false, day: '2026-11-26' }}); return 1 }})()")
time.sleep(0.8)
cal3 = eval_target(w, f"(async () => {{ return await {INV}('todos_range', {{ start: '2026-11-24', end: '2026-11-30' }}) }})()")
print('取消后 26 日 done:', [t['done'] for t in cal3 if t['title'] == '重复测试-每天' and t['dueDate'] == '2026-11-26'])

# 7. 清理
print('清理:', eval_target(w, f"(async () => {{ await {INV}('todo_purge', {{ id: '{rid}' }}); return 1 }})()"))

# 8. 自定义规则（J-02）：每周一三五，2026-11-24..12-05 范围（11-24 周一、11-26 周三、11-27 周五、11-30 周一、12-02 周三、12-04 周五）
rule = json.dumps({'kind': 'custom', 'mode': 'weekday', 'weekdays': [1, 3, 5], 'start': '2026-11-24', 'end': '2026-12-05'})
js_create = ("(async () => { const t = await " + INV + "('todo_create', { input: { title: '重复测试-自定义', dueDate: '2026-11-25', repeatRule: __RULE__ } });"
             " return t ? t.id : ('err ' + JSON.stringify(t)) })()").replace('__RULE__', 'JSON.stringify(' + rule + ')')
r2 = eval_target(w, js_create)
print('自定义创建:', r2)
rng = eval_target(w, ("(async () => { const l = await " + INV + "('todos_range', { start: '2026-11-24', end: '2026-12-08' });"
                " return JSON.stringify(l.filter(t => t.id === '" + r2 + "').map(t => t.dueDate)) })()"))
print('自定义展开(应 6 天):', rng)
print('清理自定义:', eval_target(w, "(async () => { await " + INV + "('todo_purge', { id: '" + r2 + "' }); return 1 })()"))
print('done')
