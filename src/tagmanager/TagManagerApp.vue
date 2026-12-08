<script setup lang="ts">
// 标签管理窗口（K-09）：统一管理待办、便签和清单使用的标签。
// 新建（1–20 字、不重名、可选颜色）、重命名、改色、删除、长按拖动排序，显示使用计数。
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { api } from '../lib/api'
import { PALETTE } from '../lib/palette'
import type { Tag } from '../types'
import { useCollections } from '../stores/collections'
import { useSettings } from '../stores/settings'
import { useUi } from '../stores/ui'
import Icon from '../components/Icon.vue'
import ConfirmDialog from '../components/ConfirmDialog.vue'

const collections = useCollections()
// 主题/皮肤变量（--line/--surface-panel/--scale 等）都从设置来：不加载的话弹窗/确认框会全部透明、没有边框圆角
const settings = useSettings()
const ui = useUi()

const usage = ref<Record<string, number>>({})
const editId = ref<string | null>(null) // 正在重命名的标签
const editName = ref('')
const colorTag = ref<string | null>(null) // 正在改色的标签
const newName = ref('')
const newColor = ref<string | null>(null)
const dragId = ref<string | null>(null)
const dropIndex = ref<number | null>(null)
const unlisteners: UnlistenFn[] = []

const tags = computed(() => collections.tags)

onMounted(async () => {
  await settings.load() // 先把主题变量挂上（弹窗/边框/圆角的样式都依赖）
  await collections.load()
  await loadUsage()
  unlisteners.push(await listen('todos-changed', async () => {
    await collections.load()
    await loadUsage()
  }))
})

onUnmounted(() => unlisteners.forEach((unlisten) => unlisten()))

async function loadUsage() {
  const rows = await api.tags.usage()
  usage.value = Object.fromEntries(rows.map((r) => [r.tagId, r.count]))
}

function countOf(id: string): number {
  return usage.value[id] ?? 0
}

// ---------- 新建 ----------

async function create() {
  const name = newName.value.trim()
  if (!name) return
  const ok = await ui.perform(() => api.tags.create(name, newColor.value ?? undefined))
  if (ok) {
    newName.value = ''
    newColor.value = null
  }
}

// ---------- 重命名 ----------

function startRename(tag: Tag) {
  editId.value = tag.id
  editName.value = tag.name
}

async function saveRename(tag: Tag) {
  const name = editName.value.trim()
  editId.value = null
  if (!name || name === tag.name) return
  await ui.perform(() => api.tags.update(tag.id, { name }))
}

function cancelRename() {
  editId.value = null
}

// ---------- 改色 ----------

function toggleColor(tag: Tag) {
  colorTag.value = colorTag.value === tag.id ? null : tag.id
}

async function setColor(tag: Tag, color: string | null) {
  await ui.perform(() => api.tags.update(tag.id, { color: color ?? '' }))
  colorTag.value = null
}

// ---------- 删除 ----------

async function remove(tag: Tag) {
  const count = countOf(tag.id)
  const ok = await ui.ask({
    title: `删除标签“${tag.name}”？`,
    text: count > 0 ? `${count} 条待办会解除这个标签，待办本身保留。` : '删除后不可恢复。',
    confirmLabel: '删除',
    danger: true,
  })
  if (!ok) return
  if (await ui.perform(() => api.tags.remove(tag.id))) {
    ui.notify(`已删除标签“${tag.name}”`)
  }
}

// ---------- 拖动排序 ----------

function dragStart(tag: Tag, event: DragEvent) {
  dragId.value = tag.id
  event.dataTransfer?.setData('text/plain', tag.id)
  if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move'
}

function dragOver(index: number, event: DragEvent) {
  dropIndex.value = null
  if (!dragId.value || dragId.value === tags.value[index]?.id) return
  event.preventDefault()
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
  dropIndex.value = index
}

async function drop(index: number) {
  const id = dragId.value
  dragId.value = null
  dropIndex.value = null
  if (!id) return
  const ids = tags.value.map((t) => t.id)
  const from = ids.indexOf(id)
  const to = index
  if (from < 0 || to < 0 || from === to) return
  ids.splice(to, 0, ...ids.splice(from, 1))
  await ui.perform(() => api.tags.reorder(ids))
}
</script>

<template>
  <div class="tag-manager">
    <header class="bar" data-tauri-drag-region>
      <span class="bar-title" data-tauri-drag-region>标签管理</span>
      <button class="close" title="关闭" @click="ui.perform(() => api.tagsWindow.hide())"><Icon name="close" :size="14" /></button>
    </header>

    <p class="hint">统一管理待办、便签和清单使用的标签，长按可拖动排序。</p>

    <div class="list">
      <template v-for="(tag, index) in tags" :key="tag.id">
        <div
          class="tag-row"
          :class="{ dropping: dropIndex === index }"
          draggable="true"
          @dragstart="dragStart(tag, $event)"
          @dragover="dragOver(index, $event)"
          @drop="drop(index)"
        >
          <span class="grip"><Icon name="more" :size="12" /></span>
          <button class="color-dot" :style="tag.color ? { background: tag.color } : undefined" title="改颜色" @click="toggleColor(tag)" />
          <input
            v-if="editId === tag.id"
            v-model="editName"
            class="rename"
            maxlength="20"
            @keydown.enter.prevent="saveRename(tag)"
            @keydown.esc.prevent="cancelRename"
            @blur="saveRename(tag)"
          />
          <span v-else class="name" @dblclick="startRename(tag)">{{ tag.name }}</span>
          <span class="count" :title="`${countOf(tag.id)} 条待办使用`">待办 {{ countOf(tag.id) }}</span>
          <button class="op" title="重命名" @click="startRename(tag)"><Icon name="edit" :size="13" /></button>
          <button class="op remove" title="删除标签" @click="remove(tag)"><Icon name="trash" :size="13" /></button>

          <!-- 改色弹层 -->
          <div v-if="colorTag === tag.id" class="colors">
            <button
              v-for="color in PALETTE"
              :key="color"
              class="chip"
              :class="{ on: tag.color === color }"
              :style="{ background: color }"
              @click="setColor(tag, color)"
            />
            <button class="chip none" :class="{ on: !tag.color }" title="无颜色" @click="setColor(tag, null)">无</button>
          </div>
        </div>
      </template>

      <p v-if="!tags.length" class="empty">还没有标签，在下面新建一个</p>
    </div>

    <form class="new" @submit.prevent="create">
      <div class="new-row">
        <input v-model="newName" class="new-input" placeholder="新建标签（1–20 字）" maxlength="20" />
        <button class="add-btn" type="submit" :disabled="!newName.trim()"><Icon name="plus" :size="13" />添加</button>
      </div>
      <div class="new-colors">
        <span class="new-label">颜色</span>
        <button
          v-for="color in PALETTE"
          :key="color"
          class="chip"
          :class="{ on: newColor === color }"
          :style="{ background: color }"
          type="button"
          @click="newColor = newColor === color ? null : color"
        />
        <span class="new-label none-label">不选 = 无颜色</span>
      </div>
    </form>

    <ConfirmDialog />
  </div>
</template>

<style scoped>
.tag-manager {
  display: flex;
  flex-direction: column;
  height: calc(100vh - 12px);
  margin: 6px;
  border: 1px solid var(--panel-border);
  border-radius: calc(12px * var(--scale));
  background: var(--surface-panel);
  color: var(--text-1);
}

.bar {
  display: flex;
  flex: none;
  align-items: center;
  height: 40px;
  padding: 0 10px;
  border-bottom: 1px solid var(--line);
  background: var(--surface-title);
  -webkit-user-select: none;
  user-select: none;
}

.bar-title {
  flex: 1;
  font-size: 12.5px;
  font-weight: 650;
}

.close {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  border-radius: 8px;
  color: var(--text-2);
}

.close:hover {
  background: var(--danger-tint);
  color: var(--danger);
}

.hint {
  flex: none;
  margin: 0;
  padding: 10px 16px 8px;
  color: var(--text-3);
  font-size: 11px;
}

.list {
  flex: 1;
  min-height: 0;
  padding: 0 16px;
  overflow-y: auto;
}

.tag-row {
  position: relative;
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 40px;
  padding: 4px 6px;
  border-bottom: 1px solid color-mix(in srgb, var(--line) 50%, transparent);
}

.tag-row.dropping {
  background: var(--tint-10);
  outline: 1px dashed var(--accent);
}

.grip {
  color: var(--text-3);
  cursor: grab;
}

.color-dot {
  flex: none;
  width: 14px;
  height: 14px;
  border: 1px solid color-mix(in srgb, var(--line-strong) 70%, transparent);
  border-radius: 5px;
  background: var(--surface-input);
  cursor: pointer;
}

.color-dot:hover {
  border-color: var(--accent);
}

.name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: 12.5px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rename {
  flex: 1;
  min-width: 0;
  height: 26px;
  padding: 0 8px;
  border: 1px solid var(--accent);
  border-radius: 7px;
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 12px;
  outline: 0;
}

.count {
  flex: none;
  color: var(--text-3);
  font-size: 11px;
}

.op {
  display: grid;
  place-items: center;
  flex: none;
  width: 24px;
  height: 24px;
  border-radius: 6px;
  color: var(--text-3);
}

.op:hover {
  background: var(--hover);
  color: var(--text-1);
}

.op.remove:hover {
  background: var(--danger-tint);
  color: var(--danger);
}

.colors {
  position: absolute;
  top: calc(100% - 4px);
  left: 26px;
  z-index: 20;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 7px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--raised);
  box-shadow: 0 10px 24px var(--shadow);
}

.chip {
  display: grid;
  place-items: center;
  width: 18px;
  height: 18px;
  border: 1px solid color-mix(in srgb, #000000 14%, transparent);
  border-radius: 6px;
  cursor: pointer;
}

.chip.on {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}

.chip.none {
  background: var(--surface-input);
  color: var(--text-2);
  font-size: 9px;
}

.empty {
  margin: 24px 0;
  color: var(--text-3);
  font-size: 11.5px;
  text-align: center;
}

/* 新建 */
.new {
  flex: none;
  padding: 10px 16px 14px;
  border-top: 1px solid var(--line);
  background: var(--subtle);
}

.new-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.new-input {
  flex: 1;
  min-width: 0;
  height: 30px;
  padding: 0 10px;
  border: 1px solid var(--input-border);
  border-radius: 8px;
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 12.5px;
}

.new-input:focus {
  outline: 0;
  border-color: var(--accent);
}

.add-btn {
  display: flex;
  align-items: center;
  gap: 4px;
  height: 30px;
  padding: 0 12px;
  border: 1px solid var(--line);
  border-radius: 8px;
  color: var(--text-2);
  font-size: 12px;
}

.add-btn:hover:not(:disabled) {
  background: var(--hover);
  color: var(--text-1);
}

.add-btn:disabled {
  opacity: 0.45;
}

.new-colors {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 8px;
}

.new-label {
  color: var(--text-3);
  font-size: 11px;
}

.none-label {
  margin-left: auto;
}
</style>
