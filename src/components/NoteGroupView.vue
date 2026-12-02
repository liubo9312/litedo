<script setup lang="ts">
// 便签分组视图（本次更新）：点侧边的分组页签进来，直接看这个分组里的全部便签。
// 点某条便签在面板里打开（关掉后回到本视图）；「从侧边收起」撤掉分组页签。
import { computed } from 'vue'
import { useNotes } from '../stores/notes'
import { useUi } from '../stores/ui'
import type { Note } from '../types'

const props = defineProps<{ groupId: string }>()

const notes = useNotes()
const ui = useUi()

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
    </header>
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
