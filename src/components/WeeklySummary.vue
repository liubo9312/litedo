<script setup lang="ts">
// 本周归纳（F-14）：把本周（或当天）的待办整理成文字版，可复制去粘贴。
import { computed, onMounted, ref } from 'vue'
import { usePanelTeleport } from '../lib/panelTeleport'
import { invoke } from '@tauri-apps/api/core'
import Icon from './Icon.vue'
import { useUi } from '../stores/ui'

const ui = useUi()
const { target: tpTarget } = usePanelTeleport()

interface DayBucket {
  label: string
  date: string
  undone: string[]
  done: string[]
}

const emit = defineEmits<{ close: [] }>()

const days = ref<DayBucket[]>([])
const loading = ref(true)
const copied = ref<'day' | 'week' | null>(null)

const WEEK_LABELS = ['周一', '周二', '周三', '周四', '周五', '周六', '周日']

function iso(day: Date): string {
  return `${day.getFullYear()}-${String(day.getMonth() + 1).padStart(2, '0')}-${String(day.getDate()).padStart(2, '0')}`
}

onMounted(async () => {
  // 本周范围（周一起）与今天的待办一起拉
  const today = new Date()
  const monday = new Date(today.getFullYear(), today.getMonth(), today.getDate() - ((today.getDay() + 6) % 7))
  const start = iso(monday)
  const end = iso(new Date(monday.getFullYear(), monday.getMonth(), monday.getDate() + 6))
  const week = (await invoke('todos_range', { start, end })) as { id: string; title: string; dueDate: string | null; done: boolean; steps: { title: string; done: boolean; children: unknown[] }[] }[]
  const buckets: DayBucket[] = []
  for (let i = 0; i < 7; i++) {
    const day = iso(new Date(monday.getFullYear(), monday.getMonth(), monday.getDate() + i))
    const label = i === 6 ? '周日' : WEEK_LABELS[i]
    const rows = week.filter((t) => t.dueDate === day)
    buckets.push({
      label: `${label}`,
      date: day,
      undone: rows.filter((t) => !t.done).map((t) => t.title),
      done: rows.filter((t) => t.done).map((t) => t.title),
    })
  }
  days.value = buckets
  void today
  loading.value = false
})

function dayText(bucket: DayBucket): string {
  const lines: string[] = [`${bucket.label}（${bucket.date.slice(5).replace('-', '.')}）：未完成 ${bucket.undone.length} / 已完成 ${bucket.done.length}`]
  if (bucket.undone.length) lines.push(`未完成：${bucket.undone.join('；')}`)
  if (bucket.done.length) lines.push(`已完成：${bucket.done.join('；')}`)
  if (!bucket.undone.length && !bucket.done.length) lines.push('当天暂无待办。')
  return lines.join('\n')
}

function weekText(): string {
  return days.value.map(dayText).join('\n\n')
}

async function copy(text: string, what: 'day' | 'week') {
  try {
    await navigator.clipboard.writeText(text)
    copied.value = what
    ui.notify(what === 'day' ? '当天归纳已复制' : '周报已复制，可直接粘贴到文档或聊天。')
    window.setTimeout(() => (copied.value = null), 1600)
  } catch {
    ui.notify('复制失败')
  }
}
</script>

<template>
  <!-- 挂进面板：不压页签栏，见 NoteCreateDialog -->
  <Teleport :to="tpTarget">
    <div class="scrim" @mousedown.self="emit('close')">
      <div class="panel">
        <header class="head">
          <b>本周待办归纳</b>
          <button class="close" title="关闭周报" @click="emit('close')"><Icon name="close" :size="14" /></button>
        </header>
        <div class="grid">
          <template v-if="!loading">
            <div v-for="bucket in days" :key="bucket.date" class="day">
              <p class="day-label">{{ bucket.label }}</p>
              <p v-if="!bucket.undone.length && !bucket.done.length" class="none">当天暂无待办。</p>
              <template v-else>
                <p v-if="bucket.undone.length" class="group undone">未完成</p>
                <p v-for="title in bucket.undone" :key="'u' + title" class="item undone">{{ title }}</p>
                <p v-if="bucket.done.length" class="group done">已完成</p>
                <p v-for="title in bucket.done" :key="'d' + title" class="item done">{{ title }}</p>
              </template>
            </div>
          </template>
          <p v-else class="none">正在读取…</p>
        </div>
        <p class="note">复制后可粘贴到文档或聊天中继续整理</p>
        <footer class="foot">
          <button class="btn" @click="copy(dayText(days[4] ?? { label: '周五', date: '', undone: [], done: [] } as DayBucket), 'day')">复制当天</button>
          <button class="btn primary" @click="copy(weekText(), 'week')">复制内容</button>
        </footer>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.scrim {
  position: absolute;
  inset: 0;
  z-index: 64;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgb(0 0 0 / 32%);
}

.panel {
  display: flex;
  flex-direction: column;
  width: min(720px, calc(100% - 48px));
  max-height: calc(100vh - 60px);
  padding: 14px 16px;
  border: 1px solid var(--line);
  border-radius: calc(10px * var(--scale));
  background: var(--raised);
  box-shadow: 0 16px 36px var(--shadow);
}

.head {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 10px;
}

.head b {
  color: var(--text-1);
  font-size: calc(13px * var(--scale));
}

.close {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  border-radius: calc(5px * var(--scale));
  color: var(--text-3);
}

.close:hover {
  background: var(--hover);
  color: var(--text-1);
}

.grid {
  display: grid;
  flex: 1;
  min-height: 0;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  gap: 6px;
  overflow-y: auto;
}

.day {
  min-width: 0;
  padding: 6px;
  border: 1px solid color-mix(in srgb, var(--line) 70%, transparent);
  border-radius: calc(8px * var(--scale));
}

.day-label {
  margin: 0 0 4px;
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
  font-weight: 600;
}

.group {
  margin: 4px 0 2px;
  color: var(--text-3);
  font-size: calc(10px * var(--scale));
}

.group.done {
  color: var(--ok, #5b8c5a);
}

.item {
  margin: 0 0 2px;
  overflow: hidden;
  color: var(--text-2);
  font-size: calc(10.5px * var(--scale));
  text-overflow: ellipsis;
  white-space: nowrap;
}

.item.done {
  color: var(--completed-text);
  text-decoration: line-through;
}

.none {
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
}

.note {
  flex: none;
  margin: 8px 0 0;
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
}

.foot {
  display: flex;
  flex: none;
  justify-content: flex-end;
  gap: calc(8px * var(--scale));
  margin-top: 10px;
}

.btn {
  height: calc(26px * var(--scale));
  padding: 0 calc(12px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.btn.primary {
  border-color: transparent;
  background: var(--accent);
  color: var(--on-accent);
}
</style>
