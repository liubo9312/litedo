<script setup lang="ts">
// 顶栏（B-01）：左边是头像和日期，右边依次是自动收起、图钉、铃铛、衣服、…、×。
// 头像点开是应用菜单（B-02），… 点开是更多菜单（B-07）。
// 尺寸取自原版：标题栏高 52，头像 32，按钮 26×26 圆角 8，日期 10.5 号。

import { computed, ref, watch } from 'vue'
import { api } from '../lib/api'
import { applyTranslucency, SKINS, type Skin } from '../lib/skins'
import { useDock } from '../stores/dock'
import { useSettings } from '../stores/settings'
import { useTodos } from '../stores/todos'
import { useUi } from '../stores/ui'
import BellPanel from './BellPanel.vue'
import CatFace from './CatFace.vue'
import ColorPicker from './ColorPicker.vue'
import Icon from './Icon.vue'
import Popover from './Popover.vue'
import WeeklySummary from './WeeklySummary.vue'
import TemplateManager from './TemplateManager.vue'

defineProps<{ date: string }>()

type Panel = 'app' | 'skin' | 'more' | 'bell'

const settings = useSettings()
const todos = useTodos()
const ui = useUi()
const dock = useDock()

const panel = ref<Panel | null>(null)
const weeklyOpen = ref(false)
const templateOpen = ref(false)
const anchor = ref<DOMRect | null>(null)

function toggle(next: Panel, event: MouseEvent) {
  if (panel.value === next) {
    panel.value = null
    return
  }
  const rect = () => (event.currentTarget as HTMLElement).getBoundingClientRect()
  if (next === 'app') {
    // 头像菜单固定在面板左上：左 8、上 45（样式对照 · 头像菜单）
    const panelRect = document.querySelector('.panel')?.getBoundingClientRect()
    const left = (panelRect?.left ?? 0) + 8
    anchor.value = new DOMRect(left, 39, 260, 0) // Popover 在 bottom + 6 处展开 → 45
  } else if (next === 'more') {
    // …菜单固定在右上：右 6、上 43，不跟着按钮走
    anchor.value = new DOMRect(window.innerWidth - 6 - 196, 37, 196, 0) // Popover 在 bottom + 6 处展开 → 43
  } else {
    anchor.value = rect()
  }
  panel.value = next
}

function close() {
  panel.value = null
}

const pinned = computed(() => settings.current?.alwaysOnTop ?? false)
const autoCollapse = computed(() => settings.current?.autoCollapse ?? false)

function flip(key: 'alwaysOnTop' | 'autoCollapse') {
  const current = settings.current
  if (!current) return
  const next = !current[key]
  ui.perform(() => settings.patch({ [key]: next }))
  // 原版要先把面板贴到屏幕边缘，离开后才会收起。没贴边就开了开关，提醒一下。
  if (key === 'autoCollapse' && next && !dock.docked) {
    ui.notify('面板还没贴边：按住顶部的空白处把它拖到屏幕边缘，离开后才会收起')
  }
}

function pickSkin(id: string) {
  ui.perform(() => settings.patch({ skin: id }))
}

/** 透明度：拖动时只预览，松手或点预设才落库（Q-02）。预设和原版一样是六档。 */
const PRESETS = [10, 30, 50, 65, 80, 100]
const opacity = ref(Math.round((settings.current?.opacity ?? 1) * 100))

watch(
  () => panel.value,
  (value) => {
    if (value === 'skin') opacity.value = Math.round((settings.current?.opacity ?? 1) * 100)
  },
)

function previewOpacity() {
  applyTranslucency(opacity.value / 100, settings.current?.calendar?.fontColor, settings.current?.fontColor)
}

async function commitOpacity() {
  await ui.perform(() => settings.patch({ opacity: opacity.value / 100 }))
}

async function setOpacity(percent: number) {
  opacity.value = percent
  applyTranslucency(percent / 100, settings.current?.calendar?.fontColor, settings.current?.fontColor)
  await ui.perform(() => settings.patch({ opacity: percent / 100 }))
}

// ---- 面板文字颜色（低透明度可读性，和日历的取色器同一套）----
const colorOpen = ref(false)
const previewColor = ref<string | null>(null)
const shownColor = computed(() => previewColor.value ?? settings.current?.fontColor ?? null)

function commitFontColor(hex: string | null) {
  previewColor.value = null
  ui.perform(() => settings.patch({ fontColor: hex }))
}

/** 皮肤卡片的小预览：面板底色 + 顶栏底色条 + 主色圆点 */
function previewStyle(skin: Skin) {
  const c = skin.colors
  return { background: c['--panel'] }
}

function previewBar(skin: Skin) {
  return { background: skin.colors['--subtle'] }
}

function previewDot(skin: Skin) {
  return { background: skin.colors['--accent'] }
}
</script>

<template>
  <header class="topbar" data-tauri-drag-region>
    <button class="avatar" title="LiteDo" @click="toggle('app', $event)"><CatFace :size="32" /></button>
    <span class="date" data-tauri-drag-region>{{ date }}</span>

    <div class="tools">
      <button
        class="tool mute"
        :class="{ on: autoCollapse }"
        :title="autoCollapse ? '关闭自动收起' : '开启自动收起：贴住边缘或鼠标离开后收起'"
        @click="flip('autoCollapse')"
      >
        <Icon name="collapse-right" />
      </button>
      <button
        class="tool pin"
        :class="{ on: pinned }"
        :title="pinned ? '取消置顶' : '置顶：面板显示在其他窗口上方'"
        @click="flip('alwaysOnTop')"
      >
        <Icon name="pin" />
      </button>
      <button class="tool bell" title="提醒与消息" @click="toggle('bell', $event)">
        <Icon name="bell" />
        <span v-if="ui.badge > 0" class="bell-badge">{{ ui.badge > 99 ? '99+' : ui.badge }}</span>
      </button>
      <button class="tool" title="外观：换皮肤、调透明度" @click="toggle('skin', $event)"><Icon name="hanger" /></button>
      <button class="tool" title="更多" @click="toggle('more', $event)"><Icon name="more" /></button>
      <button class="tool close" title="隐藏到托盘" @click="ui.perform(() => api.window.hide())"><Icon name="close" /></button>
    </div>

    <WeeklySummary v-if="weeklyOpen" @close="weeklyOpen = false" />
    <TemplateManager v-if="templateOpen" @close="templateOpen = false" />
    <Popover v-if="panel === 'app' && anchor" :anchor="anchor" align="left" :width="260" @close="close">
      <button class="menu-item" @click="ui.perform(() => api.settingsWindow.toggle()); close()"><Icon name="settings" />设置</button>
      <button class="menu-item" disabled title="后续版本提供"><Icon name="user" />个人资料</button>
      <div class="menu-sep" />
      <button class="menu-item" @click="api.app.quit()"><Icon name="power" />关闭应用</button>
    </Popover>

    <Popover v-if="panel === 'skin' && anchor" :anchor="anchor" :width="264" @close="close">
      <div class="label">皮肤</div>
      <div class="skins">
        <button
          v-for="skin in SKINS"
          :key="skin.id"
          class="skin"
          :class="{ active: skin.id === settings.current?.skin }"
          :data-id="skin.id"
          :title="skin.description"
          @click="pickSkin(skin.id)"
        >
          <span class="preview" :style="previewStyle(skin)">
            <span class="pv-bar" :style="previewBar(skin)" />
            <span class="pv-dot" :style="previewDot(skin)" />
          </span>
          <span class="copy">
            <strong>{{ skin.name }}</strong>
            <small>{{ skin.description }}</small>
          </span>
          <span class="check"><Icon v-if="skin.id === settings.current?.skin" name="check" :size="14" /></span>
        </button>
      </div>
      <div class="label">面板透明度</div>
      <div class="opacity">
        <input v-model.number="opacity" type="range" min="10" max="100" step="1" @input="previewOpacity" @change="commitOpacity" />
        <span class="value">{{ opacity }}%</span>
      </div>
      <div class="presets">
        <button v-for="p in PRESETS" :key="p" :class="{ active: opacity === p }" @click="setOpacity(p)">{{ p }}%</button>
      </div>
      <div class="label">文字颜色</div>
      <div class="font-row">
        <button
          class="font-chip"
          :class="{ on: !shownColor }"
          :style="shownColor ? { background: shownColor } : undefined"
          title="面板文字颜色：默认按透明度切换深浅"
          @click="colorOpen = !colorOpen"
        >
          A
        </button>
        <span class="font-value">{{ shownColor ?? '跟随深浅切换' }}</span>
      </div>
      <ColorPicker v-if="colorOpen" :color="settings.current?.fontColor ?? null" adaptive-label="跟随深浅切换" @preview="previewColor = $event" @commit="commitFontColor" />
    </Popover>

    <Popover v-if="panel === 'more' && anchor" :anchor="anchor" :width="196" @close="close">
      <p class="menu-group">快速操作</p>
      <button class="menu-item" @click="ui.perform(() => api.searchExport.open()); close()"><Icon name="search" />检索和导出</button>
      <button class="menu-item" @click="weeklyOpen = true; close()"><Icon name="book" />本周归纳</button>
      <button class="menu-item" @click="ui.perform(() => api.dailyLog.toggle()); close()"><Icon name="edit" />每日日志</button>
      <button class="menu-item" @click="ui.perform(() => api.calendar.toggle()); close()"><Icon name="calendar" />日历视图</button>
      <button class="menu-item" disabled title="便签就绪后提供"><Icon name="lock" />锁定已解锁便签</button>
      <p class="menu-group">整理与管理</p>
      <button class="menu-item" @click="close(); templateOpen = true">待办模板</button>
      <button class="menu-item" @click="ui.perform(() => api.tagsWindow.toggle()); close()"><Icon name="hanger" />标签管理</button>
      <button class="menu-item" disabled title="后续版本提供"><Icon name="archive" />归档库</button>
      <button class="menu-item" @click="todos.open('trash'); close()"><Icon name="trash" />回收站</button>
      <button class="menu-item" @click="ui.perform(() => api.settingsWindow.toggle()); close()"><Icon name="settings" />设置</button>
      <div class="menu-sep" />
      <button class="menu-item" disabled title="后续版本提供"><Icon name="book" />使用说明</button>
    </Popover>

    <Popover v-if="panel === 'bell' && anchor" :anchor="anchor" :width="252" @close="close">
      <BellPanel @close="close" />
    </Popover>
  </header>
</template>

<style scoped>
.topbar {
  position: relative;
  display: flex;
  flex: none;
  align-items: center;
  gap: 4px;
  height: var(--topbar-h);
  padding: 0 calc(8px * var(--scale)) 0 calc(12px * var(--scale));
  background: var(--surface-title);
  border-bottom: 1px solid color-mix(in srgb, var(--line) 72%, transparent);
}

.avatar {
  display: block;
  flex: none;
  border-radius: 50%;
}

.date {
  flex: 1;
  min-width: 0;
  color: var(--fc-ui-title);
  font-size: var(--fs-meta);
  font-weight: 550;
  letter-spacing: 0.01em;
  line-height: 1;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.tools {
  display: flex;
  flex: none;
  align-items: center;
  gap: 4px;
}

.tool.bell {
  position: relative;
}

/* 铃铛未读角标（本次更新）：红底白字小圆点，显示到点未处理的提醒数 */
.bell-badge {
  position: absolute;
  top: -2px;
  right: -3px;
  min-width: 14px;
  height: 14px;
  padding: 0 3px;
  border-radius: 999px;
  background: var(--remind, #e05a5a);
  color: #ffffff;
  font-size: 9px;
  font-weight: 650;
  line-height: 14px;
  text-align: center;
}

.tool {
  display: grid;
  place-items: center;
  width: 26px;
  height: 26px;
  border-radius: calc(8px * var(--scale));
  color: var(--text-1);
  transition: background-color 0.12s ease, color 0.12s ease;
}

.tool:hover {
  background: var(--hover-strong);
}

.tool.on {
  background: var(--tint-11);
  color: var(--accent-strong);
}

/* 自动收起按钮平时是最淡的一级文字色（同原版） */
.tool.mute {
  color: var(--text-3);
}

.tool.mute:hover {
  color: var(--text-2);
}

/* 图钉：没置顶时斜着放、淡一点（同原版） */
.tool.pin:not(.on) :deep(svg) {
  opacity: 0.72;
  transform: rotate(-35deg);
}

/* ×：悬浮变红（同原版） */
.tool.close:hover {
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 12%, transparent);
}

.label {
  padding: 2px 8px 6px;
  font-size: calc(12px * var(--scale));
  font-weight: 600;
  color: var(--text-2);
}

.skins {
  display: grid;
  grid-template-columns: 1fr;
  gap: 2px;
  max-height: calc(330px * var(--scale));
  overflow-y: auto;
}

/* 皮肤卡片（同原版的排布）：68 的预览、名称和说明、对号 */
.skin {
  display: grid;
  grid-template-columns: calc(68px * var(--scale)) minmax(0, 1fr) calc(18px * var(--scale));
  align-items: center;
  gap: calc(10px * var(--scale));
  min-width: 0;
  padding: calc(10px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(11px * var(--scale));
  background: var(--surface-raised);
  text-align: left;
}

.skin:hover {
  border-color: var(--line-strong);
}

.skin.active {
  border-color: var(--accent);
  box-shadow: 0 0 0 calc(2px * var(--scale)) color-mix(in srgb, var(--accent) 12%, transparent);
}

.preview {
  position: relative;
  display: block;
  height: calc(36px * var(--scale));
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
}

.pv-bar {
  position: absolute;
  inset: 0 0 auto;
  height: calc(10px * var(--scale));
}

.pv-dot {
  position: absolute;
  bottom: calc(4px * var(--scale));
  left: calc(5px * var(--scale));
  width: calc(8px * var(--scale));
  height: calc(8px * var(--scale));
  border-radius: 50%;
}

.copy {
  display: flex;
  flex-direction: column;
  gap: calc(4px * var(--scale));
  min-width: 0;
}

.copy strong {
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
  font-weight: 600;
}

.copy small {
  overflow: hidden;
  color: var(--text-3);
  font-size: calc(10px * var(--scale));
  white-space: nowrap;
  text-overflow: ellipsis;
}

.check {
  display: grid;
  place-items: center;
  color: var(--accent-strong);
}

.opacity {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 2px 8px 0;
}

.opacity input {
  flex: 1;
  margin: 0;
  accent-color: var(--accent);
  cursor: pointer;
}

.opacity .value {
  min-width: 34px;
  color: var(--text-1);
  font-size: calc(10.5px * var(--scale));
  font-variant-numeric: tabular-nums;
  text-align: right;
}

.presets {
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 6px 6px 2px;
}

.presets button {
  flex: 1;
  height: 24px;
  border-radius: calc(6px * var(--scale));
  color: var(--text-2);
  font-size: calc(10.5px * var(--scale));
}

.presets button:hover {
  background: var(--hover);
}

.presets button.active {
  background: var(--tint-16);
  color: var(--accent-strong);
  font-weight: 600;
}

/* 面板文字颜色（和日历的取色器同一套） */
.font-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 6px 8px;
}

.font-chip {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  border: 1px solid color-mix(in srgb, var(--line-strong) 70%, transparent);
  border-radius: 7px;
  color: var(--text-1);
  font-weight: 700;
}

.font-chip.on {
  border-style: dashed;
}

.font-value {
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
}





.dock-list button {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 25px;
  padding: 0 10px 0 4px;
  border-radius: calc(7px * var(--scale));
  color: var(--text-1);
  font-size: var(--fs-meta);
  white-space: nowrap;
  text-align: left;
}

.dock-list button:hover {
  background: var(--hover);
}

.dock-list button.active {
  background: var(--tint-16);
  color: var(--accent-strong);
  font-weight: 600;
}






.menu-group {
  margin: 4px 4px 2px;
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
}

.menu-group + .menu-sep,
.menu-sep + .menu-group {
  margin-top: 4px;
}
</style>
