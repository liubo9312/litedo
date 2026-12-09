<script setup lang="ts">
// 每日日志窗口：收集当天完成/明日计划 → 可编辑 Markdown → 推到飞书草稿（个人云空间，仅自己可见）。
// 推送成功后文档链接随本地存档一起记下来；没配授权也能复制去粘贴（降级路径）。
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { api, messageOf } from '../lib/api'
import { todayString } from '../lib/date'
import type { DailyLogCollected, DailyLogRecord, FeishuStatus } from '../types'
import { useSettings } from '../stores/settings'
import { useUi } from '../stores/ui'
import ConfirmDialog from '../components/ConfirmDialog.vue'
import DateTimePickDialog from '../components/DateTimePickDialog.vue'
import Icon from '../components/Icon.vue'
import Toast from '../components/Toast.vue'

const ui = useUi()
// 新窗口铁律：先 settings.load() 挂主题变量，不调 = 整窗白底无样式
const settings = useSettings()

const day = ref(todayString())
const today = todayString()
const markdown = ref('')
const record = ref<DailyLogRecord | null>(null)
const history = ref<DailyLogRecord[]>([])
const status = ref<FeishuStatus | null>(null)
const dirty = ref(false)
const pushing = ref(false)
const loaded = ref(false)
const dateDlg = ref(false)
const editorEl = ref<HTMLTextAreaElement | null>(null)
let unlistenAuth: UnlistenFn | undefined

/** 插入图片：拷进数据目录，在光标处放 markdown 占位符；推送时 Rust 会把图嵌进 docx */
async function insertImage() {
  const { open } = await import('@tauri-apps/plugin-dialog')
  const picked = await open({ title: '插入图片', multiple: true, filters: [{ name: '图片', extensions: ['png', 'jpg', 'jpeg', 'webp'] }] })
  if (!picked) return
  const paths = Array.isArray(picked) ? picked : [picked]
  try {
    const placeholders = await api.dailyLog.addImages(day.value, paths)
    const snippet = placeholders.map((p) => `![图片](${p})`).join('\n')
    const el = editorEl.value
    if (el && el.selectionStart != null) {
      const start = el.selectionStart
      markdown.value = `${markdown.value.slice(0, start)}${snippet}\n${markdown.value.slice(el.selectionEnd)}`
      void nextTick(() => {
        el.focus()
        const pos = start + snippet.length + 1
        el.setSelectionRange(pos, pos)
      })
    } else {
      markdown.value = `${markdown.value}
${snippet}
`
    }
    dirty.value = true
  } catch (error) {
    ui.notify(messageOf(error))
  }
}

/** 文档标题：12-09 工作日志 */
const docTitle = computed(() => `${day.value.slice(5)} 工作日志`)
const isToday = computed(() => day.value === today)
const pushState = computed(() => {
  if (pushing.value) return '正在推送…'
  if (record.value?.feishuUrl) return '已推送飞书'
  return dirty.value ? '有未保存的修改' : '本地已保存'
})

/** 日志模板：三段结构（内容/计划/心得），收集结果按序号排好 */
function buildMarkdown(rows: DailyLogCollected[]): string {
  const done = rows.filter((row) => row.done)
  const plan = rows.filter((row) => !row.done)
  const lines: string[] = ['# 今日工作内容', '']
  if (done.length) {
    done.forEach((row, index) => lines.push(`${index + 1}. ${row.title}`))
  } else {
    lines.push('（今天还没有完成的待办）')
  }
  lines.push('', '# 明日工作计划', '')
  if (plan.length) {
    plan.forEach((row, index) => lines.push(`${index + 1}. ${row.title}`))
  } else {
    lines.push('（今天和明天还没有待办的安排）')
  }
  lines.push('', '# 工作心得', '', '')
  return lines.join('\n')
}

async function refreshStatus() {
  try {
    status.value = await api.feishu.status()
  } catch {
    status.value = null
  }
}

async function refreshHistory() {
  try {
    history.value = await api.dailyLog.list()
  } catch {
    history.value = []
  }
}

/** 从待办重新收集生成（覆盖现有编辑内容） */
async function regenerate() {
  const rows = await api.dailyLog.collect(day.value)
  markdown.value = buildMarkdown(rows)
  dirty.value = true
}

/** 进入某天：有存档读存档，没有就现场收集 */
async function loadDay(next: string) {
  day.value = next
  try {
    const existing = await api.dailyLog.get(next)
    if (existing) {
      record.value = existing
      markdown.value = existing.markdown
      dirty.value = false
    } else {
      record.value = null
      await regenerate()
    }
  } catch (error) {
    ui.notify(messageOf(error))
  }
}

/** 切到另一天（未保存先问一次） */
async function switchTo(next: string) {
  if (!next || next === day.value) return
  if (dirty.value) {
    const ok = await ui.ask({
      title: '切换日期',
      text: '当前日志还没保存，切换后修改会丢失。要保存吗？',
      confirmLabel: '保存并切换',
      cancelLabel: '不保存',
    })
    if (ok) await saveDraft()
  }
  await loadDay(next)
}

/** 日历弹窗选完日期 */
async function onDatePicked(payload: { date: string | null }) {
  dateDlg.value = false
  if (!payload.date) return
  await switchTo(payload.date)
}

async function saveDraft() {
  try {
    record.value = await api.dailyLog.save({
      day: day.value,
      markdown: markdown.value,
      feishuUrl: null,
      feishuToken: null,
      pushedAt: null,
    })
    dirty.value = false
    await refreshHistory()
    ui.notify('日志已保存到本地')
  } catch (error) {
    ui.notify(messageOf(error))
  }
}

async function copyMarkdown() {
  try {
    await navigator.clipboard.writeText(markdown.value)
    ui.notify('已复制，可粘贴到飞书文档或聊天窗口')
  } catch {
    ui.notify('复制失败')
  }
}

/** 推送：未保存先存，再走飞书导入；成功后把文档链接记进当天的存档 */
async function pushToFeishu() {
  if (pushing.value) return
  if (!status.value?.configured) {
    ui.notify('先到「设置 → 飞书」填写应用凭证', '打开设置', () => api.settingsWindow.toggle())
    return
  }
  if (!status.value?.authorized) {
    ui.notify('还没有完成飞书授权，先去设置里授权', '打开设置', () => api.settingsWindow.toggle())
    return
  }
  if (!markdown.value.trim()) {
    ui.notify('日志内容是空的，先写点什么再推')
    return
  }
  pushing.value = true
  try {
    if (dirty.value || !record.value) {
      record.value = await api.dailyLog.save({
        day: day.value,
        markdown: markdown.value,
        feishuUrl: null,
        feishuToken: null,
        pushedAt: null,
      })
      dirty.value = false
    }
    const result = await api.feishu.pushLog(day.value, docTitle.value, markdown.value)
    record.value = await api.dailyLog.save({
      day: day.value,
      markdown: markdown.value,
      feishuUrl: result.url,
      feishuToken: result.token,
      pushedAt: localStamp(),
    })
    await refreshHistory()
    ui.notify('已推送到飞书草稿（仅自己可见），编辑后可再共享', '打开文档', () => openDoc(result.url))
  } catch (error) {
    ui.notify(messageOf(error))
  } finally {
    pushing.value = false
  }
}

/** 本机时间戳（YYYY-MM-DDTHH:mm:SS），和库里其他时间戳一个格式 */
function localStamp(): string {
  const d = new Date()
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`
}

async function openDoc(url?: string) {
  const target = url ?? record.value?.feishuUrl
  if (!target) return
  try {
    await api.feishu.openUrl(target)
  } catch (error) {
    ui.notify(messageOf(error))
  }
}

async function regenerateConfirmed() {
  if (!dirty.value) {
    await regenerate()
    return
  }
  const ok = await ui.ask({
    title: '重新收集',
    text: '会用待办数据重新生成日志，当前编辑的内容会被覆盖。继续吗？',
    confirmLabel: '重新生成',
  })
  if (ok) await regenerate()
}

async function removeHistory(item: DailyLogRecord) {
  const pushedNote = item.feishuUrl ? '；已推送的飞书文档不受影响，需要的话在飞书里删除' : ''
  const ok = await ui.ask({
    title: '删除日志',
    text: `删除 ${item.day.slice(5)} 的本地日志记录${pushedNote}？`,
    confirmLabel: '删除',
    danger: true,
  })
  if (!ok) return
  try {
    await api.dailyLog.remove(item.day)
    if (item.day === day.value) {
      // 正在看的这篇被删了：重新收集生成一份新草稿
      record.value = null
      dirty.value = false
      await regenerate()
    }
    await refreshHistory()
    ui.notify('本地日志记录已删除')
  } catch (error) {
    ui.notify(messageOf(error))
  }
}

function onEdit() {
  dirty.value = true
}

onMounted(async () => {
  // 主题变量（皮肤/字号/颜色）必须最先挂上，否则整窗白底
  await settings.load()
  unlistenAuth = await listen<{ ok: boolean; message: string }>('feishu-auth-changed', (event) => {
    ui.notify(event.payload.message)
    void refreshStatus()
  })
  await loadDay(today)
  await Promise.all([refreshStatus(), refreshHistory()])
  loaded.value = true
})

onUnmounted(() => unlistenAuth?.())
</script>

<template>
  <div class="dl">
    <header class="bar" data-tauri-drag-region>
      <span class="bar-title" data-tauri-drag-region>每日日志</span>
      <button class="date-btn" title="选择日志日期" @click="dateDlg = true">{{ day }}</button>
      <button
        v-if="!isToday"
        class="chip"
        title="回到今天"
        @click="switchTo(today)"
      >
        回今天
      </button>
      <span class="flex" data-tauri-drag-region />
      <button
        class="feishu"
        :class="{ ok: status?.authorized }"
        :title="status?.authorized ? `已授权：${status.name}；文档落在云空间「${status.folder}」文件夹` : '点击去设置里配置飞书授权'"
        @click="ui.perform(() => api.settingsWindow.toggle())"
      >
        <Icon name="send" :size="13" />
        {{ status?.authorized ? status.name : '未授权' }}
      </button>
      <button class="close" title="关闭日志窗口" @click="api.dailyLog.hide()"><Icon name="close" :size="14" /></button>
    </header>

    <div class="body">
      <section class="editor">
        <div class="editor-head">
          <div class="editor-meta">
            <b>{{ docTitle }}</b>
            <span class="state" :class="{ pushed: !!record?.feishuUrl, dirty: dirty && !pushing }">{{ pushState }}</span>
          </div>
          <div class="head-btns">
            <button class="pill" title="插入图片（推送时嵌进飞书文档）" @click="insertImage">图片</button>
            <button class="pill" title="按今天的待办完成情况重新生成" @click="regenerateConfirmed">重新收集</button>
          </div>
        </div>
        <textarea
          ref="editorEl"
          v-model="markdown"
          class="content"
          spellcheck="false"
          placeholder="今日工作内容、明日工作计划和工作心得，都会作为文档正文推到飞书。"
          @input="onEdit"
        />
        <footer class="foot">
          <span class="hint">推到飞书的是个人云空间的新文档，仅自己可见；标题、列表会保留格式。</span>
          <div class="foot-btns">
            <button class="pill" @click="copyMarkdown">复制</button>
            <button class="pill" :disabled="pushing || !loaded" @click="saveDraft">存草稿</button>
            <button class="pill accent" :disabled="pushing || !loaded" @click="pushToFeishu">
              {{ pushing ? '正在推送…' : record?.feishuUrl ? '再次推送' : '推送到飞书' }}
            </button>
          </div>
        </footer>
        <div v-if="record?.feishuUrl" class="pushed-row">
          <span class="ok-dot" />
          <span>草稿已就绪：{{ record.pushedAt?.slice(0, 16).replace('T', ' ') }}</span>
          <button class="link" @click="openDoc()">打开飞书文档</button>
        </div>
      </section>

      <aside class="hist">
        <p class="hist-title">近期日志</p>
        <p v-if="!history.length" class="hist-empty">还没有写过日志。</p>
        <div
          v-for="item in history"
          :key="item.day"
          class="hist-item"
          :class="{ active: item.day === day }"
        >
          <button class="hist-main" @click="switchTo(item.day)">
            <span class="hist-day">{{ item.day.slice(5) }}</span>
            <span class="hist-state" :class="{ pushed: !!item.feishuUrl }">{{ item.feishuUrl ? '已推' : '草稿' }}</span>
          </button>
          <button class="hist-del" title="删除本地日志记录" @click="removeHistory(item)"><Icon name="close" :size="10" /></button>
        </div>
      </aside>
    </div>

    <DateTimePickDialog
      v-if="dateDlg"
      mode="date"
      title="选择日志日期"
      :initial-date="day"
      @confirm="onDatePicked"
      @clear="dateDlg = false"
      @close="dateDlg = false"
    />
    <ConfirmDialog />
    <Toast />
  </div>
</template>

<style scoped>
/* 无边框窗口要自己画边界：留 6px 给圆角和描边（同 TagManagerApp） */
.dl {
  display: flex;
  flex-direction: column;
  height: calc(100vh - 12px);
  margin: 6px;
  overflow: hidden;
  border: 1px solid var(--panel-border);
  border-radius: calc(12px * var(--scale));
  background: var(--surface-panel);
  color: var(--text-1);
}

.bar {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  height: 40px;
  padding: 0 10px;
  border-bottom: 1px solid var(--line);
  background: var(--surface-title);
  -webkit-user-select: none;
  user-select: none;
}

.bar-title {
  color: var(--text-1);
  font-size: calc(13px * var(--scale));
  font-weight: 700;
}

.date-btn {
  height: 26px;
  padding: 0 9px;
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  background: var(--surface-panel);
  color: var(--text-1);
  font-size: calc(11px * var(--scale));
  font-variant-numeric: tabular-nums;
}

.date-btn:hover {
  background: var(--hover);
  border-color: var(--line-strong);
}

.chip {
  height: 24px;
  padding: 0 8px;
  border: 1px solid var(--line);
  border-radius: 999px;
  color: var(--text-2);
  font-size: calc(10.5px * var(--scale));
}

.chip:hover {
  background: var(--hover);
  color: var(--text-1);
}

.flex {
  flex: 1;
}

.feishu {
  display: flex;
  align-items: center;
  gap: 5px;
  height: 26px;
  padding: 0 9px;
  border: 1px solid var(--line);
  border-radius: 999px;
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
}

.feishu.ok {
  border-color: color-mix(in srgb, var(--ok, #5b8c5a) 45%, var(--line));
  color: var(--ok, #5b8c5a);
}

.feishu:hover {
  background: var(--hover);
}

.close {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  border-radius: calc(6px * var(--scale));
  color: var(--text-3);
}

.close:hover {
  background: var(--hover);
  color: var(--text-1);
}

.body {
  display: flex;
  flex: 1;
  min-height: 0;
  gap: 12px;
  padding: 12px 14px;
}

.editor {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
}

.editor-head {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 8px;
}

.editor-meta {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 0;
}

.editor-meta b {
  color: var(--text-1);
  font-size: calc(13px * var(--scale));
}

.head-btns {
  display: flex;
  flex: none;
  align-items: center;
  gap: calc(8px * var(--scale));
}

.state {
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
  white-space: nowrap;
}

.state.dirty {
  color: var(--warn, #b98a2f);
}

.state.pushed {
  color: var(--ok, #5b8c5a);
}

.pill {
  height: 26px;
  padding: 0 calc(12px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
  white-space: nowrap;
}

.pill:hover {
  background: var(--hover);
  color: var(--text-1);
}

.pill:disabled {
  opacity: 0.5;
}

.pill.accent {
  border-color: transparent;
  background: var(--accent);
  color: var(--on-accent);
}

.pill.accent:hover {
  background: var(--accent);
  filter: brightness(1.05);
  color: var(--on-accent);
}

.content {
  display: block;
  flex: 1;
  min-height: 0;
  padding: 10px 12px;
  border: 1px solid var(--line);
  border-radius: calc(10px * var(--scale));
  background: color-mix(in srgb, var(--raised, var(--panel)) 70%, transparent);
  color: var(--text-1);
  font-size: calc(12.5px * var(--scale));
  font-family: inherit;
  line-height: 1.7;
  resize: none;
  outline: none;
}

.content:focus {
  border-color: color-mix(in srgb, var(--accent) 55%, var(--line));
}

.foot {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  margin-top: 10px;
}

.hint {
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
}

.foot-btns {
  display: flex;
  flex: none;
  align-items: center;
  gap: calc(8px * var(--scale));
}

.pushed-row {
  display: flex;
  flex: none;
  align-items: center;
  gap: 6px;
  margin-top: 8px;
  color: var(--ok, #5b8c5a);
  font-size: calc(10.5px * var(--scale));
}

.ok-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--ok, #5b8c5a);
}

.link {
  color: var(--accent-strong);
  font-size: calc(10.5px * var(--scale));
  text-decoration: underline;
  text-underline-offset: 2px;
}

.hist {
  display: flex;
  flex: none;
  flex-direction: column;
  min-height: 0;
  width: 148px;
}

.hist-title {
  margin: 0 0 6px;
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
  font-weight: 600;
}

.hist-empty {
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
}

.hist-item {
  display: flex;
  align-items: center;
  min-height: 28px;
  border-radius: calc(7px * var(--scale));
}

.hist-item:hover {
  background: var(--hover);
}

.hist-item.active {
  background: var(--tint-16);
}

.hist-main {
  display: flex;
  flex: 1;
  min-width: 0;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  height: 28px;
  padding: 0 2px 0 8px;
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
  text-align: left;
}

.hist-item.active .hist-main {
  color: var(--accent-strong);
  font-weight: 600;
}

/* 悬停才出现的删除钮，默认透明不占布局变化 */
.hist-del {
  display: grid;
  place-items: center;
  flex: none;
  width: 18px;
  height: 18px;
  margin-right: 2px;
  border-radius: calc(5px * var(--scale));
  color: var(--text-3);
  opacity: 0;
}

.hist-item:hover .hist-del {
  opacity: 1;
}

.hist-del:hover {
  background: color-mix(in srgb, var(--danger) 14%, transparent);
  color: var(--danger);
}

.hist-day {
  font-variant-numeric: tabular-nums;
}

.hist-state {
  color: var(--text-3);
  font-size: calc(10px * var(--scale));
}

.hist-state.pushed {
  color: var(--ok, #5b8c5a);
}
</style>
