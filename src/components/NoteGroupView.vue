<script setup lang="ts">
// 便签分组视图（本次更新）：点侧边的分组页签进来，直接看这个分组里的全部便签。
// 点某条便签在面板里打开（关掉后回到本视图）；「从侧边收起」撤掉分组页签。
import { computed, ref } from 'vue'
import { api } from '../lib/api'
import { useNotes } from '../stores/notes'
import { useUi } from '../stores/ui'
import type { Note } from '../types'

const props = defineProps<{ groupId: string }>()

const notes = useNotes()
const ui = useUi()

// ---- 快捷添加便签（本次更新）：直接建到本分组里，不上侧边页签 ----
const newName = ref('')
const adding = ref(false)

async function quickAdd() {
  if (adding.value) return
  adding.value = true
  try {
    const created = await api.notes.create('doc', newName.value.trim() || '无标题便签')
    await api.notes.setGroup(created.id, props.groupId)
    await api.notes.setSide(created.id, false)
    await notes.load()
    void notes.loadGroups()
    newName.value = ''
    ui.notify('已创建并加入本分组，点开即可编辑')
  } catch (error) {
    ui.notify(String(error))
  }
  adding.value = false
}

/** 删除分组（本次更新）：组内便签回到未分组 */
async function deleteGroup() {
  const g = group.value
  if (!g) return
  const ok = await ui.ask({ title: '删除分组', text: `删除分组「${g.name}」？组内便签会回到未分组，不会丢失。`, confirmLabel: '删除' })
  if (!ok) return
  await api.notes.groupDelete(g.id)
  await notes.load()
  void notes.loadGroups()
  ui.groupId = null
  ui.notify('分组已删除，组内便签回到未分组')
}

const group = computed(() => notes.groups.find((g) => g.id === props.groupId) ?? null)
const list = computed(() => {
  const items = notes.notes.filter((n) => n.groupId === props.groupId && !n.archived)
  return [...items].sort((a, b) => Number(b.pinned) - Number(a.pinned) || (a.updatedAt < b.updatedAt ? 1 : -1))
})

function open(note: Note) {
  ui.noteId = note.id
}

async function unpin() {
  await notes.pinGroup(props.groupId, false)
  ui.groupId = null
}
</script>

<template>
  <main class="group-view">
    <header class="gv-head">
      <span class="gv-ic">📁</span>
      <span class="gv-title">{{ group?.name ?? '分组' }}</span>
      <span class="gv-count">{{ list.length }}</span>
      <button class="gv-unpin" title="撤掉这个分组页签" @click="unpin">从侧边收起</button>
      <button class="gv-del" title="删除分组（组内便签回到未分组）" @click="deleteGroup">删除分组</button>
    </header>
    <div class="gv-add">
      <input
        v-model="newName"
        class="gv-add-input"
        placeholder="快速添加便签到本分组，回车创建"
        maxlength="20"
        @keydown.enter="quickAdd"
      />
      <button class="gv-add-btn" :disabled="adding" @click="quickAdd">＋ 添加</button>
    </div>
    <div class="gv-list">
      <button v-for="n in list" :key="n.id" class="gv-row" @click="open(n)">
        <span class="gv-nic">{{ n.kind === 'timeline' ? '⏱' : '📝' }}</span>
        <span class="gv-name">{{ n.title || '无标题' }}</span>
        <span class="gv-time">{{ n.updatedAt.slice(0, 10) }}</span>
      </button>
      <p v-if="!list.length" class="gv-none">分组里还没有便签。在便签库里新建或把便签归到这个分组。</p>
    </div>
  </main>
</template>

<style scoped>
.group-view {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
}

.gv-head {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 12px 16px 8px;
}

.gv-title {
  overflow: hidden;
  color: var(--text-1);
  font-size: calc(14px * var(--scale));
  font-weight: 700;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.gv-count {
  flex: none;
  color: var(--text-3);
  font-size: calc(11px * var(--scale));
}

.gv-unpin {
  flex: none;
  margin-left: auto;
  padding: 3px 10px;
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.gv-unpin:hover {
  background: var(--hover);
  color: var(--text-1);
}

.gv-del {
  flex: none;
  padding: 3px 10px;
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--danger);
  font-size: calc(11px * var(--scale));
  opacity: 0.75;
}

.gv-del:hover {
  background: var(--danger-tint);
  opacity: 1;
}

.gv-add {
  display: flex;
  flex: none;
  align-items: center;
  gap: 6px;
  margin: 0 16px 8px;
  padding: 4px 6px;
  border: 1px solid var(--input-border);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-input);
}

.gv-add-input {
  flex: 1;
  min-width: 0;
  height: 26px;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
}

.gv-add-btn {
  flex: none;
  padding: 3px 10px;
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--accent-strong);
  font-size: calc(11px * var(--scale));
}

.gv-add-btn:hover {
  background: var(--hover);
}

.gv-list {
  flex: 1;
  min-height: 0;
  padding: 0 16px 16px;
  overflow-y: auto;
}

.gv-row {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 8px 10px;
  border-radius: calc(8px * var(--scale));
  text-align: left;
}

.gv-row:hover {
  background: var(--hover);
}

.gv-nic {
  flex: none;
}

.gv-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: var(--text-1);
  font-size: calc(12.5px * var(--scale));
  text-overflow: ellipsis;
  white-space: nowrap;
}

.gv-time {
  flex: none;
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
}

.gv-none {
  margin-top: 24px;
  color: var(--text-3);
  font-size: calc(12px * var(--scale));
  text-align: center;
}
</style>
