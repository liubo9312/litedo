"""L-24 前端：main.ts note-window 分支 + NoteWindowApp.vue + api 扩展 + App.vue 绑定。"""
# ---------- main.ts ----------
p = 'src/main.ts'
s = open(p, encoding='utf-8').read()
old = "import TagManagerApp from './tagmanager/TagManagerApp.vue'"
new = "import TagManagerApp from './tagmanager/TagManagerApp.vue'\nimport NoteWindowApp from './NoteWindowApp.vue'"
assert old in s, 'main import'
s = s.replace(old, new)
if 'NoteWindowApp' not in s:
    s = s.replace("""          : windowKind === 'search-export'
            ? SearchExportApp""",
                  """          : windowKind === 'search-export'
            ? SearchExportApp
          : windowKind === 'note-window'
            ? NoteWindowApp""")
open(p, 'w', encoding='utf-8').write(s)
open(p, 'w', encoding='utf-8').write(s)

# ---------- NoteWindowApp.vue ----------
open('src/NoteWindowApp.vue', 'w', encoding='utf-8').write('''<script setup lang="ts">
// 独立便签窗口（L-24）：同一份 NoteDocument 在单独窗口里编辑。
// 原便签保留并同步（同一数据库写穿）；两个窗口改同一张便签时，后保存的会提示“另一窗口已更新”。
// 可置顶；关窗口不影响便签。
import { ref } from 'vue'
import NoteDocument from './components/NoteDocument.vue'

const noteId = new URLSearchParams(location.search).get('noteId') ?? ''
const top = ref(false)

async function toggleTop() {
  const { getCurrentWindow } = await import('@tauri-apps/api/window')
  const w = getCurrentWindow()
  const on = await w.isAlwaysOnTop()
  await w.setAlwaysOnTop(!on)
  top.value = !on
}

async function closeWindow() {
  const { getCurrentWindow } = await import('@tauri-apps/api/window')
  await getCurrentWindow().close()
}
</script>

<template>
  <div class="note-window">
    <div class="nw-bar">
      <button class="nw-btn" :class="{ on: top }" title="窗口置顶" @click="toggleTop">{{ top ? '已置顶' : '置顶' }}</button>
      <span class="nw-title">独立便签窗口</span>
    </div>
    <NoteDocument v-if="noteId" :note-id="noteId" @close="closeWindow" />
  </div>
</template>

<style scoped>
.note-window {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  background: var(--surface-panel);
}

.nw-bar {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 4px 8px;
  border-bottom: 1px solid var(--line);
}

.nw-btn {
  height: 22px;
  padding: 0 10px;
  border: 0;
  border-radius: calc(5px * var(--scale));
  background: var(--hover);
  color: var(--text-2);
  font-size: 11px;
}

.nw-btn.on {
  background: var(--accent);
  color: var(--on-accent);
}

.nw-title {
  color: var(--text-3);
  font-size: 10.5px;
}
</style>
''')

# ---------- api.ts ----------
p = 'src/lib/api.ts'
s = open(p, encoding='utf-8').read()
old = "    setSideAll: (show: boolean) => call<void>('notes_set_side_all', { show }),"
new = '''    setSideAll: (show: boolean) => call<void>('notes_set_side_all', { show }),
    /** L-17 附件 */
    attachments: (id: string) => call<{ name: string; size: number }[]>('note_attachment_add', { id, paths: [] }).catch(() => []),
    attachmentAdd: (id: string, paths: string[]) => call<{ name: string; size: number }[]>('note_attachment_add', { id, paths }),
    attachmentRemove: (id: string, name: string) => call<{ name: string; size: number }[]>('note_attachment_remove', { id, name }),
    attachmentOpen: (id: string, name: string) => call<void>('note_attachment_open', { id, name }),
    attachmentSaveAs: (id: string, name: string, dest: string) => call<void>('note_attachment_save_as', { id, name, dest }),
    /** L-22 本地历史 */
    history: (id: string) => call<{ id: number; createdAt: string; content: string }[]>('note_history_list', { id }),
    historyRestore: (id: string, histId: number) => call<void>('note_history_restore', { id, histId }),
    /** L-24 独立便签窗口 */
    openWindow: (id: string) => call<void>('note_window_open', { id }),
    getById: (id: string) => call<Note>('notes_get', { id }),'''
assert old in s, 'api anchor'
s = s.replace(old, new)
open(p, 'w', encoding='utf-8').write(s)

# ---------- App.vue：open-window 事件 ----------
p = 'src/App.vue'
s = open(p, encoding='utf-8').read()
old = '<NoteDocument :note-id="ui.noteId" @close="ui.noteId = null" />'
new = '<NoteDocument :note-id="ui.noteId" @close="ui.noteId = null" @open-window="api.notes.openWindow(ui.noteId!)" />'
assert old in s, 'App binding'
s = s.replace(old, new)
# api 在 App.vue 里可用吗？看 script 里 import
if "import { api" not in s:
    old = "import NoteLibrary from './components/NoteLibrary.vue'"
    new = "import NoteLibrary from './components/NoteLibrary.vue'\nimport { api } from './lib/api'"
    assert old in s, 'App api import'
    s = s.replace(old, new)
open(p, 'w', encoding='utf-8').write(s)
print('frontend shell patched')
