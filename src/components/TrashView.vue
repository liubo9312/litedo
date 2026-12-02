<script setup lang="ts">
// 回收站（TD-32）：删除的待办可以恢复或彻底删除，也可以一次清空。
import { ref } from 'vue'
import { useTodos } from '../stores/todos'
import { useUi } from '../stores/ui'
import TodoRow from './TodoRow.vue'

const todos = useTodos()
const ui = useUi()

const confirming = ref(false)

async function clear() {
  if (await ui.perform(todos.emptyTrash)) confirming.value = false
}
</script>

<template>
  <main class="trash">
    <header class="head">
      <span class="title">回收站</span>
      <span class="count">{{ todos.items.length }}</span>
      <span class="spacer" />
      <button class="clear" :disabled="!todos.items.length" @click="confirming = true">清空回收站</button>
    </header>

    <div v-if="confirming" class="confirm">
      <span>彻底删除回收站里的 {{ todos.items.length }} 条待办？删除后无法恢复。</span>
      <button class="primary" @click="clear">清空</button>
      <button @click="confirming = false">取消</button>
    </div>

    <div class="rows">
      <TodoRow v-for="todo in todos.items" :key="todo.id" :todo="todo" trash />
      <p v-if="!todos.items.length" class="empty">回收站是空的</p>
    </div>
  </main>
</template>

<style scoped>
.trash {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
  padding: 0 var(--pad-x) 14px;
}

.head {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  height: 36px;
}

.title {
  font-size: calc(12.5px * var(--scale));
  font-weight: 600;
}

.count {
  display: inline-grid;
  place-items: center;
  min-width: 20px;
  height: 20px;
  padding: 0 6px;
  border-radius: 10px;
  background: var(--surface-muted);
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.spacer {
  flex: 1;
}

.clear {
  height: 24px;
  padding: 0 10px;
  border: 1px solid var(--line);
  border-radius: 999px;
  color: var(--text-2);
  font-size: calc(12px * var(--scale));
}

.clear:not(:disabled):hover {
  border-color: var(--danger);
  color: var(--danger);
}

.clear:disabled {
  opacity: 0.5;
  cursor: default;
}

.confirm {
  display: flex;
  flex: none;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  margin-bottom: 8px;
  padding: 8px 10px;
  border-radius: var(--r-control);
  background: var(--danger-tint);
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
}

.confirm button {
  height: 24px;
  padding: 0 10px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface-raised);
}

.confirm .primary {
  border-color: var(--danger);
  background: var(--danger);
  color: #ffffff;
}

.rows {
  flex: 1;
  min-height: 0;
  margin: 0 calc(-1 * var(--pad-x)) 0;
  padding: 0 var(--pad-x);
  overflow-y: auto;
}

.empty {
  margin: 40px 0 0;
  text-align: center;
  color: var(--text-3);
}
</style>
