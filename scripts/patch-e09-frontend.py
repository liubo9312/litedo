import re
"""E-09 前端：api.templates + TemplateManager.vue + …菜单入口。运行目录 = litedo/"""

# ---------- api.ts ----------
p = 'src/lib/api.ts'
s = open(p, encoding='utf-8').read()
old = """  settingsWindow: {"""
new = """  templates: {
    list: () => call<TodoTemplate[]>('template_list'),
    create: (name: string, payload: Record<string, unknown>) => call<TodoTemplate>('template_create', { name, payload }),
    update: (id: string, name: string, payload: Record<string, unknown>) => call<void>('template_update', { id, name, payload }),
    remove: (id: string) => call<void>('template_delete', { id }),
  },
  settingsWindow: {"""
assert old in s, 'api anchor'
s = s.replace(old, new, 1)
old = "import type {\n  CalendarCounts,"
new = "import type {\n  CalendarCounts,\n  TodoTemplate,"
assert old in s, 'api import anchor'
s = s.replace(old, new, 1)
open(p, 'w', encoding='utf-8').write(s)

# ---------- types.ts ----------
p = 'src/types.ts'
s = open(p, encoding='utf-8').read()
old = "/** 便签（L 组）：doc 普通便签 / timeline 时间轴便签 */"
new = """/** 待办模板（E-09） */
export interface TodoTemplate {
  id: string
  name: string
  payload: {
    title: string
    dueRule: 'none' | 'today' | 'next' | 'ndays'
    dueDays: number
    priority: 0 | 1 | 2 | 3
    steps: string[]
    notes: string
    tagNames: string[]
  }
}

/** 便签（L 组）：doc 普通便签 / timeline 时间轴便签 */"""
assert old in s, 'types anchor'
s = s.replace(old, new, 1)
open(p, 'w', encoding='utf-8').write(s)

# ---------- TopBar：菜单项 + 弹窗挂载 ----------
p = 'src/components/TopBar.vue'
s = open(p, encoding='utf-8').read()
# 菜单项：加在 整理与管理 组
old = '      <p class="menu-group">整理与管理</p>'
new = '''      <p class="menu-group">整理与管理</p>
      <button class="menu-item" @click="moreOpen = false; templateOpen = true">待办模板</button>'''
assert old in s, 'menu anchor'
s = s.replace(old, new, 1)
# 挂载弹窗 + 导入 + ref
if 'TemplateManager' not in s:
    s = re.sub(r"(import WeeklySummary from '\./WeeklySummary\.vue')", r"\1\nimport TemplateManager from './TemplateManager.vue'", s, count=1)
    if 'TemplateManager' not in s:
        # WeeklySummary import 不存在则加到 Icon 导入后
        s = re.sub(r"(import Icon from '\./Icon\.vue')", r"\1\nimport TemplateManager from './TemplateManager.vue'", s, count=1)
m = re.search(r'const weeklyOpen = ref\(false\)', s)
if m:
    s = s.replace('const weeklyOpen = ref(false)', 'const weeklyOpen = ref(false)\nconst templateOpen = ref(false)', 1)
else:
    # 找 moreOpen 声明
    m2 = re.search(r'const (moreOpen\w*) = ref\(false\)', s)
    if m2:
        s = s.replace(m2.group(0), m2.group(0) + '\nconst templateOpen = ref(false)', 1)
# 挂载：找 WeeklySummary 标签
if '<WeeklySummary' in s:
    s = s.replace('</WeeklySummary>', '</WeeklySummary>\n    <TemplateManager v-if="templateOpen" @close="templateOpen = false" />', 1)
else:
    # 挂在模板根节点尾部（</template> 前的最后闭合处）：找 more 菜单弹层的关闭 div 之后
    s = s.replace('</template>', '  <TemplateManager v-if="templateOpen" @close="templateOpen = false" />\n</template>', 1)
open(p, 'w', encoding='utf-8').write(s)
print('frontend shell patched')
