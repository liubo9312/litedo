"""F-12 完成动画：settings.completionAnim + 触发 + CompletionAnim 组件 + 设置行。"""
import re

# ---------- settings.rs ----------
p = 'src-tauri/src/settings.rs'
s = open(p, encoding='utf-8').read()
old = '''    /// 进度展示方式：capsule 胶囊（默认）/ bar 进度条 / ring 细环 / water 水位
    #[serde(default)]
    pub progress_style: ProgressStyle,'''
new = '''    /// 进度展示方式：capsule 胶囊（默认）/ bar 进度条 / ring 细环 / water 水位
    #[serde(default)]
    pub progress_style: ProgressStyle,
    /// 完成动画（F-12）：cat 可爱猫咪（默认）/ check 简洁勾选 / off 关闭
    #[serde(default)]
    pub completion_anim: String,'''
assert old in s, 'settings anchor'
s = s.replace(old, new, 1)
open(p, 'w', encoding='utf-8').write(s)

# ---------- types.ts ----------
p = 'src/types.ts'
s = open(p, encoding='utf-8').read()
old = "  progressStyle: 'capsule' | 'bar' | 'ring' | 'water'"
new = """  progressStyle: 'capsule' | 'bar' | 'ring' | 'water'
  /** 完成动画（F-12）：cat 可爱猫咪 / check 简洁勾选 / off 关闭 */
  completionAnim: string"""
assert old in s, 'types anchor'
s = s.replace(old, new, 1)
open(p, 'w', encoding='utf-8').write(s)

# ---------- ui store：completion 状态 ----------
p = 'src/stores/ui.ts'
s = open(p, encoding='utf-8').read()
old = "  const library = ref(false)"
new = """  const library = ref(false)
  /** 完成动画（F-12）：今天的待办全部完成时展示，记录可撤销的那条 */
  const completion = ref<{ todoId: string } | null>(null)"""
assert old in s, 'ui anchor'
s = s.replace(old, new, 1)
old = "return { toast, menu, confirm, editor, noteId, library, badge,"
new = "return { toast, menu, confirm, editor, noteId, library, completion, badge,"
assert old in s, 'ui return'
s = s.replace(old, new, 1)
open(p, 'w', encoding='utf-8').write(s)

# ---------- todos store：完成后触发 ----------
p = 'src/stores/todos.ts'
s = open(p, encoding='utf-8').read()
old = "  const setDone = (todo: Todo, done: boolean) => api.todos.setDone(todo.id, done, todo.dueDate ?? undefined).then(load)"
new = """  const setDone = (todo: Todo, done: boolean) =>
    api.todos.setDone(todo.id, done, todo.dueDate ?? undefined)
      .then(load)
      .then(() => {
        if (done) void maybeCelebrate(todo)
      })

  /** F-12：今天的待办全部完成时播放动画（每天最多一次），可撤销最后一条 */
  async function maybeCelebrate(todo: Todo) {
    const { useSettings } = await import('./settings')
    const settings = useSettings()
    if ((settings.current?.completionAnim ?? 'cat') === 'off') return
    const today = await api.todos.list('today')
    if (!today.length || !today.every((t) => t.done)) return
    const key = `celebrated-${new Date().toLocaleDateString('sv')}`
    if (sessionStorage.getItem(key)) return
    sessionStorage.setItem(key, '1')
    const { useUi } = await import('./ui')
    useUi().completion = { todoId: todo.id }
  }"""
assert old in s, 'setDone anchor'
s = s.replace(old, new, 1)
open(p, 'w', encoding='utf-8').write(s)

# ---------- CompletionAnim.vue ----------
open('src/components/CompletionAnim.vue', 'w', encoding='utf-8').write('''<script setup lang="ts">
// 完成动画（F-12）：今天的待办全部完成时播放，可撤销最后一条；4.5 秒自动消失。
import { computed, onMounted, ref } from 'vue'
import { api } from '../lib/api'
import { useTodos } from '../stores/todos'
import { useUi } from '../stores/ui'
import CatFace from './CatFace.vue'

const props = defineProps<{ anim: string; todoId: string }>()
const emit = defineEmits<{ done: [] }>()

const leaving = ref(false)
let timer = 0

function close() {
  clearTimeout(timer)
  leaving.value = true
  window.setTimeout(() => emit('done'), 220)
}

onMounted(() => {
  timer = window.setTimeout(close, 4500)
})

async function undo() {
  await api.todos.setDone(props.todoId, false)
  const todos = useTodos()
  await todos.load()
  close()
}

const isCat = computed(() => (props.anim || 'cat') !== 'check')
</script>

<template>
  <div class="anim-scrim" :class="{ leaving }" @click="close">
    <div class="anim-card" @click.stop>
      <CatFace v-if="isCat" expr="happy" :size="88" class="anim-cat" />
      <div v-else class="anim-check"><i /></div>
      <p class="anim-text">今天的待办都完成啦</p>
      <div class="anim-foot">
        <button class="anim-btn" @click="undo">撤销</button>
        <button class="anim-btn primary" @click="close">好耶</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.anim-scrim {
  position: fixed;
  inset: 0;
  z-index: 90;
  display: flex;
  align-items: center;
  justify-content: center;
  background: color-mix(in srgb, var(--accent) 14%, rgba(0, 0, 0, 0.25));
  animation: anim-in 0.25s ease;
}

.anim-scrim.leaving {
  opacity: 0;
  transition: opacity 0.2s ease;
}

.anim-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
  padding: 28px 36px;
  border-radius: calc(14px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 12px 36px rgba(0, 0, 0, 0.22);
  animation: anim-pop 0.35s cubic-bezier(0.34, 1.56, 0.64, 1);
}

.anim-cat {
  animation: anim-bounce 0.9s ease infinite alternate;
}

.anim-check {
  display: grid;
  place-items: center;
  width: 88px;
  height: 88px;
  border-radius: 50%;
  background: var(--accent);
}

.anim-check i {
  width: 34px;
  height: 18px;
  margin-top: -6px;
  border: solid var(--on-accent);
  border-width: 0 0 5px 5px;
  transform: rotate(-45deg);
}

.anim-text {
  margin: 0;
  color: var(--text-1);
  font-size: 15px;
  font-weight: 700;
}

.anim-foot {
  display: flex;
  gap: 8px;
}

.anim-btn {
  height: 28px;
  padding: 0 16px;
  border: 0;
  border-radius: calc(7px * var(--scale));
  background: var(--hover);
  color: var(--text-2);
  font-size: 12px;
}

.anim-btn.primary {
  background: var(--accent);
  color: var(--on-accent);
}

@keyframes anim-in {
  from { opacity: 0; }
}

@keyframes anim-pop {
  from { transform: scale(0.6); opacity: 0; }
}

@keyframes anim-bounce {
  from { transform: translateY(0); }
  to { transform: translateY(-8px); }
}
</style>
''')
print('F-12 files written')
