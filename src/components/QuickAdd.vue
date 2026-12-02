<script setup lang="ts">
// 输入框（TD-02）：占位文字随视图变化；Enter 创建，Shift+Enter 换行，也可以点纸飞机。
// 批量粘贴（E-06）：往空输入框粘贴带编号/项目符号的多行文字，弹预览核对后批量创建。
import { computed, nextTick, ref } from 'vue'
import { useTodos } from '../stores/todos'
import { useSettings } from '../stores/settings'
import { useUi } from '../stores/ui'
import Icon from './Icon.vue'

const todos = useTodos()
const settings = useSettings()
const ui = useUi()

const text = ref('')
const field = ref<HTMLTextAreaElement | null>(null)
const busy = ref(false)

const PLACEHOLDERS: Partial<Record<string, string>> = {
  today: '添加今日待办',
  week: '添加今日待办',
  month: '添加今日待办',
  unscheduled: '添加待安排事项',
  list: '添加清单待办',
}

const placeholder = computed(() => `${PLACEHOLDERS[todos.view] ?? ''}  Enter 创建，Shift+Enter 换行`)

async function resize() {
  await nextTick()
  const node = field.value
  if (!node) return
  node.style.height = 'auto'
  node.style.height = `${Math.min(node.scrollHeight, 76)}px`
}

async function submit() {
  const value = text.value.trim()
  if (!value || busy.value) return
  busy.value = true
  text.value = ''
  await resize()
  // 创建后的提示（E-03）：成功“已添加”，失败“创建失败”
  const ok = await ui.perform(() => todos.add(value))
  ui.notify(ok ? '已添加，可继续输入' : '创建失败，请重试')
  busy.value = false
  field.value?.focus()
}

function onKeydown(event: KeyboardEvent) {
  // E-07：Tab 补入计算结果
  if (event.key === 'Tab' && calcHint.value) {
    event.preventDefault()
    text.value = calcHint.value
    void resize()
    return
  }
  if (event.key !== 'Enter' || event.shiftKey) return
  // 输入法选字时按的 Enter 不算提交
  if (event.isComposing || event.keyCode === 229) return
  event.preventDefault()
  submit()
}

// ---- E-11 快速录音：输入框为空且开了开关时出现麦克风入口 ----
const recording = ref(false)
let recorder: MediaRecorder | null = null
let chunks: Blob[] = []

async function toggleRecord() {
  if (recording.value) {
    recorder?.stop()
    return
  }
  try {
    const stream = await navigator.mediaDevices.getUserMedia({ audio: true })
    recorder = new MediaRecorder(stream)
    chunks = []
    recorder.ondataavailable = (e) => {
      if (e.data.size) chunks.push(e.data)
    }
    recorder.onstop = async () => {
      stream.getTracks().forEach((t) => t.stop())
      const blob = new Blob(chunks, { type: recorder?.mimeType || 'audio/webm' })
      recording.value = false
      try {
        const { saveRecording } = await import('../lib/recordings')
        const saved = await saveRecording(blob)
        ui.notify(`已保存录音 ${saved.name}`)
      } catch (error) {
        ui.notify(messageOf(error))
      }
    }
    recorder.start()
    recording.value = true
  } catch {
    ui.notify('无法访问麦克风，请检查系统权限')
  }
}

// ---- E-07 数学表达式：输入 3*4 等出现浅色“计算结果 12”，Tab 补入 ----
const calcHint = computed(() => evalCalc(text.value))

function fmtNum(v: number): string {
  const r = Math.round(v * 1000) / 1000
  return String(r)
}

/** 纯四则运算（只放行数字与运算符字符） */
function evalArith(expr: string): string | null {
  if (!/^[\d.+\-*/() ]+$/.test(expr) || !/[+\-*/]/.test(expr)) return null
  try {
    const v = Function(`"use strict"; return (${expr})`)()
    return typeof v === 'number' && Number.isFinite(v) ? fmtNum(v) : null
  } catch {
    return null
  }
}

const UNITS: Record<string, { base: string; factor: number }> = {
  kg: { base: 'g', factor: 1000 }, g: { base: 'g', factor: 1 }, t: { base: 'g', factor: 1000000 },
  '斤': { base: 'g', factor: 500 }, '两': { base: 'g', factor: 50 },
  km: { base: 'm', factor: 1000 }, m: { base: 'm', factor: 1 }, cm: { base: 'm', factor: 0.01 }, mm: { base: 'm', factor: 0.001 },
  '㎡': { base: '㎡', factor: 1 },
  l: { base: 'ml', factor: 1000 }, ml: { base: 'ml', factor: 1 },
  '元': { base: '元', factor: 1 }, '块': { base: '元', factor: 1 },
}
const UNIT_RE = '(\\d+(?:\\.\\d+)?)(km|kg|cm|mm|ml|㎡|斤|两|元|块|g|t|m|l)'

/** 同量纲单位加减：2kg+500g → 2.5g…（基准单位输出） */
function evalUnits(expr: string): string | null {
  if (!new RegExp(`^${UNIT_RE}(\\s*[\\+ \\-]\\s*${UNIT_RE})+$`, 'i').test(expr)) return null
  const re = new RegExp(UNIT_RE, 'gi')
  let sum = 0
  let firstU: string | null = null
  let base: string | null = null
  let sign = 1
  let lastEnd = 0
  let m: RegExpExecArray | null
  while ((m = re.exec(expr))) {
    const between = expr.slice(lastEnd, m.index)
    if (between.includes('-')) sign = -1
    else if (between.includes('+')) sign = 1
    const rawUnit = m[2]
    const u = UNITS[rawUnit.toLowerCase()] ?? UNITS[rawUnit]
    if (!u) return null
    if (base === null) {
      base = u.base
      firstU = rawUnit
    } else if (base !== u.base) return null
    sum += sign * parseFloat(m[1]) * u.factor
    lastEnd = m.index + m[0].length
  }
  if (base === null || firstU === null) return null
  const u0 = UNITS[firstU.toLowerCase()] ?? UNITS[firstU]
  return `${fmtNum(sum / u0.factor)}${firstU}`
}

/** 折扣：100元8折 → 80元 */
function evalDiscount(expr: string): string | null {
  const m = expr.match(/^(\d+(?:\.\d+)?)元(\d(?:\.\d+)?)折$/)
  if (!m) return null
  return `${fmtNum(parseFloat(m[1]) * parseFloat(m[2]) / 10)}元`
}

/** 百分比：200的10% → 20 */
function evalPercent(expr: string): string | null {
  const m = expr.match(/^(\d+(?:\.\d+)?)的(\d+(?:\.\d+)?)%$/)
  if (!m) return null
  return fmtNum(parseFloat(m[1]) * parseFloat(m[2]) / 100)
}

function evalCalc(raw: string): string | null {
  const expr = raw.trim()
  if (!expr || expr.length > 80) return null
  return evalArith(expr) ?? evalDiscount(expr) ?? evalPercent(expr) ?? evalUnits(expr)
}

// ---- 批量粘贴（E-06）----

/** 粘贴预览条目：null = 不显示 */
const pastePreview = ref<{ title: string; notes: string }[] | null>(null)

/** 解析粘贴的多行文字：去掉编号/项目符号当新条目，不带符号的续行进上一条详情 */
function parsePaste(raw: string): { title: string; notes: string }[] {
  const out: { title: string; notes: string }[] = []
  let current: { title: string; notes: string } | null = null
  for (const rawLine of raw.split(/\r?\n/)) {
    const line = rawLine.trim()
    if (!line) continue
    const stripped = line.replace(/^(?:\d{1,3}[.、)）]\s*|[-*•·]\s+|[(（]\d{1,3}[)）]\s*)/, '')
    const startsItem = stripped !== line
    if (startsItem || !current) {
      current = { title: stripped.slice(0, 60), notes: '' }
      out.push(current)
      continue
    }
    current.notes += (current.notes ? '\n' : '') + line
  }
  // 超出 60 字的部分从标题挪进详情（E-06）
  for (const item of out) {
    if (item.title.length > 60) {
      item.notes = item.title.slice(60) + (item.notes ? '\n' + item.notes : '')
      item.title = item.title.slice(0, 60)
    }
  }
  return out
}

function onPaste(event: ClipboardEvent) {
  if (text.value.trim()) return // 只在空输入框时接管
  const raw = event.clipboardData?.getData('text') ?? ''
  if (raw.split(/\r?\n/).filter((l) => l.trim()).length < 2) return
  const parsed = parsePaste(raw)
  if (parsed.length < 2) return
  event.preventDefault()
  pastePreview.value = parsed
}

async function confirmPaste() {
  const items = pastePreview.value ?? []
  pastePreview.value = null
  if (!items.length) return
  busy.value = true
  const ok = await ui.perform(async () => {
    for (const item of items) await todos.add(item.title, item.notes ? { notes: item.notes } : {})
  })
  ui.notify(ok ? `已创建 ${items.length} 条待办` : '创建失败，请重试')
  busy.value = false
  field.value?.focus()
}
</script>

<template>
  <div class="quickadd">
    <textarea
      ref="field"
      v-model="text"
      class="input"
      rows="1"
      :placeholder="placeholder"
      @keydown="onKeydown"
      @input="resize"
      @paste="onPaste"
    />
    <!-- E-07 计算结果提示 -->
    <div v-if="calcHint" class="calc-hint">
      <span>计算结果 {{ calcHint }}</span>
      <span class="calc-tab">Tab 补入</span>
    </div>
    <button
      v-if="settings.current?.quickRecord && !text.trim()"
      class="mic"
      :class="{ rec: recording }"
      :title="recording ? '停止录音' : '快速录音'"
      @click="toggleRecord"
    >{{ recording ? '⏹' : '🎤' }}</button>
    <button class="send" :disabled="!text.trim() || busy" title="创建" @click="submit">
      <Icon name="send" :size="16" :stroke="1.7" />
    </button>

    <!-- 粘贴待办预览（E-06） -->
    <div v-if="pastePreview" class="paste-pop">
      <p class="paste-title">粘贴待办预览（{{ pastePreview.length }} 条）</p>
      <div class="paste-list">
        <div v-for="(item, index) in pastePreview" :key="index" class="paste-item">
          <span class="paste-name">{{ item.title }}</span>
          <span v-if="item.notes" class="paste-notes">{{ item.notes }}</span>
        </div>
      </div>
      <div class="paste-foot">
        <button class="paste-btn" @click="pastePreview = null">取消</button>
        <button class="paste-btn primary" @click="confirmPaste">创建</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.quickadd {
  position: relative;

/* E-07 计算提示 */
/* E-11 快速录音入口 */
.mic {
  display: grid;
  place-items: center;
  width: 26px;
  height: 26px;
  margin-right: 2px;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--text-3);
  font-size: 13px;
}

.mic:hover {
  background: var(--hover);
  color: var(--text-1);
}

.mic.rec {
  background: #e05a5a;
  color: #fff;
  animation: mic-pulse 1.1s ease infinite;
}

@keyframes mic-pulse {
  0%, 100% { transform: scale(1); }
  50% { transform: scale(1.12); }
}

.calc-hint {
  position: absolute;
  right: 40px;
  bottom: -20px;
  display: flex;
  align-items: center;
  gap: 6px;
  color: var(--text-3);
  font-size: 11px;
  pointer-events: none;
}

.calc-tab {
  padding: 0 5px;
  border: 1px solid color-mix(in srgb, var(--line) 80%, transparent);
  border-radius: 3px;
  font-size: 10px;
}

  display: flex;
  flex: none;
  align-items: center;
  gap: calc(7px * var(--scale));
  margin: calc(10px * var(--scale)) var(--pad-x) 2px;
  padding: calc(5px * var(--scale)) calc(6px * var(--scale)) calc(5px * var(--scale)) calc(9px * var(--scale));
  border: 1px solid color-mix(in srgb, var(--accent) 30%, var(--line));
  border-radius: var(--r-control);
  /* 输入框底色照原版公式：浅色皮肤 35% 输入色混白，深色皮肤 90% 混白（见 skins.ts） */
  background: color-mix(in srgb, var(--composer-bg) calc(var(--panel-opacity) * 100%), transparent);
  box-shadow: 0 calc(2px * var(--scale)) calc(8px * var(--scale)) color-mix(in srgb, var(--accent) 8%, transparent);
}

.quickadd:focus-within {
  border-color: color-mix(in srgb, var(--accent) 55%, transparent);
  box-shadow: 0 0 0 calc(3px * var(--scale)) color-mix(in srgb, var(--accent) 12%, transparent);
}

.input {
  font-family: var(--app-font);
  font-size: calc(13px * var(--body-scale, 1));
  display: block;
  flex: 1;
  min-width: 0;
  min-height: 28px;
  max-height: 76px;
  padding: calc(4px * var(--scale)) 0;
  border: 0;
  outline: 0;
  resize: none;
  background: transparent;
  color: var(--text-1);
  line-height: calc(19px * var(--scale));
  -webkit-user-select: text;
  user-select: text;
  cursor: text;
}

.input::placeholder {
  color: var(--composer-placeholder);
}

.send {
  display: grid;
  place-items: center;
  flex: none;
  width: calc(28px * var(--scale));
  height: calc(28px * var(--scale));
  border-radius: calc(8px * var(--scale));
  background: color-mix(in srgb, color-mix(in srgb, var(--accent) 16%, var(--input)) calc(var(--panel-opacity) * 100%), transparent);
  color: var(--accent-strong);
  transition: background-color 0.12s ease;
}

.send:not(:disabled):hover {
  background: color-mix(in srgb, color-mix(in srgb, var(--accent) 24%, var(--input)) calc(var(--panel-opacity) * 100%), transparent);
}

.send:disabled {
  opacity: 0.38;
  cursor: default;
}

/* 粘贴预览（E-06）：从输入框下缘展开 */
.paste-pop {
  position: absolute;
  top: calc(100% + 6px);
  left: 0;
  right: 0;
  z-index: 40;
  padding: 10px;
  border: 1px solid var(--line);
  border-radius: calc(10px * var(--scale));
  background: var(--raised);
  box-shadow: 0 12px 28px var(--shadow);
}

.paste-title {
  margin: 0 0 6px;
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.paste-list {
  max-height: 200px;
  overflow-y: auto;
}

.paste-item {
  padding: 3px 4px;
}

.paste-name {
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
}

.paste-notes {
  display: block;
  margin-top: 2px;
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
  white-space: pre-wrap;
}

.paste-foot {
  display: flex;
  justify-content: flex-end;
  gap: calc(8px * var(--scale));
  margin-top: calc(8px * var(--scale));
}

.paste-btn {
  height: calc(24px * var(--scale));
  padding: 0 calc(10px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(6px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.paste-btn.primary {
  border-color: transparent;
  background: var(--accent);
  color: var(--on-accent);
}
</style>
