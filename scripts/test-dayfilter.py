"""显示日筛选回归：面板、四种方式、保留开关、周视图列数、持久化。用法: python -I scripts/test-dayfilter.py"""
import base64
import sys
import time

sys.path.insert(0, 'scripts')
from cdp import Session

INV = 'window.__TAURI_INTERNALS__.invoke'

# 日期按"今天"推：周六是保留开关的试验田
TODAY = time.strftime('%Y-%m-%d')
SAT = time.strftime('%Y-%m-%d', time.localtime(time.time() + (5 - time.localtime().tm_wday) % 7 * 86400))
SUN = time.strftime('%Y-%m-%d', time.localtime(time.time() + (6 - time.localtime().tm_wday) % 7 * 86400))
MON = time.strftime('%Y-%m-%d', time.localtime(time.time() - time.localtime().tm_wday * 86400))

s = Session(9222, 'main')
s.eval(f"(async () => {{ await {INV}('calendar_toggle'); return 'ok' }})()")
time.sleep(2)
cal = Session(9222, 'calendar')
cal.send('Page.reload', ignoreCache=True)
time.sleep(2.5)

# 测试数据：周六一条待办（验证保留开关）
cal.eval(f"(async () => {{ await {INV}('todo_create', {{ input: {{ title: '显示日-休', dueDate: '{SAT}' }} }}); return 'ok' }})()")
time.sleep(1)


def ghost(day):
    """月视图里这天是不是占位格（隐藏格）"""
    return cal.eval(f"document.querySelector('.grid .cell[data-day=\"{day}\"]').classList.contains('ghost')")


# 1. 打开显示日面板并截图
cal.eval("document.querySelector('.day-btn').click()")
time.sleep(0.6)
print('面板打开:', cal.eval("!!document.querySelector('.day-pop')"))
print('选项数:', cal.eval("document.querySelectorAll('.day-opt').length"))
d = cal.send('Page.captureScreenshot', format='png')['data']
open('../shots-litedo/day-panel.png', 'wb').write(base64.b64decode(d))

# 2. 工作日：周六变成占位格，但有待办的周六要保留（保留开关默认开）
cal.eval("[...document.querySelectorAll('.day-opt')].find(b => b.textContent.includes('工作日')).click()")
time.sleep(0.8)
print('工作日-周六保留(非ghost):', not ghost(SAT))
print('工作日-周日隐藏(ghost):', ghost(SUN))

# 3. 关掉保留开关：有安排的周六也藏
cal.eval("document.querySelector('.switch').click()")
time.sleep(0.6)
print('关保留后-周六ghost:', ghost(SAT))
cal.eval("document.querySelector('.switch').click()")
time.sleep(0.6)

# 4. 自定义星期：只勾周一
cal.eval("[...document.querySelectorAll('.day-opt')].find(b => b.textContent.includes('自定义星期')).click()")
time.sleep(0.5)
print('星期块显示:', cal.eval("document.querySelectorAll('.week-chip').length"))
cal.eval("[...document.querySelectorAll('.week-chip')][0].click()")
time.sleep(0.8)
print('自定义仅周一-周一显示:', not ghost(MON))
print('自定义仅周一-周六ghost:', ghost(SAT))

# 5. 休息日：周六周日显示、周一隐藏
cal.eval("[...document.querySelectorAll('.day-opt')].find(b => b.textContent.includes('休息日')).click()")
time.sleep(0.5)
cal.eval("[...document.querySelectorAll('.views button')].find(b => b.textContent.includes('周视图')).click()")
time.sleep(0.8)
cols = cal.eval("document.querySelectorAll('.week .column').length")
print('休息日-周视图含周六:', cal.eval(f"!!document.querySelector('.week .column[data-day=\"{SAT}\"]')"))
print('休息日-周视图含周一:', cal.eval(f"!!document.querySelector('.week .column[data-day=\"{MON}\"]')"), '(列数', cols, '，含保留的日子时 >2 正常)')

# 6. 重置回到全部日期
cal.eval("document.querySelector('.day-reset').click()")
time.sleep(0.6)
print('重置后列数:', cal.eval("document.querySelectorAll('.week .column').length"))
print('重置后读回:', cal.eval(f"(async () => {{ const st = await {INV}('settings_get'); return st.calendar.dayMode + '/' + st.calendar.keepScheduled }})()"))

# 7. 持久化：重载后设置还在
cal.send('Page.reload', ignoreCache=True)
time.sleep(2.5)
print('重载后读回:', cal.eval(f"(async () => {{ const st = await {INV}('settings_get'); return st.calendar.dayMode }})()"))
cal.eval("[...document.querySelectorAll('.views button')].find(b => b.textContent.includes('月视图')).click()")
cal.eval("document.querySelector('.day-btn').click() && document.querySelector('.day-btn').click()")
time.sleep(0.5)

# 清理测试数据
n = cal.eval("(async () => { const inv = window.__TAURI_INTERNALS__.invoke; let k = 0; for (const t of await inv('todos_list', { view: 'all' })) if (t.title === '显示日-休') { await inv('todo_purge', { id: t.id }); k++ } return k })()")
print('清理:', n)
print('done')
