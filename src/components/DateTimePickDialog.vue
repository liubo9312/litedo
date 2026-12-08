<script setup lang="ts">
// 原版风格的日期/时间选择弹窗（本次更新）：
// - date 模式：农历日历 + 区间两次点选 + 今天/明天/后天/待安排 + 清除/确定安排
// - datetime 模式：日历 + 选择时分（步进器 + 当前时间），提醒/记录时间用
// - time 模式：只有时分选择，归档执行时间用
import { computed, ref, watch } from 'vue'
import { lunarMark } from '../lib/lunar'
import Icon from './Icon.vue'
import { usePanelTeleport } from '../lib/panelTeleport'

const props = withDefaults(
  defineProps<{
    mode?: 'date' | 'datetime' | 'time'
    title?: string
    initialDate?: string | null
    initialEndDate?: string | null
    initialTime?: string | null
    range?: boolean
  }>(),
  { mode: 'date', title: '', initialDate: '', initialEndDate: '', initialTime: '', range: false },
)

const emit = defineEmits<{
  confirm: [payload: { date: string | null; endDate: string | null; time: string | null }]
  clear: []
  close: []
}>()

const { target: tpTarget, ready: tpReady } = usePanelTeleport()

const now = new Date()
const fmtDate = (d: Date) =>
  `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
const today = fmtDate(now)

// ---- 视图月 ----
const init = props.initialDate || today
const viewYear = ref(Number(init.slice(0, 4)))
const viewMonth = ref(Number(init.slice(5, 7)))
const monthLabel = computed(() => `${viewYear.value}年${viewMonth.value}月`)
const monthPickOpen = ref(false)

function shiftMonth(delta: number) {
  let m = viewMonth.value + delta
  let y = viewYear.value
  if (m > 12) { m = 1; y++ }
  if (m < 1) { m = 12; y-- }
  viewYear.value = y
  viewMonth.value = m
}
function goToday() {
  viewYear.value = now.getFullYear()
  viewMonth.value = now.getMonth() + 1
}

// 月选择面板
const monthPickYear = ref(viewYear.value)
function openMonthPick() {
  monthPickYear.value = viewYear.value
  monthPickOpen.value = !monthPickOpen.value
}
function pickMonth(m: number) {
  viewYear.value = monthPickYear.value
  viewMonth.value = m
  monthPickOpen.value = false
}

// ---- 日历格子 ----
const WEEK_HEADERS = ['一', '二', '三', '四', '五', '六', '日']
interface Cell { day: string | null; num: number; sub: string; special: boolean }
const cells = computed<Cell[]>(() => {
  const first = new Date(viewYear.value, viewMonth.value - 1, 1)
  const lead = (first.getDay() + 6) % 7 // 周一=0
  const total = new Date(viewYear.value, viewMonth.value, 0).getDate()
  const list: Cell[] = []
  for (let i = 0; i < lead; i++) list.push({ day: null, num: 0, sub: '', special: false })
  for (let d = 1; d <= total; d++) {
    const day = `${viewYear.value}-${String(viewMonth.value).padStart(2, '0')}-${String(d).padStart(2, '0')}`
    const mark = lunarMark(day)
    list.push({ day, num: d, sub: mark.text, special: mark.festival })
  }
  while (list.length % 7 !== 0) list.push({ day: null, num: 0, sub: '', special: false })
  return list
})

// ---- 选中（支持区间两次点选）----
const selStart = ref(props.initialDate || '')
const selEnd = ref(props.initialEndDate || '')
const anchor = ref('')

function cellClass(cell: Cell): Record<string, boolean> {
  if (!cell.day) return { out: true }
  const start = selStart.value
  const end = selEnd.value
  return {
    picked: cell.day === start || (end !== '' && cell.day === end),
    inrange: end !== '' && start !== '' && cell.day > start && cell.day < end,
    today: cell.day === today && cell.day !== start && cell.day !== end,
  }
}

function pickDay(cell: Cell) {
  if (!cell.day) return
  if (props.mode !== 'date' || !props.range) {
    selStart.value = cell.day
    selEnd.value = ''
    return
  }
  if (!anchor.value) {
    anchor.value = cell.day
    selStart.value = cell.day
    selEnd.value = ''
    return
  }
  const a = anchor.value
  if (cell.day > a) {
    selStart.value = a
    selEnd.value = cell.day
  } else if (cell.day < a) {
    selStart.value = cell.day
    selEnd.value = a
  } else {
    selEnd.value = ''
  }
  anchor.value = ''
}

// ---- 时分 ----
const hour = ref(Number((props.initialTime || now.toTimeString().slice(0, 5)).slice(0, 2)))
const minute = ref(Number((props.initialTime || now.toTimeString().slice(0, 5)).slice(3, 5)))
const withTime = ref(props.mode === 'time' || !!props.initialTime)
function step(field: 'hour' | 'minute', delta: number) {
  if (field === 'hour') hour.value = (hour.value + delta + 24) % 24
  else minute.value = (minute.value + delta + 60) % 60
}
function useCurrentTime() {
  const t = new Date()
  hour.value = t.getHours()
  minute.value = t.getMinutes()
  withTime.value = true
}
const timeText = computed(() => `${String(hour.value).padStart(2, '0')}:${String(minute.value).padStart(2, '0')}`)

// ---- 底部信息 ----
const dateInfo = computed(() => {
  if (!selStart.value) return '未选择'
  const label = (day: string) => {
    const mark = lunarMark(day)
    return mark.festival ? `${Number(day.slice(5, 7))}月${Number(day.slice(8, 10))}日 ${mark.text}` : `${Number(day.slice(5, 7))}月${Number(day.slice(8, 10))}日`
  }
  if (selEnd.value && selEnd.value !== selStart.value) return `${label(selStart.value)} ~ ${label(selEnd.value)}`
  return `${label(selStart.value)} · ${selStart.value}`
})

// ---- 快捷 ----
function addDays(day: string, n: number): string {
  const d = new Date(`${day}T00:00:00`)
  d.setDate(d.getDate() + n)
  return fmtDate(d)
}
function quickDay(n: number) {
  selStart.value = addDays(today, n)
  selEnd.value = ''
  anchor.value = ''
  viewYear.value = Number(selStart.value.slice(0, 4))
  viewMonth.value = Number(selStart.value.slice(5, 7))
}
function quickUnset() {
  emit('clear')
  emit('close')
}
function clearAll() {
  emit('clear')
  emit('close')
}
function confirmPick() {
  if (props.mode === 'time') {
    emit('confirm', { date: null, endDate: null, time: timeText.value })
    emit('close')
    return
  }
  const date = selStart.value || null
  const endDate = props.mode === 'date' && props.range ? selEnd.value || null : null
  const time = props.mode === 'datetime' && withTime.value ? timeText.value : null
  emit('confirm', { date, endDate, time })
  emit('close')
}

// 关闭按钮
function closeDlg() {
  monthPickOpen.value = false
  emit('close')
}

watch(
  () => props.initialDate,
  (v) => {
    selStart.value = v || ''
    if (v) {
      viewYear.value = Number(v.slice(0, 4))
      viewMonth.value = Number(v.slice(5, 7))
    }
  },
)
</script>

<template>
  <Teleport v-if="tpReady" :to="tpTarget">
    <div class="dtp-overlay" @mousedown.self="closeDlg">
      <div class="dtp-card" role="dialog" :aria-label="title || '选择日期'">
        <header class="dtp-head">
          <button class="dtp-back" title="返回" @click="closeDlg"><Icon name="chevron-left" :size="14" /></button>
          <span class="dtp-title">{{ title || (mode === 'time' ? '选择时间' : '安排日期') }}</span>
          <button class="dtp-close" title="关闭" @click="closeDlg"><Icon name="close" :size="13" /></button>
        </header>

        <!-- 日历（time 模式不显示） -->
        <template v-if="mode !== 'time'">
          <div class="dtp-calhead">
            <button class="dtp-nav" @click="shiftMonth(-1)"><Icon name="chevron-left" :size="12" /></button>
            <button class="dtp-month" @click.stop="openMonthPick">{{ monthLabel }} <span class="dtp-caret">▾</span></button>
            <button class="dtp-nav" @click="shiftMonth(1)"><Icon name="chevron-right" :size="12" /></button>
          </div>
          <!-- 月选择面板 -->
          <div v-if="monthPickOpen" class="dtp-monthpick" @mousedown.stop>
            <div class="dtp-mp-head">
              <button class="dtp-nav" @click="monthPickYear--"><Icon name="chevron-left" :size="12" /></button>
              <span class="dtp-mp-year">{{ monthPickYear }}年</span>
              <button class="dtp-nav" @click="monthPickYear++"><Icon name="chevron-right" :size="12" /></button>
            </div>
            <div class="dtp-mp-grid">
              <button v-for="m in 12" :key="m" class="dtp-mp-item" :class="{ on: m === viewMonth && monthPickYear === viewYear }" @click="pickMonth(m)">
                {{ m }}月
              </button>
            </div>
          </div>

          <div class="dtp-week">
            <span v-for="w in WEEK_HEADERS" :key="w">{{ w }}</span>
          </div>
          <div class="dtp-grid">
            <button
              v-for="(cell, i) in cells"
              :key="i"
              class="dtp-cell"
              :class="cellClass(cell)"
              :disabled="!cell.day"
              @click="pickDay(cell)"
            >
              <span class="dtp-num">{{ cell.num || '' }}</span>
              <span v-if="cell.day" class="dtp-sub" :class="{ special: cell.special }">{{ cell.sub }}</span>
            </button>
          </div>
          <div class="dtp-calfoot">
            <button class="dtp-today-btn" @click="goToday">回到今天</button>
          </div>
          <p class="dtp-info">{{ dateInfo }}</p>
        </template>

        <!-- 时分（datetime / time 模式） -->
        <template v-if="mode !== 'date'">
          <label v-if="mode === 'datetime'" class="dtp-timelabel">
            <input v-model="withTime" type="checkbox" />选择时分
          </label>
          <div class="dtp-timerow">
            <span class="dtp-timename">时间：</span>
            <span class="dtp-step">
              <input class="dtp-timeval" :value="String(hour).padStart(2, '0')" readonly />
              <span class="dtp-arrows">
                <button title="加一小时" @click="step('hour', 1)"><Icon name="chevron-up" :size="10" /></button>
                <button title="减一小时" @click="step('hour', -1)"><Icon name="chevron-down" :size="10" /></button>
              </span>
            </span>
            <span class="dtp-colon">:</span>
            <span class="dtp-step">
              <input class="dtp-timeval" :value="String(minute).padStart(2, '0')" readonly />
              <span class="dtp-arrows">
                <button title="加一分钟" @click="step('minute', 1)"><Icon name="chevron-up" :size="10" /></button>
                <button title="减一分钟" @click="step('minute', -1)"><Icon name="chevron-down" :size="10" /></button>
              </span>
            </span>
            <button class="dtp-now" @click="useCurrentTime">当前时间</button>
          </div>
        </template>

        <!-- 快捷（date 模式） -->
        <div v-if="mode === 'date'" class="dtp-quick">
          <button class="dtp-quick-btn" @click="quickDay(0)">今天</button>
          <button class="dtp-quick-btn" @click="quickDay(1)">明天</button>
          <button class="dtp-quick-btn" @click="quickDay(2)">后天</button>
          <button class="dtp-quick-btn" @click="quickUnset">待安排</button>
        </div>

        <footer class="dtp-foot">
          <button class="dtp-clear" @click="clearAll">清除</button>
          <button class="dtp-ok" @click="confirmPick">{{ mode === 'date' ? '确定安排' : mode === 'time' ? '确定' : '确定提醒' }}</button>
        </footer>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
/* 面板有 clip-path，挂进面板时要用 absolute（主窗口）；回退 body 的窗口是全屏尺寸也适用 */
.dtp-overlay {
  position: absolute;
  inset: 0;
  z-index: 96;
  background: rgba(40, 30, 20, 0.28);
  display: flex;
  align-items: center;
  justify-content: center;
}
.dtp-card {
  position: relative;
  width: 348px;
  max-height: calc(100vh - 40px);
  overflow: auto;
  background: var(--surface-panel, #fff);
  border: 1px solid var(--line, #eee2d5);
  border-radius: 14px;
  box-shadow: 0 12px 40px rgba(60, 40, 20, 0.18);
  padding: 12px 16px 14px;
}
.dtp-head {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 6px;
}
.dtp-title {
  flex: 1;
  font-size: 14px;
  font-weight: 600;
  color: var(--text, #4a3b2e);
}
.dtp-back,
.dtp-close {
  border: 0;
  background: none;
  color: var(--text-2, #9a8a76);
  cursor: pointer;
  padding: 4px;
  border-radius: 6px;
  display: flex;
}
.dtp-back:hover,
.dtp-close:hover {
  background: var(--hover, #f5ede2);
  color: var(--text, #4a3b2e);
}
/* 月头 */
.dtp-calhead {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 14px;
  margin: 2px 0 6px;
}
.dtp-month {
  border: 0;
  background: none;
  font-size: 14px;
  font-weight: 600;
  color: var(--text, #4a3b2e);
  cursor: pointer;
  padding: 3px 8px;
  border-radius: 7px;
}
.dtp-month:hover { background: var(--hover, #f5ede2); }
.dtp-caret { font-size: 10px; color: var(--text-3, #b0a08c); }
.dtp-nav {
  border: 0;
  background: none;
  color: var(--text-2, #9a8a76);
  cursor: pointer;
  padding: 4px;
  border-radius: 6px;
  display: flex;
}
.dtp-nav:hover { background: var(--hover, #f5ede2); color: var(--text, #4a3b2e); }
/* 月选择面板 */
.dtp-monthpick {
  position: absolute;
  left: 16px;
  right: 16px;
  top: 44px;
  z-index: 3;
  background: var(--surface-panel, #fff);
  border: 1px solid var(--line, #eee2d5);
  border-radius: 12px;
  box-shadow: 0 8px 24px rgba(60, 40, 20, 0.15);
  padding: 10px;
}
.dtp-mp-head {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 14px;
  margin-bottom: 8px;
}
.dtp-mp-year { font-size: 13px; font-weight: 600; color: var(--text, #4a3b2e); }
.dtp-mp-grid {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 4px;
}
.dtp-mp-item {
  border: 1px solid transparent;
  background: none;
  font-size: 12px;
  color: var(--text-2, #6d5c48);
  padding: 6px 0;
  border-radius: 8px;
  cursor: pointer;
}
.dtp-mp-item:hover { background: var(--hover, #f5ede2); }
.dtp-mp-item.on {
  background: var(--accent, #f2662d);
  color: #fff;
  border-color: var(--accent, #f2662d);
}
/* 星期与格子 */
.dtp-week {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  text-align: center;
  font-size: 11px;
  color: var(--text-3, #b0a08c);
  margin-bottom: 2px;
}
.dtp-grid {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  gap: 2px;
}
.dtp-cell {
  border: 0;
  background: none;
  border-radius: 8px;
  padding: 3px 0 2px;
  min-height: 42px;
  cursor: pointer;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 1px;
}
.dtp-cell:hover:not(:disabled) { background: var(--hover, #f5ede2); }
.dtp-cell.out { cursor: default; }
.dtp-num {
  width: 26px;
  height: 22px;
  line-height: 22px;
  border-radius: 7px;
  font-size: 13px;
  font-weight: 600;
  color: var(--text, #4a3b2e);
}
.dtp-sub {
  font-size: 9px;
  line-height: 1;
  color: var(--text-3, #b8a88f);
  max-width: 100%;
  overflow: hidden;
  white-space: nowrap;
}
.dtp-sub.special { color: var(--accent, #f2662d); font-weight: 600; }
.dtp-cell.picked .dtp-num {
  background: var(--accent, #f2662d);
  color: #fff;
}
.dtp-cell.picked .dtp-sub { color: var(--accent, #f2662d); }
.dtp-cell.inrange { background: var(--accent-soft, #fdeee4); border-radius: 0; }
.dtp-cell.inrange:first-child,
.dtp-cell.picked { border-radius: 8px; }
.dtp-cell.today .dtp-num {
  background: var(--text, #4a3b2e);
  color: #fff;
}
/* 日历下沿 */
.dtp-calfoot { display: flex; margin-top: 6px; }
.dtp-today-btn {
  border: 1px solid var(--line, #eee2d5);
  background: none;
  font-size: 11px;
  color: var(--text-2, #6d5c48);
  padding: 3px 10px;
  border-radius: 999px;
  cursor: pointer;
}
.dtp-today-btn:hover { background: var(--hover, #f5ede2); }
.dtp-info {
  margin: 8px 0 0;
  font-size: 11px;
  color: var(--text-3, #b0a08c);
  text-align: center;
}
/* 时分 */
.dtp-timelabel {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--text-2, #6d5c48);
  margin: 8px 2px 4px;
  cursor: pointer;
}
.dtp-timerow {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 4px 0 6px;
}
.dtp-timename { font-size: 12px; color: var(--text-2, #6d5c48); }
.dtp-step { display: flex; align-items: stretch; gap: 3px; }
.dtp-timeval {
  width: 40px;
  text-align: center;
  font-size: 14px;
  font-weight: 600;
  color: var(--text, #4a3b2e);
  border: 1px solid var(--line, #e5d8c6);
  border-radius: 8px;
  background: var(--surface, #fff);
  padding: 4px 0;
}
.dtp-arrows { display: flex; flex-direction: column; justify-content: space-between; }
.dtp-arrows button {
  border: 0;
  background: none;
  color: var(--text-3, #b0a08c);
  cursor: pointer;
  padding: 1px 4px;
  border-radius: 4px;
  display: flex;
}
.dtp-arrows button:hover { color: var(--accent, #f2662d); background: var(--hover, #f5ede2); }
.dtp-colon { font-weight: 600; color: var(--text-2, #6d5c48); }
.dtp-now {
  margin-left: auto;
  border: 1px solid var(--line, #eee2d5);
  background: none;
  font-size: 11px;
  color: var(--text-2, #6d5c48);
  padding: 4px 10px;
  border-radius: 999px;
  cursor: pointer;
}
.dtp-now:hover { background: var(--hover, #f5ede2); }
/* 快捷行 */
.dtp-quick {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 6px;
  margin: 10px 0 4px;
}
.dtp-quick-btn {
  border: 1px solid var(--line, #eee2d5);
  background: var(--surface, #fff);
  font-size: 12px;
  color: var(--text-2, #6d5c48);
  padding: 6px 0;
  border-radius: 9px;
  cursor: pointer;
}
.dtp-quick-btn:hover {
  border-color: var(--accent, #f2662d);
  color: var(--accent, #f2662d);
}
/* 底部 */
.dtp-foot {
  display: flex;
  gap: 8px;
  margin-top: 10px;
}
.dtp-clear {
  border: 1px solid var(--line, #eee2d5);
  background: none;
  font-size: 12px;
  color: var(--text-2, #6d5c48);
  padding: 8px 14px;
  border-radius: 9px;
  cursor: pointer;
}
.dtp-clear:hover { color: var(--danger, #d55); border-color: var(--danger, #d55); }
.dtp-ok {
  flex: 1;
  border: 0;
  background: var(--accent, #f2662d);
  color: #fff;
  font-size: 13px;
  font-weight: 600;
  padding: 8px 0;
  border-radius: 9px;
  cursor: pointer;
}
.dtp-ok:hover { filter: brightness(1.05); }
</style>
