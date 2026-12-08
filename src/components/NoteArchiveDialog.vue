<script setup lang="ts">
// 时间轴自动归档规则配置（本次更新，对齐原版）：
// 自动归档开关 + 粒度（按天/按周/按月/自定义）+ 保留最近 N 天/周/月 + 执行频率/时间。
// 保存时立即执行一次（该归档的当场归档）；后台线程每分钟巡检，到点自动跑。
import { computed, onMounted, ref } from 'vue'
import { usePanelTeleport } from '../lib/panelTeleport'
import { api } from '../lib/api'
import type { TimelineArchiveRule } from '../types'
import DateTimePickDialog from './DateTimePickDialog.vue'

const props = defineProps<{ noteId: string }>()
const { target: tpTarget } = usePanelTeleport()
const emit = defineEmits<{ close: []; viewArchived: [] }>()

const rule = ref<TimelineArchiveRule | null>(null)
// 执行时间选择弹窗（原版风格）
const timeDlgOpen = ref(false)

function onExecTimeConfirm(payload: { time: string | null }) {
  if (rule.value && payload.time) rule.value.execTime = payload.time
  timeDlgOpen.value = false
}
const busy = ref(false)

const MODES: { value: TimelineArchiveRule['mode']; label: string }[] = [
  { value: 'day', label: '按天' },
  { value: 'week', label: '按周' },
  { value: 'month', label: '按月' },
  { value: 'custom', label: '自定义' },
]
const UNITS: { value: TimelineArchiveRule['keepUnit']; label: string }[] = [
  { value: 'day', label: '天' },
  { value: 'week', label: '周' },
  { value: 'month', label: '月' },
]
const FREQS: { value: TimelineArchiveRule['frequency']; label: string }[] = [
  { value: 'daily', label: '每天' },
  { value: 'weekly', label: '每周' },
  { value: 'monthly', label: '每月' },
]

onMounted(async () => {
  rule.value = await api.notes.timelineRuleGet(props.noteId)
})

/** 截止日期：今天往前推 keep_amount × 单位；这天的记录开始归档，今天与带提醒的保留 */
const cutoff = computed(() => {
  if (!rule.value) return ''
  const days = Math.max(1, rule.value.keepAmount) * (rule.value.keepUnit === 'week' ? 7 : rule.value.keepUnit === 'month' ? 30 : 1)
  const d = new Date()
  d.setDate(d.getDate() - days)
  const week = ['日', '一', '二', '三', '四', '五', '六'][d.getDay()]
  return `${d.getFullYear()}/${Number(d.getMonth() + 1)}/${d.getDate()}（周${week}）`
})

async function save() {
  if (!rule.value || busy.value) return
  busy.value = true
  try {
    await api.notes.timelineRuleSave(rule.value)
    busy.value = false
    emit('close')
  } catch {
    busy.value = false
  }
}

function viewArchived() {
  emit('viewArchived')
  emit('close')
}
</script>

<template>
  <!-- 挂进面板：不压页签栏（见 App.vue 的 #litedo-panel） -->
  <Teleport :to="tpTarget">
    <div class="ta-scrim" @click.self="emit('close')">
      <div class="ta-card">
        <header class="ta-head">
          <b>时间轴自动归档</b>
          <button class="ta-x" @click="emit('close')">×</button>
        </header>

        <template v-if="rule">
          <div class="ta-row">
            <span class="ta-label">自动归档</span>
            <span class="switch" :class="{ on: rule.enabled }" @click="rule.enabled = !rule.enabled"><i /></span>
          </div>

          <div class="ta-seg" :class="{ disabled: !rule.enabled }">
            <button
              v-for="m in MODES"
              :key="m.value"
              class="ta-seg-btn"
              :class="{ on: rule.mode === m.value }"
              @click="rule.mode = m.value; rule.keepUnit = m.value === 'custom' ? rule.keepUnit : (m.value as TimelineArchiveRule['keepUnit'])"
            >
              {{ m.label }}
            </button>
          </div>

          <div class="ta-row" :class="{ disabled: !rule.enabled }">
            <span class="ta-label">保留最近</span>
            <span class="ta-keep">
              <input v-model.number="rule.keepAmount" type="number" min="1" max="365" class="ta-num" />
              <select v-model="rule.keepUnit" class="ta-select" :disabled="rule.mode !== 'custom'">
                <option v-for="u in UNITS" :key="u.value" :value="u.value" :disabled="rule.mode !== 'custom' && u.value !== rule.mode">
                  {{ u.label }}
                </option>
              </select>
            </span>
          </div>

          <div class="ta-row" :class="{ disabled: !rule.enabled }">
            <span class="ta-label">执行频率</span>
            <select v-model="rule.frequency" class="ta-select ta-wide">
              <option v-for="fr in FREQS" :key="fr.value" :value="fr.value">{{ fr.label }}</option>
            </select>
          </div>

          <div class="ta-row" :class="{ disabled: !rule.enabled }">
            <span class="ta-label">执行时间</span>
            <button class="ta-time" title="选择执行时间" @click="timeDlgOpen = true">{{ rule.execTime || '09:00' }}</button>
          </div>

          <p class="ta-hint" :class="{ disabled: !rule.enabled }">关机或退出时暂停，下次启动补做一次。</p>
          <p class="ta-hint" :class="{ disabled: !rule.enabled }">归档 {{ cutoff }} 及以前的记录，今天与待提醒记录保留。</p>
          <p class="ta-hint">归档记录保留在原时间轴便签下，<button class="ta-link" @click="viewArchived">可查看、检索和恢复</button>。</p>

          <footer class="ta-foot">
            <span class="ta-status">{{ rule.lastRunAt ? `上次执行 ${rule.lastRunAt}` : '尚未执行' }}</span>
            <span class="ta-foot-btns">
              <button class="ta-cancel" @click="emit('close')">取消</button>
              <button class="ta-save" :disabled="busy" @click="save">保存</button>
            </span>
          </footer>
        </template>
      </div>
    </div>
  </Teleport>

  <!-- 执行时间选择（原版风格时分弹窗） -->
  <DateTimePickDialog
    v-if="timeDlgOpen && rule"
    mode="time"
    title="选择执行时间"
    :initial-time="rule.execTime || '09:00'"
    @confirm="onExecTimeConfirm"
    @close="timeDlgOpen = false"
  />
</template>

<style scoped>
.ta-scrim {
  position: absolute;
  inset: 0;
  z-index: 94;
  display: flex;
  align-items: flex-start;
  justify-content: center;
  padding: 40px 16px 16px;
  background: rgb(0 0 0 / 22%);
}

.ta-card {
  width: min(340px, calc(100% - 32px));
  padding: 14px 16px 12px;
  border: 1px solid var(--line);
  border-radius: calc(12px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 12px 32px rgb(0 0 0 / 25%);
}

.ta-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 12px;
}

.ta-head b {
  color: var(--text-1);
  font-size: calc(13px * var(--scale));
}

.ta-x {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  border-radius: calc(5px * var(--scale));
  color: var(--text-3);
}

.ta-x:hover {
  background: var(--hover);
  color: var(--text-1);
}

.ta-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  min-height: 34px;
}

.ta-label {
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
}

.ta-row.disabled,
.ta-hint.disabled,
.ta-seg.disabled {
  opacity: 0.45;
  pointer-events: none;
}

.switch {
  position: relative;
  flex: none;
  width: 30px;
  height: 16px;
  border: 0;
  border-radius: 999px;
  background: color-mix(in srgb, var(--text-3) 30%, transparent);
  transition: background 0.15s ease;
}

.switch i {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 12px;
  height: 12px;
  border-radius: 999px;
  background: #ffffff;
  transition: left 0.15s ease;
}

.switch.on {
  background: var(--accent);
}

.switch.on i {
  left: 16px;
}

.ta-seg {
  display: flex;
  gap: 8px;
  margin: 8px 0;
}

.ta-seg-btn {
  flex: 1;
  height: 28px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(7px * var(--scale));
  color: var(--text-2);
  font-size: 11.5px;
}

.ta-seg-btn.on {
  border-color: var(--accent);
  background: color-mix(in srgb, var(--accent) 10%, transparent);
  color: var(--accent-strong);
}

.ta-keep {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.ta-num {
  width: 56px;
  height: 26px;
  padding: 0 8px;
  border: 1px solid var(--input-border);
  border-radius: calc(6px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 12px;
  text-align: center;
}

.ta-select,
.ta-time {
  height: 26px;
  padding: 0 6px;
  border: 1px solid var(--input-border);
  border-radius: calc(6px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 12px;
}

.ta-wide {
  width: 96px;
}

.ta-hint {
  margin: 8px 0 0;
  color: var(--text-3);
  font-size: 10.5px;
  line-height: 1.5;
}

.ta-link {
  color: var(--accent-strong);
  text-decoration: underline;
}

.ta-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-top: 14px;
}

.ta-status {
  color: var(--text-3);
  font-size: 10.5px;
}

.ta-foot-btns {
  display: inline-flex;
  gap: 8px;
}

.ta-cancel {
  height: 26px;
  padding: 0 12px;
  border: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
  border-radius: calc(6px * var(--scale));
  color: var(--text-2);
  font-size: 11.5px;
}

.ta-cancel:hover {
  background: var(--hover);
  color: var(--text-1);
}

.ta-save {
  height: 26px;
  padding: 0 14px;
  border: 0;
  border-radius: calc(6px * var(--scale));
  background: var(--accent);
  color: var(--on-accent);
  font-size: 11.5px;
}

.ta-save:disabled {
  opacity: 0.5;
}
</style>
