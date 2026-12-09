<script setup lang="ts">
// 独立便签窗口（L-24）：同一份 NoteDocument 在单独窗口里编辑。
// 原便签保留并同步（同一数据库写穿）；两个窗口改同一张便签时，后保存的会提示“另一窗口已更新”。
// 可置顶；关窗口不影响便签。
import { onMounted, ref } from 'vue'
import NoteDocument from './components/NoteDocument.vue'
import { useSettings } from './stores/settings'

const noteId = (window as unknown as { __LITEDO_NOTE_ID?: string }).__LITEDO_NOTE_ID ?? new URLSearchParams(location.search).get('noteId') ?? ''
const top = ref(false)
// 新窗口铁律：先 settings.load() 挂主题变量（不调 = 整窗白底无样式）
const settings = useSettings()

onMounted(() => settings.load())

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
