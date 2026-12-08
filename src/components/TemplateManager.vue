<script setup lang="ts">
// 待办模板（E-09）：最多 50 个。模板 = 名称 + 待办标题 + 安排日期规则 + 优先级 + 子任务 + 备注 + 标签。
// 「使用」按规则算出日期建一条待办（子任务逐行、标签按名匹配缺了就建）。
import { onMounted, ref } from 'vue'
import { usePanelTeleport } from '../lib/panelTeleport'
import { api } from '../lib/api'
import { useTodos } from '../stores/todos'
import { useUi } from '../stores/ui'
import type { TodoTemplate } from '../types'

const emit = defineEmits<{ close: [] }>()
const { target: tpTarget } = usePanelTeleport()
const ui = useUi()
const todos = useTodos()

const list = ref<TodoTemplate[]>([])
const editing = ref(false)
const editId = ref<string | null>(null) // null = 新建
const name = ref('')
const title = ref('')
const dueRule = ref<'none' | 'today' | 'next' | 'ndays'>('none')
const dueDays = ref(3)
const priority = ref<0 | 1 | 2 | 3>(0)
const stepsText = ref('')
const notes = ref('')
const tagNames = ref('')

async function reload() {
  list.value = await api.templates.list()
}

onMounted(() => void reload())

function openCreate() {
  editing.value = true
  editId.value = null
  name.value = ''
  title.value = ''
  dueRule.value = 'none'
  dueDays.value = 3
  priority.value = 0
  stepsText.value = ''
  notes.value = ''
  tagNames.value = ''
}

function openEdit(t: TodoTemplate) {
  editing.value = true
  editId.value = t.id
  name.value = t.name
  title.value = t.payload.title ?? ''
  dueRule.value = t.payload.dueRule ?? 'none'
  dueDays.value = t.payload.dueDays ?? 3
  priority.value = (t.payload.priority ?? 0) as 0 | 1 | 2 | 3
  stepsText.value = (t.payload.steps ?? []).join('\n')
  notes.value = t.payload.notes ?? ''
  tagNames.value = (t.payload.tagNames ?? []).join('、')
}

function payload() {
  return {
    title: title.value.trim(),
    dueRule: dueRule.value,
    dueDays: Math.max(1, Math.min(365, Math.round(dueDays.value) || 1)),
    priority: priority.value,
    steps: stepsText.value.split(/\r?\n/).map((l) => l.trim()).filter(Boolean).slice(0, 12),
    notes: notes.value.trim(),
    tagNames: tagNames.value.split(/[、,，\s]+/).map((x) => x.trim()).filter(Boolean),
  }
}

async function save() {
  const pname = name.value.trim()
  const data = payload()
  if (!pname || !data.title) {
    ui.notify('模板名称和待办标题都要填')
    return
  }
  if (editId.value) await api.templates.update(editId.value, pname, data)
  else await api.templates.create(pname, data)
  editing.value = false
  await reload()
  ui.notify('模板已保存')
}

async function remove(t: TodoTemplate) {
  const ok = await ui.ask({ title: '删除模板', text: `删除模板「${t.name}」？`, confirmLabel: '删除' })
  if (!ok) return
  await api.templates.remove(t.id)
  await reload()
}

function dueText(t: TodoTemplate): string {
  const r = t.payload.dueRule ?? 'none'
  if (r === 'today') return '创建当天'
  if (r === 'next') return '次日'
  if (r === 'ndays') return `${t.payload.dueDays ?? 1} 天后`
  return '不安排'
}

/** 按 N 天后规则算日期 */
function dateFor(rule: string, days: number): string | null {
  const d = new Date()
  const add = rule === 'today' ? 0 : rule === 'next' ? 1 : rule === 'ndays' ? days : null
  if (add === null) return null
  d.setDate(d.getDate() + add)
  const m = `${d.getMonth() + 1}`.padStart(2, '0')
  const day = `${d.getDate()}`.padStart(2, '0')
  return `${d.getFullYear()}-${m}-${day}`
}

const PRI_LABEL: Record<number, string> = { 0: '无', 1: '高', 2: '中', 3: '低' }

async function useTemplate(t: TodoTemplate) {
  const p2 = t.payload
  if (!p2.title?.trim()) {
    ui.notify('模板里没有待办标题')
    return
  }
  // 标签按名匹配，缺了就创建
  const existing = await api.tags.list()
  const tagIds: string[] = []
  for (const nm of p2.tagNames ?? []) {
    let hit = existing.find((x) => x.name === nm)
    if (!hit) hit = await api.tags.create(nm)
    tagIds.push(hit.id)
  }
  const created = await ui.perform(() =>
    todos.add(p2.title.trim(), {
      notes: p2.notes || undefined,
      dueDate: dateFor(p2.dueRule ?? 'none', p2.dueDays ?? 1) ?? undefined,
      priority: (p2.priority || 0) as 0 | 1 | 2 | 3,
      steps: (p2.steps ?? []).map((sTitle) => ({ id: `s-${Math.random().toString(36).slice(2, 8)}`, title: sTitle, notes: '', done: false, autoDone: false })),
      tagIds,
    }),
  )
  ui.notify(created ? `已从「${t.name}」创建待办` : '创建失败，请重试')
  if (created) {
    ui.completion = null
    emit('close')
  }
}
</script>

<template>
  <!-- 挂进面板：不压页签栏，见 NoteCreateDialog -->
  <Teleport :to="tpTarget">
    <div class="scrim" @click.self="emit('close')">
      <div class="tm-card">
        <div class="tm-head">
          <b>待办模板</b>
          <span class="tm-count">{{ list.length }}/50</span>
          <button class="tm-x" title="关闭" @click="emit('close')">×</button>
        </div>

        <template v-if="!editing">
          <button class="tm-new" :disabled="list.length >= 50" @click="openCreate">＋ 新建模板</button>
          <div class="tm-list">
            <div v-for="t in list" :key="t.id" class="tm-row">
              <div class="tm-info">
                <b>{{ t.name }}</b>
                <span class="tm-sub">{{ t.payload.title }} · {{ dueText(t) }} · 优先级{{ PRI_LABEL[t.payload.priority ?? 0] }}<template v-if="t.payload.steps?.length"> · {{ t.payload.steps.length }} 个子任务</template></span>
              </div>
              <div class="tm-ops">
                <button class="use" @click="useTemplate(t)">使用</button>
                <button @click="openEdit(t)">编辑</button>
                <button class="del" @click="remove(t)">删</button>
              </div>
            </div>
            <p v-if="!list.length" class="none">还没有模板，点「新建模板」做一个</p>
          </div>
        </template>

        <template v-else>
          <label class="f-label">模板名称</label>
          <input v-model="name" class="f-input" placeholder="如：每周复盘" maxlength="20" />
          <label class="f-label">待办标题</label>
          <input v-model="title" class="f-input" placeholder="待办标题" maxlength="60" />
          <label class="f-label">安排日期</label>
          <div class="f-row">
            <select v-model="dueRule" class="f-select">
              <option value="none">不设置</option>
              <option value="today">创建当天</option>
              <option value="next">次日</option>
              <option value="ndays">N 天后</option>
            </select>
            <input v-if="dueRule === 'ndays'" v-model.number="dueDays" type="number" min="1" max="365" class="f-num" />
          </div>
          <label class="f-label">优先级</label>
          <div class="f-row">
            <select v-model.number="priority" class="f-select">
              <option :value="0">无</option>
              <option :value="1">高</option>
              <option :value="2">中</option>
              <option :value="3">低</option>
            </select>
          </div>
          <label class="f-label">子任务（每行一个，最多 12 个）</label>
          <textarea v-model="stepsText" class="f-area" rows="3" placeholder="第一行&#10;第二行" />
          <label class="f-label">备注</label>
          <textarea v-model="notes" class="f-area" rows="2" placeholder="备注内容" />
          <label class="f-label">标签（用、或,分开）</label>
          <input v-model="tagNames" class="f-input" placeholder="工作、重要" />
          <div class="f-foot">
            <button class="f-btn" @click="editing = false">取消</button>
            <button class="f-btn primary" @click="save">保存</button>
          </div>
        </template>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.scrim {
  position: absolute;
  inset: 0;
  z-index: 70;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0, 0, 0, 0.28);
}

.tm-card {
  width: min(460px, calc(100% - 32px));
  max-height: 82vh;
  overflow-y: auto;
  padding: 14px 16px;
  border-radius: calc(12px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 12px 36px rgba(0, 0, 0, 0.2);
}

.tm-head {
  display: flex;
  align-items: center;
  gap: 8px;
  color: var(--text-1);
  font-size: 13.5px;
}

.tm-head b {
  flex: 1;
}

.tm-count {
  color: var(--text-3);
  font-size: 10.5px;
}

.tm-x {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  border-radius: calc(5px * var(--scale));
  color: var(--text-3);
}

.tm-x:hover {
  background: var(--hover);
  color: var(--text-1);
}

.tm-new {
  width: 100%;
  height: 30px;
  border: 1px dashed color-mix(in srgb, var(--accent) 55%, transparent);
  border-radius: calc(8px * var(--scale));
  background: color-mix(in srgb, var(--accent) 7%, transparent);
  color: var(--accent-strong);
  font-size: 12px;
}

.tm-new:disabled {
  opacity: 0.45;
}

.tm-list {
  margin-top: 10px;
}

.tm-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border: 1px solid var(--line);
  border-radius: calc(8px * var(--scale));
  margin-bottom: 8px;
}

.tm-info {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.tm-info b {
  color: var(--text-1);
  font-size: 12.5px;
}

.tm-sub {
  color: var(--text-3);
  font-size: 10.5px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tm-ops {
  display: flex;
  gap: 4px;
}

.tm-ops button {
  height: 24px;
  padding: 0 8px;
  border: 0;
  border-radius: calc(5px * var(--scale));
  background: var(--hover);
  color: var(--text-2);
  font-size: 11px;
}

.tm-ops button.use {
  background: var(--accent);
  color: var(--on-accent);
}

.tm-ops button.del {
  color: #d4552e;
}

.none {
  margin: 10px 2px;
  color: var(--text-3);
  font-size: 11px;
}

.f-label {
  display: block;
  margin: 10px 0 4px;
  color: var(--text-2);
  font-size: 12px;
  font-weight: 600;
}

.f-input,
.f-select,
.f-num {
  width: 100%;
  height: 30px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 12px;
  padding: 0 8px;
  outline: none;
}

.f-num {
  width: 90px;
}

.f-row {
  display: flex;
  gap: 8px;
}

.f-area {
  width: 100%;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 12px;
  padding: 6px 8px;
  outline: none;
  resize: none;
  font-family: var(--app-font);
}

.f-foot {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 14px;
}

.f-btn {
  height: 30px;
  padding: 0 16px;
  border: 0;
  border-radius: calc(8px * var(--scale));
  background: var(--hover);
  color: var(--text-2);
  font-size: 12px;
}

.f-btn.primary {
  background: var(--accent);
  color: var(--on-accent);
}
</style>
