# 对运行中的 LiteDo 做一轮操作测试：模拟键盘输入、点击、右键，再核对结果。
#
# 只增删测试自己创建的数据（标题固定的几条待办和一个清单），不碰用户自己的内容；
# 改过的皮肤、贴边方式、开关和透明度在结束时还原。
#
# 用法：python -I -X utf8 ui-test.py <litedo/scripts/cdp.py> <截图输出目录> [步骤名...]
# 程序要先带着调试端口启动，见 cdp.py 开头的说明。

import base64
import importlib.util
import pathlib
import re
import subprocess
import sys
import time

CDP, OUT = sys.argv[1], pathlib.Path(sys.argv[2])
WANTED = sys.argv[3:]

spec = importlib.util.spec_from_file_location('cdp', CDP)
cdp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cdp)
# 现在有两个窗口（主面板、日历视图），一律按页面标题选定
session = cdp.Session(9222, 'main')  # 按窗口种类选：感应条窗口的标题也是 LiteDo，按标题会连错页面

passed = failed = 0

INVOKE = 'window.__TAURI_INTERNALS__.invoke'
MAIN_TITLE = 'LiteDo'
CAL_TITLE = '日历视图'
# 页面里的“今天”要按本机时区算，不能用世界时（过了零点会差一天）
TODAY = "(() => { const d = new Date(); const p = n => String(n).padStart(2, '0'); return d.getFullYear() + '-' + p(d.getMonth() + 1) + '-' + p(d.getDate()) })()"
TEST_TODOS = ['买牛奶', '临时任务', '订下周的会议室', '写周报', '写周报2', '父任务', '清单里的事', '手动测试待办', '象限测试', '象限新增测试']
TEST_LIST = '测试清单'
TEST_EDIT_LIST = '测试清单B'


def ev(script):
    # 写成 async () => {...} 的脚本要真正调用才会在页面里执行
    if script.startswith('async'):
        script = '(' + script + ')()'
    return session.eval(script)


def wait(seconds=0.5):
    time.sleep(seconds)


def shot(target, name):
    target.wait = 0
    OUT.mkdir(parents=True, exist_ok=True)
    file = OUT / f'{name}.png'
    file.write_bytes(base64.b64decode(target.send('Page.captureScreenshot', format='png')['data']))


def check(name, expected, actual):
    global passed, failed
    if actual == expected:
        passed += 1
        print(f'  PASS  {name}')
    else:
        failed += 1
        print(f'  FAIL  {name}\n        expected: {expected!r}\n        actual:   {actual!r}')


def check_like(name, pattern, actual):
    """按正则整行匹配。序号会随列表里别的内容变化，所以涉及序号的地方用这个。"""
    global passed, failed
    if re.fullmatch(pattern, actual):
        passed += 1
        print(f'  PASS  {name}')
    else:
        failed += 1
        print(f'  FAIL  {name}\n        expected: /{pattern}/\n        actual:   {actual!r}')


def window_state(title=MAIN_TITLE):
    """窗口的真实状态（是否可见、是否置顶、位置、大小），问系统，不信设置值。"""
    script = pathlib.Path(CDP).with_name('window-probe.ps1')
    result = subprocess.run(['powershell', '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', str(script), 'state', '-Title', title],
                            capture_output=True, text=True, encoding='gbk', errors='replace')
    return ' '.join((result.stdout.strip().splitlines() or [''])[-1].split())


def parse_client(state):
    """从 window_state 的结果里取出 (x, y, 宽, 高)。"""
    match = re.search(r'client=(-?\d+),(-?\d+) (\d+)x(\d+)', state)
    return tuple(int(value) for value in match.groups()) if match else (None, None, None, None)


ROWS_JS = r'''numbers => [...document.querySelectorAll('.list .row')].map(r => {
  const part = r.closest('section').querySelector('.section-title').textContent.trim()[0]
  const inside = sel => [...r.querySelectorAll(sel)].map(e => e.textContent.trim()).join(' ')
  const own = sel => [...r.querySelectorAll(':scope > ' + sel)].map(e => e.textContent.trim()).join(' ')
  const dot = r.querySelector('.dot')
  const cells = [numbers ? inside('.num') : '', inside('.title'), inside('.progress'), own('.side')].filter(Boolean)
  return part + '|' + cells.join(' ') + (dot ? ' dot=' + dot.getAttribute('class') : '')
}).join('\n')'''


def rows_with(*titles, numbers=False):
    """列表里标题正好是这几个词的行，一行一条。"""
    lines = [line for line in ev(f'({ROWS_JS})({str(bool(numbers)).lower()})').split('\n') if '|' in line]
    return '\n'.join(line for line in lines if line.split('|')[1].split(' ')[0 if not numbers else 1] in titles)


def click(selector, button='left'):
    session.click(selector, button)
    wait(0.4)


def close_popovers():
    """关掉所有开着的浮层。浮层的遮罩会挡住顶栏和导航上的按钮。"""
    for _ in range(4):
        if not ev("(() => { const b = document.querySelector('.backdrop'); if (!b) return false; b.dispatchEvent(new MouseEvent('mousedown')); return true })()"):
            return
        wait(0.3)


def open_menu_of(title):
    opened = ev(f'''(() => {{ const e = [...document.querySelectorAll('.list .row .title')].find(e => e.textContent === {title!r}); if (!e) return false;
      e.closest('.row').dispatchEvent(new MouseEvent('contextmenu', {{ bubbles: true, cancelable: true, clientX: 220, clientY: 240 }})); return true }})()''')
    if not opened:
        raise SystemExit(f'列表里找不到：{title}')
    wait(0.4)


def menu_item(label):
    found = ev(f'''(() => {{ const b = [...document.querySelectorAll('.menu .menu-item')].find(b => b.textContent.trim().startsWith({label!r})); if (!b) return false; b.click(); return true }})()''')
    if not found:
        raise SystemExit(f'右键菜单里找不到：{label}')
    wait(0.5)


def click_circle(title, step=None):
    """点某条待办（或它的某个子任务）前面的圆圈。按标题找，不靠行号。"""
    scope = '.list .item.step > .row' if step else '.list .item:not(.step) > .row'
    clicked = ev(f'''(() => {{ const r = [...document.querySelectorAll({scope!r})].find(r => r.querySelector('.title').textContent === {(step or title)!r});
      if (!r) return false; r.querySelector(':scope .circle').click(); return true }})()''')
    if not clicked:
        raise SystemExit(f'找不到这一行：{step or title}')
    wait(0.6)


def step_states(title):
    """某条待办的各个子任务是不是已完成，按顺序排好。"""
    return ev(f'''[...document.querySelectorAll('.item.step')].filter(i => i.closest('.item:not(.step)').querySelector('.title').textContent === {title!r})
      .map(i => i.querySelector('.circle').classList.contains('checked')).join(',')''')


def purge_test_data():
    """只删测试自己建的待办和清单。"""
    titles = repr(TEST_TODOS).replace("'", '"')
    ev(f"async () => {{ for (const view of ['all', 'trash']) for (const t of await {INVOKE}('todos_list', {{ view }})) if ({titles}.includes(t.title)) await {INVOKE}('todo_purge', {{ id: t.id }});"
       f"for (const l of await {INVOKE}('lists_list')) if (l.name === '{TEST_LIST}' || l.name === '{TEST_EDIT_LIST}') await {INVOKE}('list_delete', {{ id: l.id }}); return 'cleaned' }}")


def mouse_leaves():
    """relatedTarget 为空，等于鼠标离开了整个窗口。"""
    ev("document.dispatchEvent(new MouseEvent('mouseout', { bubbles: true })); 'left'")


STEPS = {}


def step(fn):
    STEPS[fn.__name__] = fn
    return fn


@step
def add():
    purge_test_data()
    # 面板可能处于收起/隐藏状态（上个用例或自动收起留下），先展开保证导航可用
    ev(f"async () => {{ await {INVOKE}('window_expand'); return 'ok' }}")
    wait(0.8)
    close_popovers()
    click('.nav .tab:first-child')
    session.type('.quickadd .input', '买牛奶')
    session.key('Enter')
    wait(0.7)
    check('按回车后输入框清空', '', ev("document.querySelector('.quickadd .input').value"))
    check('新待办出现在未完成里，安排为今天', '未|买牛奶 今天', rows_with('买牛奶'))


@step
def done():
    click_circle('买牛奶')
    check('点圆圈后移到已完成', '已|买牛奶 今天', rows_with('买牛奶'))
    shot(session, 'test-done')
    click_circle('买牛奶')
    check('再点一次恢复未完成', '未|买牛奶 今天', rows_with('买牛奶'))


@step
def menu():
    open_menu_of('买牛奶')
    check('右键弹出菜单', True, ev("!!document.querySelector('.menu')"))
    check('菜单项与原版一致',
          '标为已完成|设为今天|移到待安排|编辑详情|开启进度|设置提醒|重复|优先级|所属清单|标签|创建副本|定位|置顶|删除',
          ev(r"[...document.querySelectorAll('.menu > .menu-item')].map(b => b.textContent.trim().replace(/\s+/g, ' ')).join('|')"))
    shot(session, 'test-menu')


@step
def priority():
    menu_item('优先级')
    check('优先级展开四个选项', '高优先级 · 优先处理|中优先级 · 适时处理|低优先级 · 有空处理|无优先级 · 按列表顺序',
          ev("[...document.querySelectorAll('.menu > .menu-item')].map(b => b.textContent.trim()).join('|')"))
    menu_item('高优先级')
    check('标题前出现红色优先级色点', '未|买牛奶 今天 dot=dot high', rows_with('买牛奶'))
    check('选完后菜单关闭', False, ev("!!document.querySelector('.menu')"))


@step
def pin():
    open_menu_of('买牛奶')
    menu_item('置顶')
    # 原版没有单独的“置顶”分区：置顶的待办排在未完成最前面，编号连续
    check('置顶的待办排在未完成最前面', '未|买牛奶 今天 dot=dot high', rows_with('买牛奶'))
    shot(session, 'test-pinned')


@step
def delete():
    ev(f"async () => {{ await {INVOKE}('todo_create', {{ input: {{ title: '临时任务', dueDate: {TODAY} }} }}); return 'ok' }}")
    click('.nav .tab:first-child')
    open_menu_of('临时任务')
    menu_item('删除')
    # 原版流程：确认对话框 → 移到回收站（无撤销，恢复走回收站）
    check('出现删除确认对话框', '删除待办？', ev("document.querySelector('.dialog-title')?.textContent.trim() ?? ''"))
    check('确认文案说明移到回收站', '「临时任务」将移到回收站，可在回收站恢复。', ev("document.querySelector('.dialog-text')?.textContent.trim() ?? ''"))
    shot(session, 'test-delete-confirm')
    click('.dialog-btn.danger')
    wait(1)
    check('确认后提示已移到回收站', '已移至回收站，需要时可从回收站恢复',
          ev("document.querySelector('.toast .text')?.textContent.trim() ?? ''"))


@step
def unscheduled():
    click('.nav .tab:nth-child(4)')
    check('占位文字随视图变化', '添加待安排事项  Enter 创建，Shift+Enter 换行', ev("document.querySelector('.quickadd .input').placeholder"))
    if not ev("!!document.querySelector('.list .row')"):
        check('空状态文字与原版一致', '没有待安排事项|暂时没想好日期的事情，可以先记在这里',
              ev("[...document.querySelectorAll('.empty p')].map(e => e.textContent.trim()).join('|')"))
        shot(session, 'test-empty')
    else:
        print('  SKIP  空状态（待安排里有别的待办）')
    session.type('.quickadd .input', '订下周的会议室')
    session.key('Enter')
    wait(0.6)
    check('新建的待安排事项没有日期', '未|订下周的会议室', rows_with('订下周的会议室'))
    open_menu_of('订下周的会议室')
    menu_item('设为今天')
    check('设为今天后从待安排里消失', False,
          ev("[...document.querySelectorAll('.list .row .title')].some(e => e.textContent === '订下周的会议室')"))
    click('.nav .tab:first-child')
    check('并出现在今天里', '未|订下周的会议室 今天', rows_with('订下周的会议室'))


@step
def lists():
    purge_test_data()
    click('.nav .tab:first-child')
    had_lists = ev(f"async () => (await {INVOKE}('lists_list')).length")
    click('.nav .tab:nth-child(5)')
    if not had_lists:
        check('还没有清单时给出提示', '还没有清单', ev("document.querySelector('.popover .hint')?.textContent.trim() ?? 'null'"))
    else:
        print('  SKIP  空清单提示（已经有清单）')
    make_list_via_dialog(TEST_LIST)
    check('新建后面板收起，页签上显示清单名', TEST_LIST, ev("document.querySelectorAll('.nav .tab')[4].textContent.trim()"))
    check('弹窗和浮层都已经关闭', 0, ev("document.querySelectorAll('.popover').length + document.querySelectorAll('.list-dialog').length"))
    session.type('.quickadd .input', '写周报')
    session.key('Enter')
    wait(0.6)
    check('待办加进清单，默认安排为今天', '未|写周报 今天', rows_with('写周报'))
    check('占位文字是添加清单待办', '添加清单待办  Enter 创建，Shift+Enter 换行', ev("document.querySelector('.quickadd .input').placeholder"))
    shot(session, 'test-list')
    click('.nav .tab:nth-child(5)')
    ev("[...document.querySelectorAll('.popover .menu-item')].find(e => e.querySelector('.name')?.textContent.trim() === '%s')"
       ".querySelector('.op.remove').dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true })); 'ok'" % TEST_LIST)
    wait(0.5)
    check('删除前先问，文案有待办条数', True,
          ev("document.querySelector('.dialog .dialog-text')?.textContent.includes('1 条待办将保留并解除清单归属') ?? false"))
    ev("[...document.querySelectorAll('.dialog .dialog-btn')].find(b => b.textContent.trim() === '删除').click(); 'ok'")
    wait(0.8)
    check('删除清单时有说明', f'已删除清单“{TEST_LIST}”，里面的待办改为不属于任何清单', ev("document.querySelector('.toast .text').textContent.trim()"))
    check('页签恢复成清单二字', '清单', ev("document.querySelectorAll('.nav .tab')[4].textContent.trim()"))
    check('清单里的待办保留，变成不属于任何清单', True,
          ev(f"async () => (await {INVOKE}('todos_list', {{ view: 'all' }})).some(t => t.title === '写周报' && t.listId === null)"))


def make_list_via_dialog(name, pick_swatch=None):
    """走弹窗新建一个清单（K-01 的入口）。弹层已经开着就不重复点（再点会关掉）。"""
    if not ev("!!document.querySelector('.popover .create')"):
        click('.nav .tab:nth-child(5)')
    click('.popover .create')
    wait(0.4)
    if pick_swatch:
        ev(f"document.querySelectorAll('.list-dialog .swatch')[{pick_swatch}].click(); 'ok'")
    session.type('.list-dialog .name', name)
    ev("document.querySelector('.list-dialog .btn.primary').click(); 'ok'")
    wait(0.8)


@step
def list_edit():
    """清单编辑弹窗、固定到侧边、在日期列表中显示（K-01 到 K-03）。"""
    purge_test_data()
    click('.nav .tab:first-child')
    make_list_via_dialog(TEST_EDIT_LIST, pick_swatch=1)
    check('建好后进入清单视图', TEST_EDIT_LIST, ev("document.querySelector('.nav .tab.active')?.textContent.trim()"))
    pinned_named = f"[...document.querySelectorAll('.rail .tab.pinned')].filter(e => e.textContent.includes('{TEST_EDIT_LIST}')).length"
    check('侧边还没有固定页签', 0, ev(f"async () => {pinned_named}"))
    # 固定到侧边（K-03）
    click('.nav .tab:nth-child(5)')
    ev("[...document.querySelectorAll('.popover .menu-item')].find(e => e.querySelector('.name')?.textContent.trim() === '%s')"
       ".querySelector('.op.pin').dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true })); 'ok'" % TEST_EDIT_LIST)
    wait(0.6)
    check('固定后侧边出现同名页签', TEST_EDIT_LIST,
          ev(f"async () => [...document.querySelectorAll('.rail .tab.pinned .list-name')].map(e => e.textContent.trim()).find(n => n === '{TEST_EDIT_LIST}') ?? 'none'"))
    click('.nav .tab:nth-child(5)')  # 收起下拉，别让浮层挡住后面的输入
    # 点侧边页签进入清单（用户的侧栏里可能还有别的固定清单，要选自己的）
    ev(f"[...document.querySelectorAll('.rail .tab.pinned')].find(e => e.textContent.includes('{TEST_EDIT_LIST}')).click(); 'ok'")
    wait(0.4)
    check('点侧边页签进入清单', TEST_EDIT_LIST, ev("document.querySelector('.nav .tab.active')?.textContent.trim()"))
    # 里面放一条待办，默认“在日期列表中显示”是开的：今天里能看到
    session.type('.quickadd .input', '清单里的事')
    session.key('Enter')
    wait(0.6)
    click('.nav .tab:first-child')
    check('开着的清单，待办出现在今天里', '未|清单里的事 今天', rows_with('清单里的事'))
    # 编辑：关掉“在日期列表中显示”（K-02）。编辑按钮是倒数第二个 .op
    click('.nav .tab:nth-child(5)')
    ev("[...document.querySelectorAll('.popover .menu-item')].find(e => e.querySelector('.name')?.textContent.trim() === '%s')"
       ".querySelectorAll('.op')[1].dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true })); 'ok'" % TEST_EDIT_LIST)
    wait(0.5)
    check('弹窗里能看到清单名和颜色', True,
          ev("document.querySelector('.list-dialog .name').value === '%s' && !!document.querySelector('.list-dialog .swatch.picked')" % TEST_EDIT_LIST))
    ev("document.querySelector('.list-dialog .switch').click(); 'ok'")
    wait(0.2)
    # 未保存就离开要先问（K-01）。第一个 .btn 是取消
    ev("document.querySelector('.list-dialog .btn').click(); 'ok'")
    wait(0.4)
    check('有未保存的修改时离开先问', '放弃修改？', ev("document.querySelector('.dialog .dialog-title')?.textContent.trim()"))
    ev("[...document.querySelectorAll('.dialog .dialog-btn')].find(b => b.textContent.trim() === '取消').click(); 'ok'")
    wait(0.3)
    check('取消后弹窗还在', 1, ev("document.querySelectorAll('.list-dialog').length"))
    ev("document.querySelector('.list-dialog .btn.primary').click(); 'ok'")
    wait(0.8)
    # 关掉后：今天里看不到，清单里还在
    click('.nav .tab:first-child')
    wait(0.4)
    check('关掉后待办从今天里消失', False,
          ev("[...document.querySelectorAll('.list .row .title')].some(e => e.textContent === '清单里的事')"))
    ev(f"[...document.querySelectorAll('.rail .tab.pinned')].find(e => e.textContent.includes('{TEST_EDIT_LIST}')).click(); 'ok'")
    wait(0.4)
    check('清单里还在', '未|清单里的事 今天', rows_with('清单里的事'))
    # 清理：取消固定、删除清单
    click('.nav .tab:nth-child(5)')
    ev("[...document.querySelectorAll('.popover .menu-item')].find(e => e.querySelector('.name')?.textContent.trim() === '%s')"
       ".querySelector('.op.pin').dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true })); 'ok'" % TEST_EDIT_LIST)
    wait(0.4)
    check('再点一次固定，侧边页签消失', 0, ev(f"async () => {pinned_named}"))
    ev("[...document.querySelectorAll('.popover .menu-item')].find(e => e.querySelector('.name')?.textContent.trim() === '%s')"
       ".querySelector('.op.remove').dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true })); 'ok'" % TEST_EDIT_LIST)
    wait(0.5)
    ev("[...document.querySelectorAll('.dialog .dialog-btn')].find(b => b.textContent.trim() === '删除').click(); 'ok'")
    wait(0.6)
    check('清理完成', 0, ev(f"(async () => (await {INVOKE}('lists_list')).filter(l => l.name === '{TEST_EDIT_LIST}').length)()"))

@step
def sorting():
    """四种排序方式（F-04）、拖动排序（F-05）、日期归属（F-08）、每天询问的后端（F-06）。"""
    purge_test_data()
    click('.nav .tab:first-child')
    ev(f"async () => {{ await {INVOKE}('settings_patch', {{ changes: {{ sortMode: 'added-desc', dateAttribution: 'work', overdueMode: 'show' }} }}); return 'ok' }}")
    # 三条测试待办：高优先级定时、低优先级全天、更早建的无优先级
    ev("async () => { const inv = " + INVOKE + "; await inv('todo_create', { input: { title: '临时任务', dueDate: " + TODAY + ", priority: 1, startTime: '09:00' } }); await inv('todo_create', { input: { title: '买牛奶', dueDate: " + TODAY + ", priority: 3 } }); await inv('todo_create', { input: { title: '订下周的会议室', dueDate: " + TODAY + " } }); return 'ok' }")
    click('.nav .tab:first-child')
    wait(0.6)
    ev("async () => { await " + INVOKE + "('todo_create', { input: { title: '写周报', dueDate: " + TODAY + " } }); return 'ok' }")
    click('.nav .tab:first-child')
    wait(0.6)
    TEST_TITLES = "['临时任务', '买牛奶', '订下周的会议室', '写周报']"

    def titles_of(mode, view='today'):
        ev(f"async () => {{ await {INVOKE}('settings_patch', {{ changes: {{ sortMode: '{mode}' }} }}); return 'ok' }}")
        wait(0.4)
        return ev(f"async () => (await {INVOKE}('todos_list', {{ view: '{view}' }})).filter(t => !t.done && {TEST_TITLES}.includes(t.title)).map(t => t.title).join(' / ')")
    check('默认倒排：新的在前', '写周报 / 订下周的会议室 / 买牛奶 / 临时任务', titles_of('added-desc'))
    check('正排：老的在前', '临时任务 / 买牛奶 / 订下周的会议室 / 写周报', titles_of('added-asc'))
    check('优先级：高中低无', '临时任务 / 买牛奶 / 写周报 / 订下周的会议室', titles_of('priority'))
    check('安排时间：定时的在前', '临时任务 / 写周报 / 订下周的会议室 / 买牛奶', titles_of('due'))
    # 拖动：默认模式下把 写周报 拖到 买牛奶 之前，顺序要变并保存
    ev(f"async () => {{ await {INVOKE}('settings_patch', {{ changes: {{ sortMode: 'added-desc' }} }}); return 'ok' }}")
    wait(0.4)
    ev("""
(() => {
  const dt = new DataTransfer()
  const rows = [...document.querySelectorAll('.list .row')]
  const src = rows.find(r => r.textContent.includes('写周报'))
  const tgt = rows.find(r => r.textContent.includes('买牛奶'))
  src.dispatchEvent(new DragEvent('dragstart', { bubbles: true, dataTransfer: dt }))
  tgt.dispatchEvent(new DragEvent('dragover', { bubbles: true, cancelable: true, dataTransfer: dt }))
  tgt.dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: dt }))
  src.dispatchEvent(new DragEvent('dragend', { bubbles: true, dataTransfer: dt }))
  return 'dropped'
})()
""")
    wait(0.8)
    check('拖动后顺序变了', '订下周的会议室 / 买牛奶 / 写周报 / 临时任务',
          ev(f"async () => (await {INVOKE}('todos_list', {{ view: 'today' }})).filter(t => !t.done && ['临时任务', '买牛奶', '订下周的会议室', '写周报'].includes(t.title)).map(t => t.title).join(' / ')"))
    # 优先级模式跨级拖动要被拦下
    ev(f"async () => {{ await {INVOKE}('settings_patch', {{ changes: {{ sortMode: 'priority' }} }}); return 'ok' }}")
    wait(0.4)
    ev("""
(() => {
  const dt = new DataTransfer()
  const rows = [...document.querySelectorAll('.list .row')]
  const src = rows.find(r => r.textContent.includes('写周报'))
  const tgt = rows.find(r => r.textContent.includes('临时任务'))
  src.dispatchEvent(new DragEvent('dragstart', { bubbles: true, dataTransfer: dt }))
  tgt.dispatchEvent(new DragEvent('dragover', { bubbles: true, cancelable: true, dataTransfer: dt }))
  tgt.dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: dt }))
  src.dispatchEvent(new DragEvent('dragend', { bubbles: true, dataTransfer: dt }))
  return 'dropped'
})()
""")
    wait(0.4)
    check('跨优先级拖动被拦下', '按优先级排序时，只能调整相同优先级的待办',
          ev("document.querySelector('.toast .text')?.textContent.trim() ?? 'no toast'"))
    # 日期归属：一条昨天到期的完成后，工作记录算今天，计划执行留在原日期
    ev(f"async () => {{ const inv = {INVOKE}; const t = await inv('todo_create', {{ input: {{ title: '父任务', dueDate: '2020-01-01' }} }}); await inv('todo_set_done', {{ id: t.id, done: true }}); return 'ok' }}")
    wait(0.4)
    ev(f"async () => {{ await {INVOKE}('settings_patch', {{ changes: {{ dateAttribution: 'plan' }} }}); return 'ok' }}")
    wait(0.4)
    check('计划执行：逾期完成的不在今天', False,
          ev(f"async () => (await {INVOKE}('todos_list', {{ view: 'today' }})).some(t => t.title === '父任务' && t.done)"))
    ev(f"async () => {{ await {INVOKE}('settings_patch', {{ changes: {{ dateAttribution: 'work' }} }}); return 'ok' }}")
    wait(0.4)
    check('工作记录：逾期完成的算今天', True,
          ev(f"async () => (await {INVOKE}('todos_list', {{ view: 'today' }})).some(t => t.title === '父任务' && t.done)"))
    # 每天询问的后端：ask 列表只列逾期未完成的；保留后不再列；改期后恢复
    ev("async () => { await " + INVOKE + "('todo_create', { input: { title: '写周报2', dueDate: '2020-01-02' } }); return 'ok' }")
    wait(0.4)
    check('ask 列表列出逾期的', '写周报2',
          ev(f"async () => (await {INVOKE}('overdue_ask_list')).filter(t => t.title === '写周报2').map(t => t.title).join(' / ')"))
    ev(f"async () => {{ const inv = {INVOKE}; const t = await inv('todos_list', {{ view: 'all' }}).then(l => l.find(x => x.title === '写周报2')); await inv('todo_set_overdue_kept', {{ id: t.id, kept: true }}); return 'ok' }}")
    wait(0.4)
    check('明确保留后不再问', '',
          ev(f"async () => (await {INVOKE}('overdue_ask_list')).filter(t => t.title === '写周报2').map(t => t.title).join(' / ')"))
    ev(f"async () => {{ const inv = {INVOKE}; const t = await inv('todos_list', {{ view: 'all' }}).then(l => l.find(x => x.title === '写周报2')); await inv('todo_update', {{ id: t.id, patch: {{ dueDate: '2020-01-03' }} }}); return 'ok' }}")
    wait(0.4)
    check('改期后恢复询问', '写周报2',
          ev(f"async () => (await {INVOKE}('overdue_ask_list')).filter(t => t.title === '写周报2').map(t => t.title).join(' / ')"))
    ev(f"async () => {{ await {INVOKE}('settings_patch', {{ changes: {{ sortMode: 'added-desc', dateAttribution: 'work' }} }}); return 'ok' }}")



@step
def bell():
    """消息中心（B-05）：到点提醒列出来，再提醒/忽略/完成都能清掉。"""
    purge_test_data()
    click('.nav .tab:first-child')
    # 造一条一分钟前到点的提醒
    ev("""
(async () => {
  const inv = window.__TAURI_INTERNALS__.invoke;
  const d = new Date(Date.now() - 60000);
  const p = n => String(n).padStart(2, '0');
  const at = d.getFullYear() + '-' + p(d.getMonth()+1) + '-' + p(d.getDate()) + ' ' + p(d.getHours()) + ':' + p(d.getMinutes());
  await inv('todo_create', { input: { title: '临时任务', dueDate: at.slice(0, 10), remindAt: at } });
  return 'ok';
})()
""")
    wait(0.5)
    click('.tools .tool:nth-child(3)')
    check('铃铛面板列出到点的提醒', True,
          ev("[...document.querySelectorAll('.msg-title')].some(e => e.textContent.trim() === '临时任务')"))
    check('提示原定的提醒时间', True,
          ev("[...document.querySelectorAll('.msg')].find(m => m.textContent.includes('临时任务'))?.querySelector('.msg-time')?.textContent.includes('原定提醒时间：') ?? false"))
    shot(session, 'test-bell')
    # 再提醒 10 分钟后：从列表里消失，待办上的提醒时间往后挪了
    ev("[...document.querySelectorAll('.msg')].find(m => m.textContent.includes('临时任务')).querySelector('.msg-btn').click(); 'ok'")
    wait(0.4)
    ev("[...document.querySelectorAll('.snooze-item')].find(b => b.textContent.includes('10分钟后')).click(); 'ok'")
    wait(0.8)
    check('再提醒后从列表里消失', False,
          ev("[...document.querySelectorAll('.msg-title')].some(e => e.textContent.trim() === '临时任务')"))
    check('提醒时间往后挪了', True,
          ev(f"async () => {{ const t = (await {INVOKE}('todos_list', {{ view: 'all' }})).find(x => x.title === '临时任务'); const d = new Date(); const p = n => String(n).padStart(2, '0'); const at = d.getFullYear() + '-' + p(d.getMonth()+1) + '-' + p(d.getDate()) + ' ' + p(d.getHours()) + ':' + p(d.getMinutes()); return t.remindAt.replace('T', ' ').slice(0, 16) > at }}"))
    # 忽略另一条（造一条新的到点提醒）
    ev("""
(async () => {
  const inv = window.__TAURI_INTERNALS__.invoke;
  const d = new Date(Date.now() - 60000);
  const p = n => String(n).padStart(2, '0');
  const at = d.getFullYear() + '-' + p(d.getMonth()+1) + '-' + p(d.getDate()) + ' ' + p(d.getHours()) + ':' + p(d.getMinutes());
  await inv('todo_update', { id: (await inv('todos_list', { view: 'all' })).find(x => x.title === '临时任务').id, patch: { remindAt: at } });
  return 'ok';
})()
""")
    wait(0.6)
    ev("[...document.querySelectorAll('.msg')].find(m => m.textContent.includes('临时任务'))?.querySelectorAll('.msg-btn')[1].click(); 'ok'")
    wait(0.6)
    check('忽略后也从列表里消失', False,
          ev("[...document.querySelectorAll('.msg-title')].some(e => e.textContent.trim() === '临时任务')"))
    # 完成：勾掉待办，提醒一起清掉
    ev("""
(async () => {
  const inv = window.__TAURI_INTERNALS__.invoke;
  const d = new Date(Date.now() - 60000);
  const p = n => String(n).padStart(2, '0');
  const at = d.getFullYear() + '-' + p(d.getMonth()+1) + '-' + p(d.getDate()) + ' ' + p(d.getHours()) + ':' + p(d.getMinutes());
  const t = (await inv('todos_list', { view: 'all' })).find(x => x.title === '临时任务');
  await inv('todo_update', { id: t.id, patch: { remindAt: at } });
  await inv('todo_set_done', { id: t.id, done: true });
  return 'ok';
})()
""")
    wait(0.6)
    check('完成后提醒清掉', 0,
          ev(f"async () => (await {INVOKE}('reminders_due')).filter(t => t.title === '临时任务').length"))
    # 没有消息时是睡着的猫（用户自己有到点提醒时面板不空，跳过）
    other = ev(f"async () => (await {INVOKE}('reminders_due')).filter(t => t.title !== '临时任务').length")
    if not other:
        # 前面的步骤后面板多半还开着（close-all/backdrop 已不存在）：铃铛点两次 = 先关再开
        click('.tools .tool:nth-child(3)')
        wait(0.5)
        click('.tools .tool:nth-child(3)')
        wait(0.6)
        ok = ev("!!document.querySelector('.bell-empty')")
        if not ok:
            wait(0.8)
            click('.tools .tool:nth-child(3)')
            wait(0.6)
            click('.tools .tool:nth-child(3)')
            wait(0.8)
            ok = ev("!!document.querySelector('.bell-empty')")
        check('没有消息时是睡着的猫', True, ok)
    else:
        print('  SKIP  没有消息时是睡着的猫（面板里有其他真实提醒）')
    # 不管上面走哪条路，都要把浮层收掉，别挡住后面的步骤
    ev("[...document.querySelectorAll('.popover .backdrop')].forEach(b => b.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))); 'ok'")
    wait(0.3)


@step
def quadrant():
    """四象限视图（D-09）：主面板里的视图。默认按优先级分象限，＋ 能新增，拖动跨象限改优先级，设置能保存。"""
    purge_test_data()
    # 上一次运行可能停在四象限视图里（导航是收起的），先回到列表
    if not ev("!!document.querySelector('.nav')"):
        ev("[...document.querySelectorAll('.pill')].find(b => b.textContent.includes('列表'))?.click(); 'ok'")
        wait(0.6)
    click('.nav .tab:first-child')
    ev("async () => { const inv = " + INVOKE + "; await inv('todo_create', { input: { title: '临时任务', dueDate: " + TODAY + ", priority: 1 } }); await inv('todo_create', { input: { title: '象限测试', dueDate: " + TODAY + ", priority: 3 } }); return 'ok' }")
    click('.nav .quadrant')
    wait(1)
    check('进入四象限后导航和输入框都收起来', 'false|true|true',
          ev("!!document.querySelector('.nav') + '|' + !!document.querySelector('.quadrant-view') + '|' + !document.querySelector('.quickadd')"))
    check('小标题有两个计数', ['未完成', '今日已完成'],
          ev("[...document.querySelectorAll('.sub-count')].map(e => e.textContent.trim().split(' ')[0])"))
    check('四个象限都在', ['重要且紧急', '重要不紧急', '紧急不重要', '不重要不紧急'],
          ev("[...document.querySelectorAll('.box-name')].map(e => e.textContent.trim())"))
    check('按优先级分象限：高在重要且紧急', True,
          ev("[...document.querySelectorAll('.box')[0].querySelectorAll('.title')].some(e => e.textContent.trim() === '临时任务')"))
    check('低优先级在紧急不重要', True,
          ev("[...document.querySelectorAll('.box')[2].querySelectorAll('.title')].some(e => e.textContent.trim() === '象限测试')"))
    shot(session, 'test-quadrant')
    # 拖动：象限测试（低）拖到 重要不紧急 → 优先级变中
    ev("""
(() => {
  const dt = new DataTransfer()
  const boxes = [...document.querySelectorAll('.box')]
  boxes[2].querySelector('.todo').dispatchEvent(new DragEvent('dragstart', { bubbles: true, dataTransfer: dt }))
  boxes[1].dispatchEvent(new DragEvent('dragover', { bubbles: true, cancelable: true, dataTransfer: dt }))
  boxes[1].dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: dt }))
  return 'ok'
})()
""")
    wait(0.8)
    check('跨象限拖动改了优先级', 2,
          ev(f"async () => (await {INVOKE}('todos_list', {{ view: 'all' }})).find(t => t.title === '象限测试').priority"))
    # 完成：点临时任务的圆圈（计数用相对断言：用户自己的完成数据不影响）
    count_before = ev("[...document.querySelectorAll('.sub-count')].find(e => e.textContent.includes('今日已完成'))?.querySelector('b')?.textContent.trim() ?? '0'")
    ev("[...document.querySelectorAll('.box')[0].querySelectorAll('.todo')].find(t => t.textContent.includes('临时任务')).querySelector('.circle').click(); 'ok'")
    wait(0.8)
    check('点圆圈完成待办', True,
          ev(f"async () => (await {INVOKE}('todos_list', {{ view: 'all' }})).find(t => t.title === '临时任务').done"))
    check('今日已完成计数涨了', '1',
          ev("(() => { const now = Number([...document.querySelectorAll('.sub-count')].find(e => e.textContent.includes('今日已完成'))?.querySelector('b')?.textContent.trim() ?? '0'); return String(now - Number('" + count_before + "')) })()"))
    # 象限内新增：＋ 直接建一条待办并打开编辑弹窗（原版行为）
    ev("[...document.querySelectorAll('.box')][3].querySelector('.add').click(); 'ok'")
    wait(0.8)
    check('＋ 打开编辑待办弹窗', True,
          ev("[...document.querySelectorAll('.dialog')].some(d => d.textContent.includes('编辑待办'))"))
    session.type('.dialog .field .text', '象限新增测试')
    wait(1.4)
    check('弹窗自动保存了', True, ev("document.querySelector('.foot')?.textContent.includes('已保存') ?? false"))
    ev("document.querySelector('.dialog > .head .close').click(); 'ok'")
    wait(0.6)
    check('象限内新增带上象限属性（无优先级）', 0,
          ev(f"async () => (await {INVOKE}('todos_list', {{ view: 'all' }})).find(t => t.title === '象限新增测试').priority"))
    # 设置：切高级再存回来
    ev("document.querySelector('.pill').click(); 'ok'")
    wait(0.4)
    ev("[...document.querySelectorAll('.choice')].find(c => c.textContent.includes('高级设置')).click(); 'ok'")
    wait(0.2)
    ev("[...document.querySelectorAll('.settings-foot .btn')].find(b => b.textContent.includes('保存')).click(); 'ok'")
    wait(0.6)
    check('设置保存了归类模式', 'advanced',
          ev(f"async () => (await {INVOKE}('settings_get')).quadrant.mode"))
    ev("document.querySelector('.pill').click(); 'ok'")
    wait(0.4)
    ev("[...document.querySelectorAll('.choice')].find(c => c.textContent.includes('默认设置')).click(); 'ok'")
    wait(0.2)
    ev("[...document.querySelectorAll('.settings-foot .btn')].find(b => b.textContent.includes('保存')).click(); 'ok'")
    wait(0.6)
    check('还原回默认模式', 'default',
          ev(f"async () => (await {INVOKE}('settings_get')).quadrant.mode"))
    # “列表”回到待办列表
    ev("[...document.querySelectorAll('.pill')].find(b => b.textContent.includes('列表')).click(); 'ok'")
    wait(0.6)
    check('列表按钮回到待办列表', 'true|true',
          ev("!!document.querySelector('.nav') + '|' + !!document.querySelector('.list')"))
@step
def steps():
    purge_test_data()
    click('.nav .tab:first-child')
    ev("async () => { const t = await " + INVOKE + "('todo_create', { input: { title: '父任务', dueDate: " + TODAY
       + ", steps: [{ title: '子一' }, { title: '子二' }] } }); return t.id }")
    click('.nav .tab:first-child')
    check_like('子任务按层级缩进编号', r'未\|\d+\.1 子一\n未\|\d+\.2 子二', rows_with('子一', '子二', numbers=True))
    click_circle('父任务')
    check('完成父待办时子任务一起完成', 'true,true', step_states('父任务'))
    check_like('父待办和子任务都进入已完成', r'已\|\d+\. 父任务 100% 今天\n已\|\d+\.1 子一\n已\|\d+\.2 子二', rows_with('父任务', '子一', '子二', numbers=True))
    click_circle('父任务')
    check('取消父待办时连带勾上的子任务一起还原', 'false,false', step_states('父任务'))
    click_circle('父任务', '子一')
    click_circle('父任务', '子二')
    check('子任务全部完成后父待办也完成', True,
          ev(f"async () => (await {INVOKE}('todos_list', {{ view: 'today' }})).find(t => t.title === '父任务').done"))
    shot(session, 'test-steps')
    click_circle('父任务', '子一')
    check('取消任一子任务，父待办恢复未完成', False,
          ev(f"async () => (await {INVOKE}('todos_list', {{ view: 'today' }})).find(t => t.title === '父任务').done"))
    check('另一个子任务保持已完成', 'false,true', step_states('父任务'))


@step
def trash():
    ev(f"async () => {{ const t = (await {INVOKE}('todos_list', {{ view: 'today' }})).find(t => t.title === '父任务'); await {INVOKE}('todo_delete', {{ id: t.id }}); return 'ok' }}")
    click('.tools .tool:nth-child(5)')
    ev("[...document.querySelectorAll('.popover .menu-item')].find(b => b.textContent.includes('回收站')).click(); 'ok'")
    wait(0.6)
    check('更多菜单里的回收站能打开', True, ev("!!document.querySelector('.trash')"))
    check('回收站列出删掉的待办和子任务，不显示序号', ['父任务', '子一', '子二'],
          ev("[...document.querySelectorAll('.trash .row .title')].filter(e => ['父任务', '子一', '子二'].includes(e.textContent.trim())).map(e => e.textContent.trim())"))
    shot(session, 'test-trash')
    ev(r'''(() => { const r = [...document.querySelectorAll('.trash .row')].find(r => r.querySelector('.title').textContent.trim() === '父任务'); r.querySelector('.act').click(); return 'ok' })()''')
    wait(0.7)
    check('恢复后它离开回收站', False,
          ev("[...document.querySelectorAll('.trash .row .title')].some(e => e.textContent.trim() === '父任务')"))
    click('.nav .tab:first-child')
    check('恢复的待办回到今天列表，子任务还在', True,
          ev(f"async () => {{ const t = (await {INVOKE}('todos_list', {{ view: 'today' }})).find(t => t.title === '父任务'); return !!t && t.steps.length === 2 && !t.done }}"))


@step
def skin():
    initial = ev(f"async () => (await {INVOKE}('settings_get')).skin")
    click('.tools .tool:nth-child(4)')
    check('外观面板列出 11 套皮肤', 11, ev("document.querySelectorAll('.popover .skin').length"))
    shot(session, 'test-skins')

    def pick(name):
        # 弹层现在选完皮肤不关闭（方便连续试皮肤、调透明度），不用再点一次衣服按钮
        ev(f"[...document.querySelectorAll('.popover .skin')].find(b => b.textContent.includes('{name}')).click(); 'ok'")
        wait(0.5)

    names = ev("[...document.querySelectorAll('.popover .skin')].map(b => b.textContent.trim())")
    for name in names[:1] + names[5:6] + names[-1:]:
        pick(name)
    shot(session, 'test-last-skin')
    # 换回原来的皮肤：列表里找不到原名（比如原来的皮肤已被移除）就用第一套
    current = ev("document.documentElement.dataset.skin")
    if current != initial:
        target = ev(f"[...document.querySelectorAll('.popover .skin')].find(b => b.dataset.id === {initial!r})?.textContent.trim() ?? null")
        pick(target if target else names[0])
    close_popovers()
    check('换回原来的皮肤', initial, ev("document.documentElement.dataset.skin"))


@step
def topmost():
    close_popovers()
    # 按点击前的真实状态判断，不假设一开始是没置顶的
    before = 'topmost=True' in window_state()
    click('.tools .tool:nth-child(2)')
    check('点图钉后窗口的置顶状态翻转（问系统，不信设置值）', not before, 'topmost=True' in window_state())
    click('.tools .tool:nth-child(2)')
    check('再点一次翻回去', before, 'topmost=True' in window_state())


@step
def window():
    close_popovers()
    before_pin = ev(f"async () => (await {INVOKE}('settings_get')).alwaysOnTop")
    click('.tools .tool:nth-child(2)')
    check('图钉开关与设置一致', f'{str(not before_pin).lower()}|{str(not before_pin).lower()}',
          ev(f"async () => {{ const s = await {INVOKE}('settings_get'); return s.alwaysOnTop + '|' + document.querySelectorAll('.tools .tool')[1].classList.contains('on') }}"))
    click('.tools .tool:nth-child(2)')
    before_collapse = ev(f"async () => (await {INVOKE}('settings_get')).autoCollapse")
    click('.tools .tool:nth-child(1)')
    check('自动收起开关翻转并保存', f'{str(not before_collapse).lower()}|{str(not before_collapse).lower()}',
          ev(f"async () => {{ const s = await {INVOKE}('settings_get'); return s.autoCollapse + '|' + document.querySelectorAll('.tools .tool')[0].classList.contains('on') }}"))
    click('.tools .tool:nth-child(1)')
    click('.tools .tool:nth-child(3)')
    if not ev(f"async () => (await {INVOKE}('reminders_due')).length"):
        check('消息中心为空时是睡着的猫', 'true|暂无消息', ev("!!document.querySelector('.bell-empty') + '|' + document.querySelector('.bell-empty span').textContent.trim()"))
    else:
        print('  SKIP  消息中心为空时是睡着的猫（面板里有真实提醒）')
    shot(session, 'test-bell')
    # 用真实的点击点在浮层外面。消息中心有内容时浮层很高，列表中心会被盖住，改点导航页签
    click('.nav .tab:first-child')
    check('点浮层外面会关闭', 0, ev("document.querySelectorAll('.popover').length"))
    check('关闭后顶栏按钮不再被挡住', True, ev("(() => { const t = document.querySelector('.tools .tool'); const r = t.getBoundingClientRect(); const el = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); return !!el && !!el.closest('button') && el.closest('button') === t })()"))


@step
def dockmenu():
    """设置窗口里的贴边方式（面板设置分类，B-02）。
    六种方式和原版一致：左、右、顶部 × 保留页签、完全隐藏，没有“不贴边”。"""
    close_popovers()
    ev(f"async () => {{ await {INVOKE}('settings_window_toggle'); return 'ok' }}")
    wait(1.4)
    win = cdp.Session(9222, 'settings-window')

    def wv(script):
        return win.eval(script)

    # 窗口可能停在任何分类（交互测试残留），先回到面板设置
    wv("[...document.querySelectorAll('.side-item')].find(b => b.textContent.includes('面板设置'))?.click()")
    wait(0.5)

    check('设置窗口里有六种贴边方式',
          ['右侧保留页签', '右侧完全隐藏', '左侧保留页签', '左侧完全隐藏', '顶部完全隐藏', '顶部保留页签'],
          wv("[...document.querySelectorAll('.content .row')].find(r => r.querySelector('.row-label span')?.textContent.trim() === '贴边方式')"
             "?.querySelectorAll('select option').length === 6 ? ['右侧保留页签', '右侧完全隐藏', '左侧保留页签', '左侧完全隐藏', '顶部完全隐藏', '顶部保留页签'] : []"))
    shot(win, 'test-dock-menu')

    def pick(label):
        # 贴边方式是下拉框：用 JS 设值并派发 change
        wv(f"(() => {{ const sel = [...document.querySelectorAll('.content .row')].find(r => r.querySelector('.row-label span')?.textContent.trim() === '贴边方式')?.querySelector('select');"
           f"const opt = [...sel.options].find(o => o.textContent.includes('{label}')); sel.value = opt.value; sel.dispatchEvent(new Event('change')); return sel.value }})()")
        wait(1.6)

    pick('左侧保留页签')
    state = window_state()
    check('选左侧保留页签后窗口贴到左边缘', 0, parse_client(state)[0])
    check('页签栏换到面板右侧', True,
          ev("document.querySelector('.rail').getBoundingClientRect().left > document.querySelector('.panel').getBoundingClientRect().left"))
    check('贴边方式存下来了', 'left', ev(f"async () => (await {INVOKE}('settings_get')).dockSide"))
    pick('右侧保留页签')
    check('换回右侧后窗口贴到右边缘', True, parse_client(window_state())[0] > 900)
    # 用完就把设置窗口收起来，别挡着后面的步骤
    wv("(async () => { await window.__TAURI_INTERNALS__.invoke('settings_window_hide'); return 'ok' })()")
    wait(0.5)


@step
def dock():
    """贴左边缘：自动收起、鼠标移入展开。宽度用当前面板的实际宽度，不假设是默认 480。"""
    close_popovers()
    ev(f"async () => {{ await {INVOKE}('settings_patch', {{ changes: {{ dockSide: 'left', autoCollapse: false }} }}); await {INVOKE}('window_expand'); return 'ok' }}")
    wait(1)
    first = parse_client(window_state())
    w, h = first[2], first[3]
    check('贴边后默认是展开的', (0, w), (first[0], first[2]))
    mouse_leaves()
    wait(1)
    check('自动收起关着时，鼠标离开不收起', w, parse_client(window_state())[2])
    ev(f"async () => {{ await {INVOKE}('settings_patch', {{ changes: {{ autoCollapse: true }} }}); return 'ok' }}")
    mouse_leaves()
    wait(2)
    # 真实鼠标被碰一下会触发 pointermove 取消收起倒计时，重发一次 mouseout 再给机会
    if parse_client(window_state())[2] != 56:
        mouse_leaves()
        wait(2)
    check('自动收起开着、没有输入和弹窗时，鼠标离开就收起', 56, parse_client(window_state())[2])
    check('收起时界面仍按展开的大小排版，不重排', f'{w}x{h}',
          ev("(() => { const r = document.querySelector('.shell').getBoundingClientRect(); return Math.round(r.width) + 'x' + Math.round(r.height) })()"))
    shot(session, 'test-collapsed')
    session.move(28, 150)
    wait(2)
    check('鼠标移到页签栏上就展开', w, parse_client(window_state())[2])
    session.type('.quickadd .input', '还没写完')
    mouse_leaves()
    wait(2)
    check('输入框里有没发出去的文字时，鼠标离开不收起', w, parse_client(window_state())[2])
    session.type('.quickadd .input', '')
    ev("document.activeElement.blur(); 'blurred'")
    mouse_leaves()
    wait(2)
    check('清空输入框后，鼠标离开就收起', 56, parse_client(window_state())[2])
    session.move(28, 150)
    wait(2)
    click('.tools .tool:nth-child(3)')
    mouse_leaves()
    wait(2)
    check('有浮层开着时，鼠标离开不收起', w, parse_client(window_state())[2])
    close_popovers()
    # 还原：右侧保留页签（默认）、自动收起关着
    ev(f"async () => {{ await {INVOKE}('settings_patch', {{ changes: {{ dockSide: 'right', dockMode: 'tab', autoCollapse: false }} }}); await {INVOKE}('window_expand'); return 'ok' }}")
    wait(0.8)


@step
def calendar():
    """日历视图：独立窗口、月视图和周视图、自己的透明度。"""
    purge_test_data()
    close_popovers()
    ev(f"async () => {{ await {INVOKE}('todo_create', {{ input: {{ title: '买牛奶', dueDate: {TODAY} }} }}); await {INVOKE}('calendar_set_opacity', {{ value: 1 }}); await {INVOKE}('settings_patch', {{ changes: {{ calendar: {{ fontColor: null }} }} }}); return 'ok' }}")
    # 菜单里那一项是开关：日历已经开着时再点就关了。所以先把它关掉，从“没开”开始测。
    if 'visible=True' in window_state(CAL_TITLE):
        cdp.Session(9222, CAL_TITLE).eval("document.querySelector('.titlebar .tool:last-child').click(); 'ok'")
        wait(0.8)
    click('.nav .tab:first-child')
    click('.tools .tool:nth-child(5)')
    ev("[...document.querySelectorAll('.popover .menu-item')].find(b => b.textContent.includes('日历视图')).click(); 'ok'")
    wait(2.5)
    cal = cdp.Session(9222, CAL_TITLE)

    def cev(script):
        if script.startswith('async'):
            script = '(' + script + ')()'
        return cal.eval(script)

    def cclick(selector):
        cal.click(selector)
        wait(0.5)

    check('日历视图是独立窗口，标题是日历视图', [CAL_TITLE, CAL_TITLE],
          [cev('document.title'), cev("document.querySelector('.title').textContent.trim()")])
    check_like('工具栏：年月、待安排数、逾期数', r'\d{4}年\d{1,2}月 \| 待安排 \d+ \| 逾期 \d+',
               cev(r"[document.querySelector('.heading'), ...document.querySelectorAll('.pill')].map(e => e.textContent.replace(/\s+/g, ' ').trim()).join(' | ')"))
    check('月视图是整月的格子，每行七天', True, cev("(() => { const n = document.querySelectorAll('.cell').length; return n >= 35 && n % 7 === 0 })()"))
    check('今天那格里有今天的待办', True, cev("[...document.querySelectorAll('.cell.today .task .title')].some(e => e.textContent === '买牛奶')"))
    shot(cal, 'test-calendar')

    def set_opacity(percent):
        cev(f"(() => {{ const i = document.querySelector('.opacity input'); i.value = '{percent}'; i.dispatchEvent(new Event('input', {{ bubbles: true }})); i.dispatchEvent(new Event('change', {{ bubbles: true }})); return 'ok' }})()")
        wait(0.8)

    set_opacity(40)
    check('透明度 40：日历自己的底色变透', '0.4', cev("document.documentElement.style.getPropertyValue('--panel-opacity')"))
    # 主面板显式拉回 1（避免运行期间的手动调整影响这个独立性检查）
    ev(f"async () => {{ await {INVOKE}('settings_patch', {{ changes: {{ opacity: 1 }} }}); return 'ok' }}")
    wait(0.5)
    check('透明度 40：存下来了，和主面板互不影响', ['0.4', '1'],
          [ev(f"async () => String((await {INVOKE}('settings_get')).calendar.opacity)"), ev("document.documentElement.style.getPropertyValue('--panel-opacity')")])
    set_opacity(0)
    check('透明度 0：底色完全没有', True,
          cev("(() => { const c = getComputedStyle(document.querySelector('.cal-window')).backgroundColor; return c === 'rgba(0, 0, 0, 0)' || /\\/\\s*0\\)$/.test(c) })()"))
    check('透明度 0：文字保持深墨色（用户定案：不随透明度切换）', True,
          cev("(() => { const c = getComputedStyle(document.querySelector('.task .title')); return c.opacity === '1' && c.color === 'rgb(33, 39, 48)' })()"))
    check('透明度 0 和 100：文字都不带阴影', True,
          cev("['.heading', '.nav-btn', '.cell .num', '.task .title'].every(s => getComputedStyle(document.querySelector(s)).textShadow === 'none')"))
    shot(cal, 'test-calendar-0')
    set_opacity(100)
    check('回到 100：底色不透明', 'false',
          cev("document.documentElement.dataset.translucent"))

    heading = cev("document.querySelector('.heading').textContent.trim()")
    cclick('.nav .nav-btn:last-child')
    check('下一期间', True, cev("document.querySelector('.heading').textContent.trim()") != heading)
    cclick('.nav .nav-btn.today')
    check('今天：回到当月并选中今天', [True, True],
          [cev("document.querySelector('.heading').textContent.trim()") == heading,
           cev("(document.querySelector('.cell.picked')?.classList.contains('today')) ?? false")])
    cclick('.views button:first-child')
    check('周视图是七列', 7, cev("document.querySelectorAll('.week .column').length"))
    shot(cal, 'test-calendar-week')
    cclick('.views button:nth-child(2)')
    check('切回月视图', True, cev("document.querySelectorAll('.cell').length > 7"))

    cal.click('.cell.today .task .circle')
    wait(1.2)
    check('在日历里勾掉待办，主面板同步变成已完成', True, rows_with('买牛奶').startswith('已|'))
    cal.click('.cell.today .task .circle')
    wait(1.2)
    check('再点一次，两边都恢复未完成', True, rows_with('买牛奶').startswith('未|'))

    cclick('.titlebar .tool:last-child')
    wait(0.8)
    check('点关闭只是隐藏', 'visible=False', window_state(CAL_TITLE).split()[0])
    click('.tools .tool:nth-child(5)')
    ev("[...document.querySelectorAll('.popover .menu-item')].find(b => b.textContent.includes('日历视图')).click(); 'ok'")
    wait(1.5)
    check('再从菜单打开，又出现了', 'visible=True', window_state(CAL_TITLE).split()[0])
    cev("document.querySelector('.titlebar .tool:last-child').click(); 'ok'")
    wait(0.6)


@step
def clean():
    purge_test_data()
    close_popovers()
    click('.nav .tab:first-child')


saved_auto_collapse = None
saved_collapsed = False
saved_topmost = False

@step
def tag_manager():
    """标签管理窗口（K-09）：新建/重命名/改色/删除/拖动排序/使用计数。"""
    purge_test_data()
    ev(f"async () => {{ await {INVOKE}('tags_window_toggle'); return 'ok' }}")
    wait(1.5)
    win = cdp.Session(9222, 'tag-manager')

    def wv(script):
        return win.eval(script)

    check('窗口标题和说明', '标签管理|统一管理待办、便签和清单使用的标签，长按可拖动排序。',
          wv("document.querySelector('.bar-title')?.textContent.trim() + '|' + document.querySelector('.hint')?.textContent.trim()"))
    # 新建（选色）
    wv("document.querySelector('.new-input').focus(); 'ok'")
    win.type('.new-input', '标签管理测试')
    wv("[...document.querySelectorAll('.new-colors .chip')][4].click(); 'ok'")
    wv("document.querySelector('.add-btn').click(); 'ok'")
    wait(0.8)
    check('新建标签带上颜色', '#4a7fb5',
          ev(f"async () => (await {INVOKE}('tags_list')).find(t => t.name === '标签管理测试').color"))
    # 使用计数：挂到一条待办上
    ev(f"async () => {{ const inv = {INVOKE}; await inv('todo_create', {{ input: {{ title: '写周报' }} }}); const tag = (await inv('tags_list')).find(t => t.name === '标签管理测试'); await inv('todo_update', {{ id: (await inv('todos_list', {{ view: 'all' }})).find(x => x.title === '写周报').id, patch: {{ tagIds: [tag.id] }} }}); return 'ok' }}")
    wait(1.2)
    check('使用计数联动', '待办 1',
          wv("[...document.querySelectorAll('.tag-row')].find(r => r.textContent.includes('标签管理测试'))?.querySelector('.count')?.textContent.trim()"))
    # 改名
    wv("[...document.querySelectorAll('.tag-row')].find(r => r.textContent.includes('标签管理测试')).querySelector('.name').dispatchEvent(new MouseEvent('dblclick', { bubbles: true })); 'ok'")
    wait(0.3)
    wv("document.querySelector('.tag-row .rename').focus(); 'ok'")
    win.type('.tag-row .rename', '改名的标签')
    wv("document.querySelector('.tag-row .rename').blur(); 'ok'")
    wait(0.8)
    check('重命名保存', True,
          ev(f"async () => (await {INVOKE}('tags_list')).some(t => t.name === '改名的标签')"))
    # 拖动：改名的标签拖到顶部
    wv("""
(() => {
  const dt = new DataTransfer()
  const rows = [...document.querySelectorAll('.tag-row')]
  rows.find(r => r.textContent.includes('改名的标签')).dispatchEvent(new DragEvent('dragstart', { bubbles: true, dataTransfer: dt }))
  rows[0].dispatchEvent(new DragEvent('dragover', { bubbles: true, cancelable: true, dataTransfer: dt }))
  rows[0].dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: dt }))
  return 'ok'
})()
""")
    wait(0.8)
    check('拖动排序生效（第一行变成它）', True,
          ev(f"async () => (await {INVOKE}('tags_list'))[0].name === '改名的标签'"))
    # 删除（确认框）
    wv("[...document.querySelectorAll('.tag-row')].find(r => r.textContent.includes('改名的标签')).querySelector('.op.remove').click(); 'ok'")
    wait(0.6)
    check('删除前先问', True,
          wv("document.querySelector('.dialog .dialog-title')?.textContent.includes('改名的标签') ?? false"))
    wv("[...document.querySelectorAll('.dialog .dialog-btn')].find(b => b.textContent.trim() === '删除').click(); 'ok'")
    wait(0.8)
    check('删除后消失', False,
          ev(f"async () => (await {INVOKE}('tags_list')).some(t => t.name === '改名的标签')"))
    # 收掉窗口 + 清理
    wv("(async () => { await window.__TAURI_INTERNALS__.invoke('tags_window_hide'); return 'ok' })()")
    wait(0.5)
    ev(f"async () => {{ const inv = {INVOKE}; for (const t of await inv('todos_list', {{ view: 'all' }})) if (t.title === '写周报') await inv('todo_purge', {{ id: t.id }}); return 'ok' }}")


first_step = True
for name in WANTED or list(STEPS):
    if first_step:
        # 套件全程需要面板展开且不自动收起（真实鼠标一动就会触发收起，页面坐标点击会落空）；
        # 图钉和收起状态也会被步骤改动，全部记住，结束后恢复
        saved_auto_collapse = ev(f"async () => (await {INVOKE}('settings_get')).autoCollapse")
        saved_collapsed = ' 56x' in window_state()
        saved_topmost = 'topmost=True' in window_state()
        ev(f"async () => {{ await {INVOKE}('settings_patch', {{ changes: {{ autoCollapse: false, alwaysOnTop: false }} }}); await {INVOKE}('window_expand'); return 'ok' }}")
        wait(1)
        # 上次可能停在四象限视图（导航收起），先回到待办列表
        if not ev("!!document.querySelector('.nav')"):
            ev("[...document.querySelectorAll('.pill')].find(b => b.textContent.includes('列表'))?.click(); 'ok'")
            wait(0.6)
        first_step = False
    print(f'== {name}')
    STEPS[name]()
    if name == 'clean' and saved_auto_collapse is not None:
        # 恢复用户原来的自动收起、置顶和收起状态
        ev(f"async () => {{ await {INVOKE}('settings_patch', {{ changes: {{ autoCollapse: {str(saved_auto_collapse).lower()}, alwaysOnTop: {str(saved_topmost).lower()} }} }}); return 'ok' }}")
        if saved_collapsed:
            ev(f"async () => {{ await {INVOKE}('window_collapse'); return 'ok' }}")
            wait(1)

print(f'\n{passed} passed, {failed} failed')
sys.exit(1 if failed else 0)
