<script setup lang="ts">
// 设置窗口（B-02 / R 组）：左侧设置分类，右侧是“左标签 + ⓘ、右控件”的行式布局（照原版）。
// 控件大多是下拉框，默认值带“（默认）”；改动立即保存。
// 目前有内容的是面板设置（贴边/页签/字体字号）、个性化（归属/逾期/排序/编号）和关于。
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { checkForUpdate, installUpdate, relaunch } from '../lib/updater'
import { api, messageOf } from '../lib/api'
import { PALETTE } from '../lib/palette'
import { useCollections } from '../stores/collections'
import { useDock } from '../stores/dock'
import { useSettings } from '../stores/settings'
import { useUi } from '../stores/ui'
import type { FeishuStatus, FontColors, Settings } from '../types'
import CatFace from '../components/CatFace.vue'
import ConfirmDialog from '../components/ConfirmDialog.vue'
import Icon from '../components/Icon.vue'
import Toast from '../components/Toast.vue'

type Category = '通用' | '面板设置' | '个性化' | '快捷键' | '账户' | '订阅' | '飞书' | '数据' | '反馈' | '关于'

const CATEGORIES: ReadonlyArray<{ id: Category; icon: string; soon?: boolean }> = [
  { id: '通用', icon: 'settings'},
  { id: '面板设置', icon: 'collapse-right' },
  { id: '个性化', icon: 'user' },
  { id: '快捷键', icon: 'grid' },
  { id: '飞书', icon: 'send' },
  { id: '账户', icon: 'user', soon: true },
  { id: '订阅', icon: 'power', soon: true },
  { id: '数据', icon: 'archive' },
  { id: '反馈', icon: 'bell', soon: true },
  { id: '关于', icon: 'book' },
]

const settings = useSettings()
import { playRemindSound, RING_NAMES } from '../lib/remindSound'

const RING_LABELS: Record<string, string> = {
  'ring-default': '默认铃声',
  'ring-pulse': '脉冲',
  'ring-chime': '风铃',
  'ring-marimba': '马林巴',
  'ring-echo': '回声',
  'ring-bright': '清亮',
  'ring-notify': '通知',
  'ring-soft': '柔和',
}
const dock = useDock()
const collections = useCollections()
const ui = useUi()

const category = ref<Category>('面板设置')

watch(category, (c) => {
  if (c === '数据') void loadDataLocation()
})

onMounted(() => {
  void settings.load()
  void collections.load()
  void api.fonts.list().then((list) => (FONTS.value = list))
  void api.data.dir().then((dir) => (dataDir.value = dir))
  void import('@tauri-apps/api/app').then((mod) => mod.getVersion().then((v) => (version.value = v)))
})

const current = computed(() => settings.current)

const OVERDUE_OPTIONS = [
  { value: 'show', label: '在今天列表显示', def: true, hint: '放在今天的未完成列表里，原安排日期不变' },
  { value: 'hide', label: '在今天列表不显示', def: false, hint: '今天只看今天安排的任务，旧任务不删除' },
  { value: 'ask', label: '每天询问是否延续', def: false, hint: '打开待办面板时每天弹窗问一次，可把勾选的任务改到今天' },
]

const SORT_OPTIONS = [
  { value: 'added-desc', label: '按添加顺序倒排', def: true, hint: '新待办放在未置顶的最前面，可手动拖动' },
  { value: 'added-asc', label: '按添加顺序正排', def: false, hint: '同一分组内按添加时间从早到晚显示' },
  { value: 'priority', label: '按优先级', def: false, hint: '组内按高、中、低、无排列，同级可拖动' },
  { value: 'due', label: '按安排时间', def: false, hint: '逾期先看，再到跨日进行中、当天定时，全天在后' },
  { value: 'deadline', label: '按截止时间', def: false, hint: '时间段按结束时间算截止；先安排日期，定时的在前、全天在后' },
]

const ATTRIBUTION_OPTIONS = [
  { value: 'work', label: '工作记录', def: true, hint: '逾期待办完成后，展示在实际完成日期，适合回顾做了什么' },
  { value: 'plan', label: '计划执行', def: false, hint: '逾期待办完成后，展示在原安排日期，适合对照计划' },
]


const TAB_SIZES = Array.from({ length: 8 }, (_, i) => 13 + i)
const TAB_COUNTS = Array.from({ length: 18 }, (_, i) => 3 + i)
const BODY_SIZES = Array.from({ length: 11 }, (_, i) => 10 + i)
const UI_SIZES = Array.from({ length: 6 }, (_, i) => 12 + i)

/** 贴边设置（本次更新）：方向和方式分开选，方式只有保留便签/隐藏两种 */
async function setDockPart(key: 'dockSide' | 'dockMode', value: string) {
  if (await ui.perform(() => settings.patch(key === 'dockSide' ? { dockSide: value as Settings['dockSide'] } : { dockMode: value as Settings['dockMode'] }))) {
    await dock.load()
  }
}

/** 展开方式（本次更新）：鼠标移入展开 / 点击展开 */
async function setExpandMode(value: 'hover' | 'click') {
  await ui.perform(() => settings.patch({ expandMode: value }))
}

function selectLabel<T extends string | number | null>(options: ReadonlyArray<{ value: T; label: string; def?: boolean }>, value: T | undefined): string {
  const found = options.find((o) => o.value === value)
  return found ? found.label + (found.def ? '（默认）' : '') : ''
}

async function choose<K extends 'overdueMode' | 'sortMode' | 'dateAttribution' | 'progressStyle'>(key: K, value: NonNullable<Settings[K]>) {
  if (current.value?.[key] === value) return
  await ui.perform(() => settings.patch({ [key]: value }))
}

async function setNumber(key: 'tabSize' | 'tabCount' | 'bodyFontSize' | 'uiFontSize', event: Event) {
  const value = Number((event.target as HTMLSelectElement).value)
  if (Number.isNaN(value) || current.value?.[key] === value) return
  await ui.perform(() => settings.patch({ [key]: value }))
}

async function setTabWidthMode(event: Event) {
  const value = (event.target as HTMLSelectElement).value as 'whole' | 'auto'
  if (current.value?.tabWidthMode === value) return
  await ui.perform(() => settings.patch({ tabWidthMode: value }))
}

function flipNumbering() {
  if (!current.value) return
  ui.perform(() => settings.patch({ numbering: !current.value!.numbering }))
}

async function resetLayout() {
  if (await ui.perform(() => api.window.resetLayout())) {
    await dock.load()
    ui.notify('已恢复默认大小 480×680，并重新贴边')
  }
}

// ---- 关于页的更新检查（R-10 / X-01）----

const version = ref('')
const checking = ref(false)
const checkText = ref('检查更新')
const lastCheckText = computed(() => {
  const stamp = current.value?.updateLastCheck
  return stamp ? stamp.slice(0, 16).replace('T', ' ') : '还没有检查过'
})

async function checkUpdate() {
  checking.value = true
  checkText.value = '正在检查…'
  try {
    const update = await checkForUpdate()
    if (!update) {
      checkText.value = '已是最新版本'
      checking.value = false
      return
    }
    checkText.value = `发现新版本 ${update.version}，正在下载…`
    await installUpdate(update)
    checkText.value = '更新已就绪'
    checking.value = false
    ui.notify(`新版本 ${update.version} 安装完成`, '重启更新', async () => {
      await relaunch()
    })
  } catch (error) {
    ui.notify(String(error))
    checkText.value = '检查更新'
    checking.value = false
  }
}

// ---- 数据页（R-09：导出备份 + 本机存储）----

/** 备份内容按原版默认勾选数据 + 设置；快照本身是整库，两项一起导出 */
const backupData = ref(true)
const backupSettings = ref(true)
const exporting = ref(false)
const dataDir = ref('')

async function exportBackup() {
  if (!backupData.value && !backupSettings.value) {
    ui.notify('请至少选择数据或设置')
    return
  }
  const { save } = await import('@tauri-apps/plugin-dialog')
  const stamp = new Date()
    .toLocaleString('sv-SE', { year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit' })
    .replace(/(\d{4}-\d{2}-\d{2}) (\d{2}):(\d{2})/, '$1-$2$3')
  const path = await save({
    title: '导出备份',
    defaultPath: `LiteDo-备份-${stamp}.db`,
    filters: [{ name: 'LiteDo 备份', extensions: ['db'] }],
  })
  if (!path) return
  exporting.value = true
  const ok = await ui.perform(() => api.data.exportBackup(path))
  exporting.value = false
  if (ok) {
    const parts = [backupData.value ? '数据' : '', backupSettings.value ? '设置' : ''].filter(Boolean).join('和')
    ui.notify(`备份已保存，包含${parts}`)
  }
}

async function openDir() {
  await ui.perform(() => api.data.openDir())
}

/** 导入备份（W-02）：选文件 → 检查 → 确认 → 整体还原 */
const importing = ref(false)

/** 可阅读副本（W-03）：静态 HTML，只能看 */
const exportingReadable = ref(false)

async function exportReadable() {
  const { save } = await import('@tauri-apps/plugin-dialog')
  const stamp = new Date()
    .toLocaleString('sv-SE', { year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit' })
    .replace(/(\d{4}-\d{2}-\d{2}) (\d{2}):(\d{2})/, '$1-$2$3')
  const path = await save({
    title: '导出可阅读副本',
    defaultPath: `LiteDo-可阅读副本-${stamp}.html`,
    filters: [{ name: 'HTML', extensions: ['html'] }],
  })
  if (!path) return
  exportingReadable.value = true
  const ok = await ui.perform(() => api.data.exportReadable(path))
  exportingReadable.value = false
  if (ok) ui.notify('可阅读副本已生成')
}

async function importBackup() {
  const { open } = await import('@tauri-apps/plugin-dialog')
  const picked = await open({ title: '选择 LiteDo 备份', multiple: false, filters: [{ name: 'LiteDo 备份', extensions: ['db'] }] })
  if (!picked || Array.isArray(picked)) return
  importing.value = true
  const check = await ui.perform(() => api.data.checkBackup(picked))
  importing.value = false
  if (check === false) return
  const ok = await ui.ask({
    title: '导入备份',
    text: `备份时间：${check.time}\n包含内容：数据和设置（整库快照）。\n将替换本机的待办、清单和标签，不是追加合并；本机设置保持不变。`,
    confirmLabel: '确认导入',
    danger: true,
  })
  if (!ok) return
  importing.value = true
  const applied = await ui.perform(() => api.data.applyBackup(picked))
  importing.value = false
  if (applied) ui.notify('导入成功，已恢复备份')
}

async function copyDir() {
  if (!dataDir.value) return
  try {
    await navigator.clipboard.writeText(dataDir.value)
    ui.notify('路径已复制：' + dataDir.value)
  } catch {
    // 剪贴板权限被拒时退化成选中文本的旧办法
    const box = document.createElement('textarea')
    box.value = dataDir.value
    document.body.appendChild(box)
    box.select()
    document.execCommand('copy')
    box.remove()
    ui.notify('路径已复制：' + dataDir.value)
  }
}

// ---- 快捷键页（S 组：全局快捷键可改，S-02 点按新组合键、Esc 取消；S-03 只认 Ctrl/Alt 或 F1–F12）----

type ShortcutKey = 'showPanel' | 'quickAdd' | 'hidePanel'

const SHORTCUT_ROWS: { key: ShortcutKey; label: string }[] = [
  { key: 'showPanel', label: '显示或聚焦主面板' },
  { key: 'quickAdd', label: '打开快速添加' },
  { key: 'hidePanel', label: '隐藏主面板' },
]

const DEFAULT_SHORTCUTS: Record<ShortcutKey, string> = {
  showPanel: 'Ctrl+Alt+L',
  quickAdd: 'Ctrl+Alt+A',
  hidePanel: 'Ctrl+Alt+H',
}

/** 正在等待按下新组合键的动作 */
const capturing = ref<ShortcutKey | null>(null)

function shortcutOf(key: ShortcutKey): string {
  return settings.current?.shortcuts?.[key] || DEFAULT_SHORTCUTS[key]
}

function startCapture(key: ShortcutKey) {
  if (capturing.value) stopCapture()
  capturing.value = key
  window.addEventListener('keydown', onCaptureKey, true)
}

function stopCapture() {
  capturing.value = null
  window.removeEventListener('keydown', onCaptureKey, true)
}

function onCaptureKey(event: KeyboardEvent) {
  event.preventDefault()
  event.stopPropagation()
  if (event.key === 'Escape') {
    stopCapture()
    return
  }
  // 修饰键单按不算，等主键
  if (['Control', 'Alt', 'Shift', 'Meta'].includes(event.key)) return
  const isFKey = /^F([1-9]|1[0-2])$/.test(event.key)
  const main = isFKey ? event.key : /^[a-zA-Z0-9]$/.test(event.key) ? event.key.toUpperCase() : null
  if (!main) return
  // S-03：要么带 Ctrl/Alt，要么单独的 F1–F12
  const modifiers: string[] = []
  if (event.ctrlKey) modifiers.push('Ctrl')
  if (event.altKey) modifiers.push('Alt')
  if (!modifiers.length && !isFKey) return
  const combo = modifiers.length ? `${modifiers.join('+')}+${main}` : main
  const target = capturing.value
  stopCapture()
  if (!target || shortcutOf(target) === combo) return
  ui.perform(() => settings.patch({ shortcuts: { ...settings.current!.shortcuts, [target]: combo } }))
}

function resetShortcut(key: ShortcutKey) {
  ui.perform(() => settings.patch({ shortcuts: { ...settings.current!.shortcuts, [key]: DEFAULT_SHORTCUTS[key] } }))
}

function resetAllShortcuts() {
  ui.perform(() => settings.patch({ shortcuts: DEFAULT_SHORTCUTS }))
}

onUnmounted(() => {
  if (capturing.value) stopCapture()
})

function restoreFonts() {
  ui.perform(() => settings.patch({ bodyFontSize: 13, uiFontSize: 13, fontFamily: '', fontColors: null }))
}

// ---- Q-05 本机字体 / Q-06 十类文字颜色 ----

/** 本机已装字体，进面板设置时枚举一次 */
const FONTS = ref<string[]>([])

/** 十类文字的展示顺序（同原版说明文字的顺序） */
const FONT_COLOR_ROWS: { key: keyof FontColors; label: string }[] = [
  { key: 'tab', label: '页签文字' },
  { key: 'nav', label: '导航文字' },
  { key: 'todoTitle', label: '待办标题' },
  { key: 'todoDetail', label: '待办详情' },
  { key: 'dateRemind', label: '日期与提醒' },
  { key: 'noteTitle', label: '便签标题' },
  { key: 'noteDetail', label: '便签详情' },
  { key: 'doneTodo', label: '已完成待办' },
  { key: 'uiTitle', label: '界面标题' },
  { key: 'hint', label: '辅助说明' },
]

/** 正在打开色板的那一行 */
const colorOpenFor = ref<string | null>(null)

const fontColorMode = computed(() => (current.value?.fontColors ? 'custom' : ''))

function colorOf(key: keyof FontColors): string | null {
  return current.value?.fontColors?.[key] ?? null
}

async function setFontFamily(event: Event) {
  const value = (event.target as HTMLSelectElement).value
  if (current.value?.fontFamily === value) return
  await ui.perform(() => settings.patch({ fontFamily: value }))
}

async function setFontColorMode(event: Event) {
  const value = (event.target as HTMLSelectElement).value
  if (value === 'custom') {
    if (!current.value?.fontColors) await ui.perform(() => settings.patch({ fontColors: {} }))
  } else if (current.value?.fontColors) {
    await ui.perform(() => settings.patch({ fontColors: null }))
  }
  colorOpenFor.value = null
}

async function pickFontColor(key: keyof FontColors, color: string | null) {
  colorOpenFor.value = null
  const next = { ...(current.value?.fontColors ?? {}), [key]: color }
  await ui.perform(() => settings.patch({ fontColors: next }))
}

/** 原生取色器（input[type=color]）换成的写法：事件里拿最终颜色 */
async function pickCustomColor(key: keyof FontColors, event: Event) {
  const color = (event.target as HTMLInputElement).value
  const next = { ...(current.value?.fontColors ?? {}), [key]: color }
  await ui.perform(() => settings.patch({ fontColors: next }))
}

/** 通用布尔开关（提醒通知、启动等） */
function replayOnboarding() {
  void ui.perform(async () => {
    await settings.patch({ onboarded: false })
    window.location.reload()
  })
}

const dataLocation = ref('')
const dataPortable = ref(false)
const dataCustom = ref(false)

async function loadDataLocation() {
  try {
    const loc = await api.data.location()
    dataLocation.value = loc.path
    dataPortable.value = loc.portable
    dataCustom.value = loc.custom
  } catch {
    dataLocation.value = ''
  }
}

async function changeDataLocation() {
  const { open } = await import('@tauri-apps/plugin-dialog')
  const picked = await open({ title: '选择新的数据位置', multiple: false, directory: true })
  if (!picked || Array.isArray(picked)) return
  const ok = await ui.ask({
    title: '更改数据位置',
    text: `把数据迁移到所选目录并重启应用？
${picked}`,
    confirmLabel: '迁移并重启',
  })
  if (!ok) return
  busy.value = true
  try {
    await api.data.migrateAndUse(String(picked))
    // 命令成功后应用会自动重启
  } catch (error) {
    busy.value = false
    ui.notify(messageOf(error))
  }
}

/** 迁回默认位置（AppData）：迁移 → 清指针 → 自动重启（本次更新） */
async function useDefaultDataLocation() {
  const ok = await ui.ask({
    title: '用默认位置',
    text: '把数据迁回系统默认目录（C 盘 AppData）并重启应用？',
    confirmLabel: '迁移并重启',
  })
  if (!ok) return
  busy.value = true
  try {
    await api.data.useDefault()
    // 命令成功后应用会自动重启
  } catch (error) {
    busy.value = false
    ui.notify(messageOf(error))
  }
}

async function openRecordingsFolder() {
  const dir = await api.data.dir()
  await api.data.openPath(dir + '/recordings')
}

async function flip(key: 'numbering' | 'doneStepsEnd' | 'showDetails' | 'notifySystem' | 'notifyBadge' | 'notifyTrayBlink' | 'autostart' | 'autostartHide' | 'updateAutoRemind' | 'quickRecord' | 'dailyLogRemind') {
  const value = !current.value?.[key]
  if (await ui.perform(() => settings.patch({ [key]: value }))) {
    // 开机自启要同步给系统
    if (key === 'autostart') {
      try {
        const mod = await import('@tauri-apps/plugin-autostart')
        if (value) await mod.enable()
        else await mod.disable()
      } catch (e) {
        ui.notify('开机自启设置失败：' + String(e))
      }
    }
  }
}

/** 通用下拉（勿扰时段、预览行数、一周开始日） */
async function setStr(key: 'dndStart' | 'dndEnd' | 'weekStart' | 'dailyLogRemindTime', event: Event) {
  const value = (event.target as HTMLSelectElement).value
  if (current.value?.[key] === value) return
  await ui.perform(() => settings.patch({ [key]: value }))
}

async function setLines(event: Event) {
  const value = Number((event.target as HTMLSelectElement).value)
  if (Number.isNaN(value) || current.value?.detailLines === value) return
  await ui.perform(() => settings.patch({ detailLines: value }))
}

const WEEK_START_OPTIONS = [
  { value: 'mon', label: '周一', def: true },
  { value: 'sun', label: '周日', def: false },
]
const DETAIL_LINES_OPTIONS = [1, 2, 3, 4, 5, 6, 7, 8]
const DND_TIMES = Array.from({ length: 24 * 4 }, (_, i) => {
  const h = String(Math.floor(i / 4)).padStart(2, '0')
  const m = String((i % 4) * 15).padStart(2, '0')
  return `${h}:${m}`
})

// ---- 飞书（每日日志推草稿）：凭证输入、浏览器授权、日志文件夹、日终提醒 ----

const REDIRECT_URI = 'http://127.0.0.1:47826/callback'
const feishuStatus = ref<FeishuStatus | null>(null)
const feishuAppId = ref('')
const feishuSecret = ref('')
const feishuBusy = ref(false)
let unlistenFeishu: UnlistenFn | undefined

async function loadFeishuStatus() {
  try {
    feishuStatus.value = await api.feishu.status()
  } catch {
    feishuStatus.value = null
  }
}

// 设置可能在别的窗口被改（比如日志窗口），凭证输入框跟随设置但别打断正在输入的值
watch(
  () => current.value,
  (value) => {
    if (!value) return
    if (feishuAppId.value !== value.feishuAppId && document.activeElement?.id !== 'feishu-app-id') {
      feishuAppId.value = value.feishuAppId
    }
    if (feishuSecret.value !== value.feishuAppSecret && document.activeElement?.id !== 'feishu-secret') {
      feishuSecret.value = value.feishuAppSecret
    }
  },
)

async function saveFeishuCredentials() {
  const nextId = feishuAppId.value.trim()
  const nextSecret = feishuSecret.value.trim()
  if (nextId === (current.value?.feishuAppId ?? '') && nextSecret === (current.value?.feishuAppSecret ?? '')) return
  await ui.perform(() => settings.patch({ feishuAppId: nextId, feishuAppSecret: nextSecret }))
  await loadFeishuStatus()
}

/** 授权前先把输入框里的凭证落库，保证 Rust 端用的是刚填的这组 */
async function startFeishuAuth() {
  await saveFeishuCredentials()
  feishuBusy.value = true
  try {
    await api.feishu.authorize()
    ui.notify('已打开浏览器，请在飞书页面完成授权')
  } catch (error) {
    feishuBusy.value = false
    ui.notify(messageOf(error))
  }
}

async function stopFeishuAuth() {
  await ui.perform(() => api.feishu.disconnect())
  await loadFeishuStatus()
}

async function setFeishuFolder(event: Event) {
  const input = event.target as HTMLInputElement
  const value = input.value.trim() || '工作日志'
  input.value = value
  await ui.perform(() => settings.patch({ feishuFolder: value }))
}

async function copyRedirect() {
  try {
    await navigator.clipboard.writeText(REDIRECT_URI)
    ui.notify('回调地址已复制')
  } catch {
    ui.notify('复制失败')
  }
}

onMounted(() => {
  void loadFeishuStatus()
  void listen<{ ok: boolean; message: string }>('feishu-auth-changed', (event) => {
    feishuBusy.value = false
    ui.notify(event.payload.message)
    void loadFeishuStatus()
  }).then((unlisten) => (unlistenFeishu = unlisten))
})

onUnmounted(() => unlistenFeishu?.())
</script>

<template>
  <div class="settings">
    <header class="bar" data-tauri-drag-region>
      <span class="bar-title" data-tauri-drag-region>设置</span>
      <button class="close" title="关闭设置" @click="ui.perform(() => api.settingsWindow.hide())"><Icon name="close" :size="14" /></button>
    </header>

    <div class="body">
      <nav class="side">
        <p class="side-title">设置分类</p>
        <button
          v-for="item in CATEGORIES"
          :key="item.id"
          class="side-item"
          :class="{ active: category === item.id }"
          @click="category = item.id"
        >
          <Icon :name="item.icon" :size="14" />
          {{ item.id }}
        </button>
      </nav>

      <section class="content">
        <!-- 通用 -->
        <template v-if="category === '通用'">
          <p class="sec">启动</p>
          <div class="row">
            <div class="row-label">
              <span>开机自动启动</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <button class="switch" :class="{ on: current?.autostart }" role="switch" :aria-checked="current?.autostart ?? false" @click="flip('autostart')">
              <span class="knob" />
            </button>
            <p class="hint">登录 Windows 后自动打开待办贴面板。</p>
          </div>
          <div class="row">
            <div class="row-label">
              <span>开机启动后隐藏到托盘</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <button class="switch" :class="{ on: current?.autostartHide }" role="switch" :aria-checked="current?.autostartHide ?? false" @click="flip('autostartHide')">
              <span class="knob" />
            </button>
            <p class="hint">仅登录 Windows 自动启动时隐藏到托盘；手动双击启动仍显示面板。</p>
          </div>

          <p class="sec">提醒与通知</p>
          <div class="row">
            <div class="row-label">
              <span>系统通知</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <button class="switch" :class="{ on: current?.notifySystem }" role="switch" :aria-checked="current?.notifySystem ?? false" @click="flip('notifySystem')">
              <span class="knob" />
            </button>
            <p class="hint">到点提醒会发送 Windows 通知。启动或恢复时也会补发当天错过且尚未处理的提醒。提醒遵循勿扰时段。</p>
          </div>
          <div class="row">
            <div class="row-label">
              <span>页签消息角标</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <button class="switch" :class="{ on: current?.notifyBadge }" role="switch" :aria-checked="current?.notifyBadge ?? false" @click="flip('notifyBadge')">
              <span class="knob" />
            </button>
            <p class="hint">面板收起并保留页签时，待办页签显示待处理提醒数量，数字最多显示 99。</p>
          </div>
          <div class="row">
            <div class="row-label">
              <span>托盘图标闪烁</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <button class="switch" :class="{ on: current?.notifyTrayBlink }" role="switch" :aria-checked="current?.notifyTrayBlink ?? false" @click="flip('notifyTrayBlink')">
              <span class="knob" />
            </button>
            <p class="hint">面板收起或未聚焦时，有新提醒会让托盘图标闪烁。</p>
          </div>
          <div class="row">
            <div class="row-label">
              <span>使用引导</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <button class="pill-btn" @click="replayOnboarding">重新查看引导</button>
            <p class="hint">再看一遍首次启动的四步漫游引导。</p>
          </div>
          <div class="row">
            <div class="row-label">
              <span>提醒提示音</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <div class="sound-row">
              <select
                class="control"
                :value="settings.current?.remindSound || 'ring-default'"
                @change="ui.perform(() => settings.patch({ remindSound: ($event.target as HTMLSelectElement).value }))"
              >
                <option value="off">关闭</option>
                <option v-for="ring in RING_NAMES" :key="ring" :value="ring">{{ RING_LABELS[ring] }}</option>
              </select>
              <button class="sound-preview" title="试听" @click="playRemindSound(settings.current?.remindSound || 'ring-default')">▶ 试听</button>
            </div>
            <p class="hint">选择待办提醒的提示音，可试听。</p>
          </div>
          <div class="row">
            <div class="row-label">
              <span>勿扰时段</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <div class="times">
              <input class="control time" type="time" :value="current?.dndStart ?? '22:00'" @change="setStr('dndStart', $event)" />
              <span class="times-sep">至</span>
              <input class="control time" type="time" :value="current?.dndEnd ?? '08:00'" @change="setStr('dndEnd', $event)" />
            </div>
            <p class="hint">该时段对所有提醒生效。期间暂停系统通知，结束后再提醒。</p>
          </div>

          <p class="sec">隐私锁</p>
          <div class="row">
            <div class="row-label">
              <span>隐私锁</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <select class="control" disabled title="便签就绪后提供">
              <option>未开启</option>
            </select>
            <p class="hint">保护普通便签和时间轴便签。便签功能就绪后提供。</p>
          </div>
        </template>

        <!-- 面板设置 -->
        <template v-else-if="category === '面板设置'">
          <div class="row">
            <div class="row-label">
              <span>贴边方式</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <select class="control" :value="current?.dockMode ?? 'tab'" @change="setDockPart('dockMode', ($event.target as HTMLSelectElement).value)">
              <option value="tab">贴边保留便签</option>
              <option value="hidden">贴边隐藏</option>
            </select>
            <p class="hint">贴边方向不用选：把面板拖到哪条屏幕边缘，就会自动贴到哪边。这里只决定收起后保留便签还是整个隐藏。</p>
            <p class="row-label"><span>展开方式</span></p>
            <select class="control" :value="current?.expandMode ?? 'hover'" @change="setExpandMode(($event.target as HTMLSelectElement).value as 'hover' | 'click')">
              <option value="hover">鼠标移入展开</option>
              <option value="click">点击便签展开</option>
            </select>
            <p class="hint">收起后重新打开面板的方式：移入页签立即展开，或点击页签才展开</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>恢复默认大小和位置</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <button class="pill-btn" @click="resetLayout">恢复默认大小和位置</button>
            <p class="hint">恢复默认大小 480×680、位置、页签大小和宽度，并重新贴边。字体和字号保持不变。</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>页签大小</span>
              <Icon name="info" :size="12" class="info" title="调整贴边页签的文字和图标，默认 13，可选 13 至 20" />
            </div>
            <select class="control" :value="current?.tabSize ?? 13" @change="setNumber('tabSize', $event)">
              <option v-for="size in TAB_SIZES" :key="size" :value="size">{{ size }}{{ size === 13 ? '（默认）' : '' }}</option>
            </select>
          </div>

          <div class="row">
            <div class="row-label">
              <span>页签宽度</span>
              <Icon name="info" :size="12" class="info" title="整列调整时拖动页签统一调宽；按内容调整时每个页签随标题变化。拖宽行为后续版本接入" />
            </div>
            <select class="control" :value="current?.tabWidthMode ?? 'whole'" @change="setTabWidthMode($event)">
              <option value="whole">整列调整（默认）</option>
              <option value="auto">按内容调整</option>
            </select>
          </div>

          <div class="row">
            <div class="row-label">
              <span>页签展示数量</span>
              <Icon name="info" :size="12" class="info" title="可同时展示的页签总数，包含待办、便签库和＋号页签" />
            </div>
            <select class="control" :value="current?.tabCount ?? 10" @change="setNumber('tabCount', $event)">
              <option v-for="count in TAB_COUNTS" :key="count" :value="count">{{ count }}{{ count === 10 ? '（默认）' : '' }}</option>
            </select>
          </div>

          <div class="row">
            <div class="row-label">
              <span>字体和字号</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <button class="pill-btn accent" @click="restoreFonts">恢复默认字体和字号</button>
          </div>

          <p class="preview">LiteDo Aa 123</p>

          <div class="row">
            <div class="row-label">
              <span>字体</span>
              <Icon name="info" :size="12" class="info" title="选择待办和便签正文使用的本机字体；本机未安装的字体将使用系统备用字体" />
            </div>
            <select class="control" :value="current?.fontFamily ?? ''" @change="setFontFamily">
              <option value="">系统默认</option>
              <option v-for="font in FONTS" :key="font" :value="font">{{ font }}</option>
            </select>
            <p class="hint">选择待办和便签正文使用的本机字体；本机未安装的字体将使用系统备用字体。</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>正文字号</span>
              <Icon name="info" :size="12" class="info" title="调整待办和便签正文，以及待办的安排日期、提醒和标签。默认 13 号，可选 10 至 20 号" />
            </div>
            <select class="control" :value="current?.bodyFontSize ?? 13" @change="setNumber('bodyFontSize', $event)">
              <option v-for="size in BODY_SIZES" :key="size" :value="size">{{ size }}{{ size === 13 ? '（默认）' : '' }}</option>
            </select>
          </div>

          <div class="row">
            <div class="row-label">
              <span>界面字号</span>
              <Icon name="info" :size="12" class="info" title="调整页签、导航、菜单和工具栏文字及图标。默认 13 号，可选 12 至 17 号" />
            </div>
            <select class="control" :value="current?.uiFontSize ?? 13" @change="setNumber('uiFontSize', $event)">
              <option v-for="size in UI_SIZES" :key="size" :value="size">{{ size }}{{ size === 13 ? '（默认）' : '' }}</option>
            </select>
          </div>

          <div class="row">
            <div class="row-label">
              <span>字体颜色</span>
              <Icon name="info" :size="12" class="info" title="分别调整页签文字、导航文字、待办标题、待办详情、日期与提醒、便签标题、便签详情、已完成待办、界面标题和辅助说明" />
            </div>
            <select class="control" :value="fontColorMode" @change="setFontColorMode">
              <option value="">跟随皮肤</option>
              <option value="custom">自定义</option>
            </select>
            <p class="hint">分别调整页签文字、导航文字、待办标题、待办详情、日期与提醒、便签标题、便签详情、已完成待办、界面标题和辅助说明。保留选中态、逾期、优先级和标签的状态颜色，不覆盖正文手动设置的颜色。</p>
          </div>

          <!-- 自定义字色：十行，每行一个色板 + 原生取色器 + 恢复 -->
          <template v-if="fontColorMode === 'custom'">
            <div v-for="row in FONT_COLOR_ROWS" :key="row.key" class="row font-color-row">
              <div class="row-label">
                <span>{{ row.label }}</span>
              </div>
              <div class="color-tools">
                <div class="color-anchor">
                  <button
                    class="color-dot"
                    :style="colorOf(row.key) ? { background: colorOf(row.key)! } : undefined"
                    :class="{ empty: !colorOf(row.key) }"
                    :title="`设置${row.label}颜色`"
                    @click="colorOpenFor = colorOpenFor === row.key ? null : row.key"
                  />
                  <div v-if="colorOpenFor === row.key" class="color-pop">
                    <div class="swatch-grid">
                      <button
                        v-for="color in PALETTE"
                        :key="color"
                        class="swatch"
                        :style="{ background: color }"
                        @click="pickFontColor(row.key, color)"
                      />
                    </div>
                    <label class="custom-pick">
                      自定义
                      <input type="color" :value="colorOf(row.key) ?? '#355c74'" @input="pickCustomColor(row.key, $event)" />
                    </label>
                  </div>
                </div>
                <button v-if="colorOf(row.key)" class="pill-btn" @click="pickFontColor(row.key, null)">恢复</button>
                <span v-else class="follow">跟随皮肤</span>
              </div>
            </div>
            <p class="preview">· LiteDo Aa 123</p>
          </template>
        </template>

        <!-- 个性化 -->
        <template v-else-if="category === '个性化'">
          <div class="row">
            <div class="row-label">
              <span>一周开始日</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <select class="control" :value="current?.weekStart ?? 'mon'" @change="setStr('weekStart', $event)">
              <option v-for="option in WEEK_START_OPTIONS" :key="option.value" :value="option.value">{{ option.label }}{{ option.def ? '（默认）' : '' }}</option>
            </select>
            <p class="hint">选择周一或周日作为一周的第一天。影响本周、本月小日历和日历视图的星期排列。</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>待办文本识别</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <select class="control" disabled title="后续版本提供">
              <option>已开启</option>
            </select>
            <p class="hint">输入时识别日期、时间、提醒等信息。后续版本提供。</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>列表显示详情</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <button class="switch" :class="{ on: current?.showDetails }" role="switch" :aria-checked="current?.showDetails ?? false" @click="flip('showDetails')">
              <span class="knob" />
            </button>
            <p class="hint">开启后在待办标题下预览详情备注；右侧可设置预览行数。</p>
          </div>
          <div class="row">
            <div class="row-label">
              <span>详情预览行数</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <select class="control" :value="current?.detailLines ?? 3" :disabled="!current?.showDetails" @change="setLines($event)">
              <option v-for="count in DETAIL_LINES_OPTIONS" :key="count" :value="count">{{ count }} 行</option>
            </select>
          </div>

          <div class="row">
            <div class="row-label">
              <span>已完成子任务移到末尾</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <button class="switch" :class="{ on: current?.doneStepsEnd }" role="switch" :aria-checked="current?.doneStepsEnd ?? false" @click="flip('doneStepsEnd')">
              <span class="knob" />
            </button>
            <p class="hint">开启后，已完成的子任务排在同级未完成子任务之后；关闭后子任务保留原位置。</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>列表展示详情图片</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <select class="control" disabled title="后续版本提供">
              <option>已开启</option>
            </select>
            <p class="hint">在主列表和四象限中展示详情图片。后续版本提供。</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>待办日期归属</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <select class="control" :value="current?.dateAttribution ?? 'work'" @change="choose('dateAttribution', ($event.target as HTMLSelectElement).value as Settings['dateAttribution'])">
              <option v-for="option in ATTRIBUTION_OPTIONS" :key="option.value" :value="option.value">{{ selectLabel(ATTRIBUTION_OPTIONS, option.value) }}</option>
            </select>
            <p class="hint">{{ ATTRIBUTION_OPTIONS.find(o => o.value === current?.dateAttribution)?.hint }}</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>逾期待办</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <select class="control" :value="current?.overdueMode ?? 'show'" @change="choose('overdueMode', ($event.target as HTMLSelectElement).value as Settings['overdueMode'])">
              <option v-for="option in OVERDUE_OPTIONS" :key="option.value" :value="option.value">{{ selectLabel(OVERDUE_OPTIONS, option.value) }}</option>
            </select>
            <p class="hint">{{ OVERDUE_OPTIONS.find(o => o.value === current?.overdueMode)?.hint }}</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>列表排序方式</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <select class="control" :value="current?.sortMode ?? 'added-desc'" @change="choose('sortMode', ($event.target as HTMLSelectElement).value as Settings['sortMode'])">
              <option v-for="option in SORT_OPTIONS" :key="option.value" :value="option.value">{{ selectLabel(SORT_OPTIONS, option.value) }}</option>
            </select>
            <p class="hint">{{ SORT_OPTIONS.find(o => o.value === current?.sortMode)?.hint }}</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>四象限排序</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <select class="control" :value="current?.quadrantSort ?? 'time'" @change="choose('quadrantSort', ($event.target as HTMLSelectElement).value as Settings['quadrantSort'])">
              <option value="time">按时间（默认）</option>
              <option value="added">按添加时间</option>
              <option value="priority">按优先级</option>
              <option value="manual">手动排序</option>
            </select>
            <p class="hint">四象限里的待办排序：按时间未完成看截止时间、已完成看完成时间；手动排序保持当前顺序。</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>待办进度显示</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <select class="control" :value="current?.progressMode ?? 'selected'" @change="choose('progressMode', ($event.target as HTMLSelectElement).value as Settings['progressMode'])">
              <option value="selected">指定待办显示（默认）</option>
              <option value="all">全部显示</option>
            </select>
            <p class="hint">指定显示时，可在待办右键里开启、关闭进度显示。</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>待办列表自动编号</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <button class="switch" :class="{ on: current?.numbering }" role="switch" :aria-checked="current?.numbering ?? true" @click="flipNumbering">
              <span class="knob" />
            </button>
            <p class="hint">在今天、本周、本月和待安排的待办标题前显示序号。未完成和已完成分别从 1 开始，子任务在同级内编号。</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>进度展示方式</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <select class="control" :value="current?.progressStyle ?? 'capsule'" @change="choose('progressStyle', ($event.target as HTMLSelectElement).value as Settings['progressStyle'])">
              <option value="capsule">胶囊（默认）</option>
              <option value="bar">进度条</option>
              <option value="ring">细环</option>
              <option value="water">水位</option>
            </select>
            <p class="hint">细环、水位：右键完成圆圈设置百分比。进度条、胶囊：点击或右键设置。设为 100% 即标记完成。</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>今日待办完成动画</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <select
              class="control"
              :value="settings.completionAnim || 'cat'"
              @change="ui.perform(() => settings.patch({ completionAnim: ($event.target as HTMLSelectElement).value }))"
            >
              <option value="cat">可爱猫咪</option>
              <option value="check">简洁勾选</option>
              <option value="off">关闭</option>
            </select>
            <p class="hint">今天的待办全部完成时播放。完成后可撤销最后一条。</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>快速录音</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <button class="switch" :class="{ on: current?.quickRecord }" role="switch" :aria-checked="current?.quickRecord ?? false" @click="flip('quickRecord')">
              <span class="knob" />
            </button>
            <p class="hint">开启后，输入框为空时出现麦克风入口：点一下开始，再点一下停止。录音保存在本机数据目录，不自动转写、不上传。</p>
          </div>
          <div class="row" v-if="current?.quickRecord">
            <div class="row-label">
              <span>录音文件夹</span>
            </div>
            <button class="pill-btn" @click="openRecordingsFolder">打开录音文件夹</button>
            <p class="hint">录音文件保存在本机数据目录的 recordings 文件夹，可自行另存备份。</p>
          </div>
        </template>

        <!-- 关于 -->
        <template v-else-if="category === '关于'">
          <div class="about">
            <CatFace :size="56" />
            <p class="about-name">LiteDo</p>
            <p class="about-slogan">随手一贴，轻松完成</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>当前版本</span>
            </div>
            <span class="version-text">v{{ version }}</span>
          </div>

          <div class="row">
            <div class="row-label">
              <span>检查更新</span>
              <Icon name="info" :size="12" class="info" title="及时获得功能改进与问题修复" />
            </div>
            <button class="pill-btn accent" :disabled="checking" @click="checkUpdate">{{ checkText }}</button>
          </div>

          <div class="row">
            <div class="row-label">
              <span>自动提醒新版本</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <button class="switch" :class="{ on: current?.updateAutoRemind }" role="switch" :aria-checked="current?.updateAutoRemind ?? false" @click="flip('updateAutoRemind')">
              <span class="knob" />
            </button>
          </div>

          <div class="row">
            <div class="row-label">
              <span>上次检查时间</span>
            </div>
            <span class="version-text">{{ lastCheckText }}</span>
          </div>

          <p class="sec" style="text-align: center">更新记录</p>
          <div class="changelog">
            <p><b>2026-12-18（3）</b>　引用交互重做：引用里按回车继续引用（不再跳出去），连按两次回车（空行上回车）表示引用结束，光标自动落到引用外面接着写；修复引用里换行样式丢失、老内容引用回车异常等问题。</p>
            <p><b>2026-12-18（2）</b>　分组可以改名了：便签库的分组行右键菜单新增「重命名分组」，双击组名也能直接改；分组视图头部新增「重命名」按钮，双击面包屑里的分组名同样生效。</p>
            <p><b>2026-12-18</b>　编辑待办弹窗的「所属清单」可以直接新建清单了：输入名字点「添加」或回车，自动配色并选给当前待办；便签新增文字背景色：正文工具栏和记录格式菜单都能给选中文字加底色（含「无底色」清除），外部粘贴来的底色现在也能保存；日历视图色块跟随优先级显示颜色（高红/中橙/低绿），改优先级实时变色。</p>
            <p><b>2026-12-15</b>　提醒修复专场：重复待办的到点提醒此前被处理过（忽略/稍后/完成过一天）就不再响，现在每天准点提醒；修复部分机器上提示「no such table: reminder_log」导致提醒全部失灵的问题（更新后首次启动自动修复，历史记录不丢）；取消勾选已完成的待办后，它的到点提醒会恢复；「稍后提醒」对重复待办按当次生效。</p>
            <p><b>2026-12-13</b>　贴边收起条全面修复：条窗口缩到页签实际大小，页签上下的透明区域不再挡住后面窗口的点击；点其他软件后收起条保持置顶不再被遮挡；显示器改缩放/跨屏/插拔后自动贴回屏幕边缘且不再偏移；便签引用（blockquote）修好——空引用行回车直接跳出、引用和代码块按钮再点一次取消、「正文/标题」下拉可以把引用和代码块转回正文。</p>
            <p><b>2026-12-09（2）</b>　新增「每日日志」：一键把今日完成、明日计划和工作心得整理成文档，推到飞书个人云空间成草稿（仅自己可见），支持插图（自动生成 docx 嵌入正文）、本地存档与历史、日终提醒；时间轴记录右键「插入」开放图片/附件/表格；便签右键新增隐藏锁（密码保护，锁定便签内容需输密码查看）、复制（整份含时间轴记录）、导出（.txt）和移动到分组；修复日历视图偶发点不开编辑、点击被拖动吃掉的问题；设置新增「飞书」分区。</p>
            <p><b>2026-12-09</b>　日期/时间选择全面对齐原版：安排日期（支持起止区间两次点选）、提醒、记录时间、归档执行时间都换成整页日历弹窗（农历、节气、节日、回到今天、今天/明天/后天/待安排快捷、选择时分步进器）；日历视图待办右键菜单与主窗口一致；到点提醒改为系统级通知（可在设置关闭），提醒弹层不再顶开贴边收起的面板；贴边收起修复：把面板推进边缘即吸附并收进边缘（推过头也吸附）、拖动中不再误收起；收起条「待办」页签左上角显示待处理提醒角标；时间轴记录新增关联（可关联待办或便签，点击直达）、右键格式菜单（字色/行间距/链接/撤销重做等）、自动归档规则（按天/周/月保留最近 N 条，到点自动执行）；分组视图对齐原版排版与右键菜单、便签栏分组标识；修复区间日期不生效、标签弹层被裁剪、分组空白便签误显示等问题。</p>
            <p><b>2026-12-07</b>　所有弹出层收进面板：到点提醒、编辑待办、确认框、新增便签等不再压住页签栏；新增窗口宽度把手（拖页签栏与面板的分界线调窗口宽度，与页签栏宽度把手分开）；时间轴便签记录支持编辑（双击或悬停点笔）和 **加粗** 样式；修复「点击便签展开」时面板跳到另一侧贴边、弹窗超出窗口、点击后误自动收起、便签库页签选中态不切换四个问题。</p>
            <p><b>2026-12-04</b>　拖拽排序全面修复并覆盖所有视图（待办/本周/本月/日历，拖到另一天=改期、子任务排序、含紧凑模式）、贴边方式简化为两种、新增展开方式设置（移入/点击）、到点提醒弹窗对齐原版、更新源国内加速、分组视图快捷添加、便签库卡片右键菜单。</p>
            <p><b>2026-12-02</b>　应用内自动更新、便签分组页签（生成到侧边）与分组视图、日历紧凑模式与独立排序、时间轴日期大纲、按截止时间排序、图片复制粘贴、创建待办占位符、日历置顶默认关闭。</p>
            <p><b>2026-11-26</b>　四象限、编辑待办、标签管理、消息中心、设置窗口、周/月视图重构、子任务自动进度、日历文字颜色自选、页签栏宽度拖动、系统通知与开机自启、日历显示日筛选、本机字体与文字颜色。</p>
            <p><b>2026-11-25</b>　首个内部版本：待办与清单、侧边栏、贴边收起、11 套皮肤、日历视图、透明度自适应文字。</p>
          </div>
        </template>

        <!-- 数据（R-09：备份与迁移 + 本机存储） -->
        <template v-else-if="category === '飞书'">
          <p class="sec">应用凭证</p>
          <div class="row">
            <div class="row-label">
              <span>App ID</span>
              <Icon name="info" :size="12" class="info" title="飞书开放平台企业自建应用的 App ID" />
            </div>
            <input id="feishu-app-id" v-model="feishuAppId" class="control" placeholder="cli_…" @change="saveFeishuCredentials" />
            <p class="hint">在飞书开发者后台（open.feishu.cn）创建企业自建应用，在「凭证与基础信息」里获取。</p>
          </div>
          <div class="row">
            <div class="row-label">
              <span>App Secret</span>
              <Icon name="info" :size="12" class="info" title="应用密钥，只保存在本机，用于换取你自己的访问令牌" />
            </div>
            <input id="feishu-secret" v-model="feishuSecret" class="control" type="password" placeholder="应用密钥" @change="saveFeishuCredentials" />
            <p class="hint">只存在本机数据库里，不会上传。</p>
          </div>

          <p class="sec">授权</p>
          <div class="row">
            <div class="row-label">
              <span>授权状态</span>
              <Icon name="info" :size="12" class="info" title="授权后 LiteDo 以你的身份创建文档" />
            </div>
            <div class="feishu-state">
              <span :class="{ ok: feishuStatus?.authorized }">{{ feishuStatus?.authorized ? `已授权：${feishuStatus.name}` : '未授权' }}</span>
              <button class="pill-btn accent" :disabled="feishuBusy" @click="startFeishuAuth">{{ feishuBusy ? '等待授权…' : '去授权' }}</button>
              <button v-if="feishuStatus?.authorized" class="pill-btn" @click="stopFeishuAuth">解除授权</button>
            </div>
            <p class="hint">点「去授权」会打开浏览器登录飞书；令牌到期自动续，约 30 天需重新授权一次。</p>
          </div>
          <div class="row">
            <div class="row-label">
              <span>应用后台要配的三处</span>
              <Icon name="info" :size="12" class="info" title="授权前先在开放平台把应用配置好" />
            </div>
            <p class="hint feishu-steps">
              ①「权限管理」开通 <code>drive:drive</code> 和 <code>offline_access</code> 两项权限；<br />
              ②「安全设置 → 重定向 URL」添加 <code class="path-code">{{ REDIRECT_URI }}</code>
              <button class="pill-btn small" title="复制回调地址" @click="copyRedirect">复制</button>；<br />
              ③「版本管理与发布」创建版本并启用（企业版可能需要管理员审批）。
            </p>
          </div>

          <p class="sec">每日日志</p>
          <div class="row">
            <div class="row-label">
              <span>日志文件夹</span>
              <Icon name="info" :size="12" class="info" title="推送的文档放在个人云空间根目录的这个文件夹里，没有会自动创建" />
            </div>
            <input class="control" :value="current?.feishuFolder ?? '工作日志'" @change="setFeishuFolder" />
            <p class="hint">推送的文档仅自己可见（相当于草稿），编辑满意后再自行共享或发布。</p>
          </div>
          <div class="row">
            <div class="row-label">
              <span>日终提醒</span>
              <Icon name="info" :size="12" class="info" title="到点弹一次提醒写日志，当天不重复" />
            </div>
            <button class="switch" :class="{ on: current?.dailyLogRemind }" role="switch" :aria-checked="current?.dailyLogRemind ?? false" @click="flip('dailyLogRemind')">
              <span class="knob" />
            </button>
            <input
              v-if="current?.dailyLogRemind"
              class="control time"
              type="time"
              :value="current?.dailyLogRemindTime ?? '18:00'"
              @change="setStr('dailyLogRemindTime', $event)"
            />
            <p class="hint">到点弹一条提醒，点「去生成」直接打开每日日志窗口。</p>
          </div>
          <div class="row">
            <div class="row-label">
              <span>打开日志窗口</span>
            </div>
            <button class="pill-btn" @click="ui.perform(() => api.dailyLog.toggle())">打开每日日志</button>
            <p class="hint">生成、编辑、推送和近期日志都在日志窗口里；主面板「… → 每日日志」也能打开。</p>
          </div>
        </template>

        <template v-else-if="category === '数据'">
          <p class="sec">数据存放位置</p>
          <div class="row">
            <div class="row-label">
              <span>当前数据目录</span>
              <Icon name="info" :size="12" class="info" title="待办、便签、备份、附件和录音都保存在这个文件夹" />
            </div>
            <button class="pill-btn" @click="changeDataLocation">更改位置…</button>
            <button v-if="dataCustom && !dataPortable" class="pill-btn" @click="useDefaultDataLocation">用默认位置</button>
            <p class="hint"><code class="path-code">{{ dataLocation || '读取中…' }}</code><template v-if="dataPortable">（便携模式：跟程序目录走）</template><template v-else-if="dataCustom">（用户自选）</template>。更改后会自动迁移数据并重启应用生效。</p>
          </div>
          <p class="sec">备份与迁移</p>
          <div class="row">
            <div class="row-label">
              <span>备份内容</span>
              <Icon name="info" :size="12" class="info" title="导出这台电脑上 LiteDo 的全部待办、清单、标签和设置" />
            </div>
            <div class="checks">
              <button class="check-chip" :class="{ on: backupData }" @click="backupData = true">数据</button>
              <button class="check-chip" :class="{ on: backupSettings }" @click="backupSettings = true">设置</button>
            </div>
            <p class="hint">导出这台电脑上 LiteDo 的全部数据，不区分账号。</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>导出备份</span>
            </div>
            <button class="pill-btn accent" :disabled="exporting" @click="exportBackup">{{ exporting ? '正在导出…' : '导出备份' }}</button>
            <p class="hint">备份是带时间戳的完整快照文件（.db），换电脑或恢复数据时用它整体还原。</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>备份密码</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <input class="control" type="password" disabled placeholder="后续版本提供" />
          </div>

          <p class="sec">其他导出</p>
          <div class="row">
            <div class="row-label">
              <span>导出可阅读副本</span>
            </div>
            <button class="pill-btn" :disabled="exportingReadable" @click="exportReadable">{{ exportingReadable ? '正在生成…' : '导出可阅读副本' }}</button>
            <p class="hint">生成一个带时间戳的 HTML 文件，只能查看，不能导回应用恢复。</p>
          </div>

          <div class="row">
            <div class="row-label">
              <span>导入备份</span>
            </div>
            <button class="pill-btn" :disabled="importing" @click="importBackup">{{ importing ? '正在处理…' : '导入备份' }}</button>
            <p class="hint">选备份文件先检查，确认后整体还原本机的待办、清单和标签；本机设置保持不变。</p>
          </div>

          <p class="sec">本机存储</p>
          <div class="row">
            <div class="row-label">
              <span>数据保存位置</span>
            </div>
            <div class="dir-tools">
              <span class="dir-path" :title="dataDir">{{ dataDir || '…' }}</span>
              <button class="pill-btn" @click="openDir">打开目录</button>
              <button class="pill-btn" @click="copyDir">复制路径</button>
            </div>
            <p class="hint">LiteDo 的数据库就存在这个目录里。日常请勿手动移动数据库文件；换电脑请用上方的备份。</p>
          </div>
        </template>

        <!-- 快捷键（S 组） -->
        <template v-else-if="category === '快捷键'">
          <p class="hint block">点击快捷键后按下新的组合键，Esc 取消。修改后立即生效，重启仍保留；系统全局快捷键不能与其他应用占用的组合冲突。只能用 Ctrl 或 Alt 组合键，或 F1 到 F12。</p>

          <div v-for="row in SHORTCUT_ROWS" :key="row.key" class="row">
            <div class="row-label">
              <span>{{ row.label }}</span>
            </div>
            <div class="key-tools">
              <button class="key-chip" :class="{ capturing: capturing === row.key }" @click="startCapture(row.key)">
                {{ capturing === row.key ? '请按组合键…' : shortcutOf(row.key) }}
              </button>
              <button v-if="shortcutOf(row.key) !== DEFAULT_SHORTCUTS[row.key]" class="pill-btn" @click="resetShortcut(row.key)">恢复</button>
            </div>
          </div>

          <div class="row">
            <div class="row-label">
              <span>全部恢复默认</span>
            </div>
            <button class="pill-btn" @click="resetAllShortcuts">全部恢复默认</button>
          </div>

          <div class="row">
            <div class="row-label">
              <span>便签相关快捷键</span>
            </div>
            <button class="pill-btn" disabled>后续版本提供</button>
            <p class="hint">立即保存、快速录音、检索导出等便签相关的全局快捷键，等便签功能就绪后开放。</p>
          </div>

          <p class="sec">基础键盘操作</p>
          <p class="hint block">Tab / Shift+Tab 切换焦点；方向键浏览列表；Enter 确认或展开；Space 完成待办或操作当前控件；Esc 取消或关闭；Shift+F10 打开待办菜单。文字输入区保留复制、粘贴、剪切、全选与系统撤销。这些基础操作不重映射。</p>
        </template>

        <!-- 还没有内容的分类 -->
        <template v-else>
          <div class="row">
            <div class="row-label">
              <span>{{ category }}</span>
            </div>
            <p class="hint">这一分类的设置后续版本提供。</p>
          </div>
        </template>
      </section>
    </div>

    <Toast />
    <ConfirmDialog />
  </div>
</template>

<style scoped>
.settings {
  display: flex;
  flex-direction: column;
  height: calc(100vh - 16px);
  margin: 8px;
  /* 圆角 + 边框（本次更新）：窗口透明，面板画成圆角卡片 */
  border: 1px solid var(--panel-border, var(--line));
  border-radius: calc(12px * var(--scale));
  background: var(--surface-panel);
  color: var(--text-1);
  overflow: hidden;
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

.body {
  display: flex;
  flex: 1;
  min-height: 0;
}

.side {
  display: flex;
  flex: none;
  flex-direction: column;
  gap: 2px;
  width: 132px;
  padding: 12px 8px;
  border-right: 1px solid var(--line);
  background: var(--subtle);
}

.side-title {
  margin: 0 0 6px 8px;
  color: var(--text-3);
  font-size: 10.5px;
}

.side-item {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 32px;
  padding: 0 10px;
  border-radius: 8px;
  color: var(--text-2);
  font-size: 12.5px;
  text-align: left;
}

.side-item:hover {
  background: var(--hover);
  color: var(--text-1);
}

.side-item.active {
  background: var(--tint-16);
  color: var(--accent-strong);
  font-weight: 600;
}

.content {
  flex: 1;
  min-width: 0;
  padding: 6px 22px 16px;
  overflow-y: auto;
}

/* 行式布局：左标签 + ⓘ，右控件，行间细分隔线 */
.row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px 12px;
  padding: 11px 0;
  border-bottom: 1px solid color-mix(in srgb, var(--line) 55%, transparent);
}

.row-label {
  display: flex;
  align-items: center;
  gap: 5px;
  flex: 1;
  min-width: 0;
  font-size: 12.5px;
  font-weight: 550;
}

.info {
  color: var(--text-3);
}

.hint {
  flex-basis: 100%;
  margin: 2px 0 0;
  color: var(--fc-hint);
  font-size: 10.5px;
  line-height: 1.6;
}

.control {
  flex: none;
  width: 168px;
  height: 30px;
  padding: 0 8px;
  border: 1px solid var(--input-border);
  border-radius: 8px;
  background: var(--surface-input);
  color: var(--text-1);
  font-size: 12px;
}

.control:disabled {
  color: var(--text-3);
  cursor: not-allowed;
}

.pill-btn {
  height: 30px;
  padding: 0 12px;
  border: 1px solid var(--line);
  border-radius: 999px;
  color: var(--text-2);
  font-size: 11.5px;
}

.pill-btn:hover {
  background: var(--hover);
  color: var(--text-1);
}

.pill-btn.accent {
  border-color: color-mix(in srgb, var(--accent) 40%, transparent);
  background: var(--tint-16);
  color: var(--accent-strong);
}

.pill-btn.accent:hover {
  background: var(--tint-26);
}

.sec {
  margin: 14px 0 2px;
  color: var(--text-3);
  font-size: 10.5px;
  font-weight: 650;
  letter-spacing: 0.04em;
}

.times {
  display: flex;
  align-items: center;
  gap: 6px;
}

.times .time {
  width: 110px;
}

.times-sep {
  color: var(--text-3);
  font-size: 11.5px;
}

.preview {
  margin: 10px 0;
  padding: 10px 12px;
  border: 1px dashed color-mix(in srgb, var(--line) 80%, transparent);
  border-radius: 9px;
  color: var(--text-1);
  font-size: calc(13px * var(--body-scale, 1));
  text-align: center;
}

.switch {
  position: relative;
  width: 34px;
  height: 20px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--text-3) 32%, transparent);
  transition: background-color 0.15s ease;
}

.switch .knob {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: #ffffff;
  box-shadow: 0 1px 2px rgb(0 0 0 / 25%);
  transition: left 0.15s ease;
}

.switch.on {
  background: var(--accent);
}

.switch.on .knob {
  left: 16px;
}

.about {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  padding-top: 48px;
}

.about-name {
  margin: 8px 0 0;
  font-size: 16px;
  font-weight: 700;
}

.about-slogan {
  margin: 0;
  color: var(--text-2);
  font-size: 12px;
}

.changelog {
  width: 100%;
  max-width: 420px;
  margin-top: 6px;
}

.changelog p {
  margin: 6px 0;
  color: var(--text-2);
  font-size: 11px;
  line-height: 1.6;
  text-align: left;
}

.about-text {
  max-width: 360px;
  margin: 12px 0 0;
  color: var(--text-3);
  font-size: 11.5px;
  line-height: 1.7;
  text-align: center;
}

/* ---- 字体颜色自定义（Q-06）---- */
.font-color-row .color-tools {
  display: flex;
  align-items: center;
  gap: 8px;
}

.color-anchor {
  position: relative;
}

.color-dot {
  width: 22px;
  height: 22px;
  border: 1px solid color-mix(in srgb, var(--line-strong) 70%, transparent);
  border-radius: 7px;
}

.color-dot.empty {
  /* 跟随皮肤时垫一层文字色的斜纹底，示意“没有自定义” */
  background: linear-gradient(135deg, var(--text-2) 45%, var(--surface-raised) 45%);
}

.color-pop {
  position: absolute;
  top: calc(100% + 6px);
  right: 0;
  z-index: 20;
  padding: 8px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface-raised);
  box-shadow: 0 10px 24px var(--shadow);
}

.swatch-grid {
  display: grid;
  grid-template-columns: repeat(4, 22px);
  gap: 6px;
}

.swatch {
  width: 22px;
  height: 22px;
  border: 1px solid color-mix(in srgb, var(--line-strong) 60%, transparent);
  border-radius: 6px;
}

.swatch:hover {
  transform: scale(1.1);
}

.custom-pick {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 8px;
  color: var(--text-2);
  font-size: 11px;
}

.custom-pick input[type='color'] {
  width: 26px;
  height: 20px;
  padding: 0;
  border: 1px solid var(--line);
  border-radius: 5px;
  background: none;
}

.follow {
  color: var(--text-3);
  font-size: 11px;
}

.version-text {
  color: var(--text-2);
  font-size: 12px;
}

/* ---- 数据页（R-09）---- */
.checks {
  display: flex;
  gap: 8px;
}

.check-chip {
  height: 28px;
  padding: 0 12px;
  border: 1px solid var(--line);
  border-radius: 999px;
  color: var(--text-2);
  font-size: 11.5px;
}

.check-chip.on {
  border-color: color-mix(in srgb, var(--accent) 45%, transparent);
  background: var(--tint-11);
  color: var(--accent-strong);
}

.dir-tools {
  display: flex;
  flex: 1;
  align-items: center;
  gap: 8px;
  min-width: 0;
  justify-content: flex-end;
}

.dir-path {
  max-width: 300px;
  overflow: hidden;
  color: var(--text-3);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 快捷键页 */
.hint.block {
  display: block;
  margin: 2px 0 10px;
}

.key-tools {
  display: flex;
  align-items: center;
  gap: 8px;
}

.key-chip {
  min-width: 110px;
  height: 28px;
  padding: 0 12px;
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-2);
  font-size: 11.5px;
}

.key-chip:hover {
  color: var(--text-1);
}

.key-chip.capturing {
  border-color: color-mix(in srgb, var(--accent) 45%, transparent);
  color: var(--accent-strong);
}

/* E-08 提示音 */
.sound-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.sound-preview {
  height: 28px;
  padding: 0 10px;
  border: 0;
  border-radius: calc(6px * var(--scale));
  background: var(--hover);
  color: var(--text-2);
  font-size: 11.5px;
}

.sound-preview:hover {
  background: color-mix(in srgb, var(--accent) 14%, transparent);
  color: var(--accent-strong);
}

/* 飞书分区：授权状态行、小号按钮、带编号的配置说明 */
.feishu-state {
  display: flex;
  align-items: center;
  gap: 8px;
}

.feishu-state span {
  min-width: 90px;
  color: var(--text-2);
  font-size: 12px;
}

.feishu-state span.ok {
  color: var(--ok, #5b8c5a);
}

.pill-btn.small {
  height: 22px;
  padding: 0 8px;
  font-size: 10.5px;
}

.feishu-steps code {
  padding: 0 4px;
  border-radius: 4px;
  background: var(--hover);
  font-size: 10.5px;
}

.row .control.time {
  width: 110px;
}
</style>