"""E-10 标题文字格式：TodoRow 富文本渲染 + 右键格式菜单；对话框纯文本兼容；其他视图剥标签。"""
import re

# ---------- TodoRow.vue ----------
p = 'src/components/TodoRow.vue'
s = open(p, encoding='utf-8').read()

old = "import { dueLabel, isOverdue, timeOf } from '../lib/date'"
new = "import { dueLabel, isOverdue, timeOf } from '../lib/date'\nimport { renderTitle, sanitizeTitleHtml, titleToPlain } from '../lib/titleFormat'"
assert old in s, 'TodoRow import'
s = s.replace(old, new, 1)

# 格式菜单逻辑（放在 fmtMenu 相关区域，加在 script 末尾附近 —— 找 onTitleContextmenu 插入点：函数挂到组件任意位置都行）
anchor = 'const todos = useTodos()'
fmt_code = """const todos = useTodos()

// ---- E-10 标题文字格式：选中标题里的文字 → 右键 → 加粗/倾斜/下划线/颜色 ----
const fmtMenu = ref<{ x: number; y: number; todo: Todo } | null>(null)
let titleEl: HTMLElement | null = null

function onTitleContextmenu(event: MouseEvent, todo: Todo) {
  const el = event.currentTarget as HTMLElement
  const sel = window.getSelection()
  if (!sel || sel.isCollapsed || !el.contains(sel.anchorNode)) return // 没选中文字 → 走行菜单
  event.preventDefault()
  event.stopPropagation()
  titleEl = el
  fmtMenu.value = { x: event.clientX, y: event.clientY, todo }
}

function closeFmtMenu() {
  fmtMenu.value = null
  titleEl = null
}

function applyTitleFormat(tag: 'b' | 'i' | 'u' | 'span', color?: string) {
  const fm = fmtMenu.value
  if (!fm || !titleEl) return closeFmtMenu()
  const sel = window.getSelection()
  if (!sel || sel.rangeCount === 0 || sel.isCollapsed) return closeFmtMenu()
  const range = sel.getRangeAt(0)
  const el = document.createElement(tag)
  if (tag === 'span' && color) el.style.color = color
  try {
    el.appendChild(range.extractContents())
    range.insertNode(el)
  } catch {
    return closeFmtMenu()
  }
  // 标题整体清洗后保存
  const clean = sanitizeTitleHtml(titleEl.innerHTML)
  fmtMenu.todo.title = clean
  closeFmtMenu()
  window.getSelection()?.removeAllRanges()
  void api.todos.update(fm.todo.id, { title: clean })
}"""
assert anchor in s, 'todos anchor'
s = s.replace(anchor, fmt_code, 1)

# 模板：标题富文本 + 右键 + 纯文本提示
old = '''        <span class="title" :title="todo.title" @dblclick="ui.openEditor(todo, rootId ?? undefined)">{{ todo.title }}</span>'''
new = '''        <span class="title" :title="titleToPlain(todo.title)" @dblclick="ui.openEditor(todo, rootId ?? undefined)" @contextmenu="onTitleContextmenu($event, todo)" v-html="renderTitle(todo.title)" />'''
assert old in s, 'title span anchor'
s = s.replace(old, new, 1)

# 菜单标记：挂在模板根尾（TodoRow 根元素内）——找 </template> 前最后一个闭合，插到根元素内尾部
# TodoRow 模板根是 <div class="row"...>；把菜单插到模板最外层根内：找 `  </div>\n</template>` 模式
m = re.search(r'\n  </div>\n</template>', s)
assert m, 'template tail anchor'
s = s[:m.start()] + '''
    <!-- E-10 标题格式菜单 -->
    <div v-if="fmtMenu" class="fmt-menu" :style="{ left: `${fmtMenu.x}px`, top: `${fmtMenu.y}px` }" @mousedown.prevent @contextmenu.prevent.stop>
      <button @click="applyTitleFormat('b')"><b>B</b> 加粗</button>
      <button @click="applyTitleFormat('i')"><i>I</i> 倾斜</button>
      <button @click="applyTitleFormat('u')"><u>U</u> 下划线</button>
      <div class="fmt-colors">
        <button v-for="c in ['#d4552e', '#d4a843', '#4a7fb5', '#3f8f8a', '#c9b6f2', '#212730']" :key="c" class="fmt-sw" :style="{ background: c }" :title="c" @click="applyTitleFormat('span', c)" />
      </div>
    </div>
  </div>
</template>''' + s[m.end():]

# CSS：加在样式尾部
s = s.rstrip()
tail_anchor = '</style>'
css = """
/* E-10 标题格式菜单 */
.fmt-menu {
  position: fixed;
  z-index: 90;
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 4px;
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 6px 18px rgba(0, 0, 0, 0.16);
}

.fmt-menu button {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  height: 24px;
  padding: 0 8px;
  border: 0;
  border-radius: calc(5px * var(--scale));
  background: transparent;
  color: var(--text-2);
  font-size: 11.5px;
}

.fmt-menu button:hover {
  background: var(--hover);
  color: var(--text-1);
}

.fmt-colors {
  display: flex;
  gap: 3px;
  margin-left: 4px;
  padding-left: 6px;
  border-left: 1px solid var(--line);
}

.fmt-sw {
  width: 16px;
  height: 16px;
  border: 1px solid var(--line-strong);
  border-radius: 3px;
}
</style>"""
s = s[: s.rfind(tail_anchor)] + css
open(p, 'w', encoding='utf-8').write(s)

# ---------- TodoEditDialog.vue：打开时转纯文本，未改动则保留富文本 ----------
p = 'src/components/TodoEditDialog.vue'
s = open(p, encoding='utf-8').read()
old = "const todo = ref<Todo>(JSON.parse(JSON.stringify(props.todo)))"
new = """const todo = ref<Todo>(JSON.parse(JSON.stringify(props.todo)))
// E-10：标题带格式时，编辑框里显示纯文本；没动过文字就保留原格式
let rawTitleHtml = todo.value.title
todo.value.title = titleToPlain(todo.value.title)"""
assert old in s, 'dialog todo init'
s = s.replace(old, new, 1)

old = "import { useUi } from '../stores/ui'"
ui_m = re.search(r"import \{ useUi \} from '\.\./stores/ui'", s)
if ui_m:
    s = s.replace(ui_m.group(0), ui_m.group(0) + "\nimport { titleToPlain } from '../lib/titleFormat'", 1)
else:
    anchor2 = "import Icon from './Icon.vue'"
    assert anchor2 in s, 'dialog import anchor'
    s = s.replace(anchor2, anchor2 + "\nimport { titleToPlain } from '../lib/titleFormat'", 1)

# saveNow：未改动标题文字 → 恢复富文本
old = """    const fresh = await api.todos.update(todo.value.id, {
      title: todo.value.title,"""
new = """    // 标题文字没变 → 保留原格式（E-10）
    if (titleToPlain(todo.value.title) === titleToPlain(rawTitleHtml)) todo.value.title = rawTitleHtml
    const fresh = await api.todos.update(todo.value.id, {
      title: todo.value.title,"""
assert old in s, 'saveNow anchor'
s = s.replace(old, new, 1)
open(p, 'w', encoding='utf-8').write(s)

# ---------- CalTask / QuadrantView / BellPanel：纯文本显示 ----------
p = 'src/calendar/CalTask.vue'
s = open(p, encoding='utf-8').read()
if 'titleToPlain' not in s:
    m = re.search(r"(<script setup lang=\"ts\">\n)", s)
    s = s.replace(m.group(1), m.group(1) + "import { titleToPlain } from '../lib/titleFormat'\n", 1)
    s = s.replace('<span class="title">{{ todo.title }}</span>', '<span class="title">{{ titleToPlain(todo.title) }}</span>', 1)
    open(p, 'w', encoding='utf-8').write(s)

p = 'src/components/QuadrantView.vue'
s = open(p, encoding='utf-8').read()
if 'titleToPlain' not in s:
    m = re.search(r"(<script setup lang=\"ts\">\n)", s)
    s = s.replace(m.group(1), m.group(1) + "import { titleToPlain } from '../lib/titleFormat'\n", 1)
    s = s.replace('<span class="title" title="双击或按回车编辑" @dblclick="openEditor(todo)">{{ todo.title }}</span>',
                  '<span class="title" title="双击或按回车编辑" @dblclick="openEditor(todo)">{{ titleToPlain(todo.title) }}</span>', 1)
    s = s.replace('<span class="title done">{{ todo.title }}</span>', '<span class="title done">{{ titleToPlain(todo.title) }}</span>', 1)
    open(p, 'w', encoding='utf-8').write(s)

p = 'src/components/BellPanel.vue'
s = open(p, encoding='utf-8').read()
if 'titleToPlain' not in s:
    m = re.search(r"(<script setup lang=\"ts\">\n)", s)
    if m:
        s = s.replace(m.group(1), m.group(1) + "import { titleToPlain } from '../lib/titleFormat'\n", 1)
        s = s.replace('<p class="msg-title" :title="todo.title">{{ todo.title }}</p>',
                      '<p class="msg-title" :title="titleToPlain(todo.title)">{{ titleToPlain(todo.title) }}</p>', 1)
        open(p, 'w', encoding='utf-8').write(s)
print('E-10 patched')
