// 设置（皮肤、置顶、自动收起、序号等）。改了立刻存库并生效。

import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { api } from '../lib/api'
import { applySkin, applyTranslucency, findSkin } from '../lib/skins'
import type { FontColors, Settings } from '../types'

/** 十类文字颜色（Q-06）对应的 CSS 变量；便签两类先占位，便签建好后生效 */
const COLOR_VARS: [keyof FontColors, string][] = [
  ['tab', '--fc-tab'],
  ['nav', '--fc-nav'],
  ['todoTitle', '--fc-todo-title'],
  ['todoDetail', '--fc-todo-detail'],
  ['dateRemind', '--fc-date'],
  ['noteTitle', '--fc-note-title'],
  ['noteDetail', '--fc-note-detail'],
  ['doneTodo', '--fc-done'],
  ['uiTitle', '--fc-ui-title'],
  ['hint', '--fc-hint'],
]

/** 本机字体 + 十类颜色落到 CSS 变量，base.css 和各组件按变量取色 */
function applyFonts(next: Settings) {
  const root = document.documentElement
  if (next.fontFamily) {
    // 未安装的字体回退到系统栈（同原版"本机未安装的字体将使用系统备用字体"）
    root.style.setProperty('--app-font', `"${next.fontFamily}", var(--font-ui)`)
  } else {
    root.style.removeProperty('--app-font')
  }
  for (const [key, cssVar] of COLOR_VARS) {
    const color = next.fontColors?.[key]
    if (color) {
      root.style.setProperty(cssVar, color)
    } else {
      root.style.removeProperty(cssVar)
    }
  }
}

export const useSettings = defineStore('settings', () => {
  const current = ref<Settings | null>(null)
  let unlisten: UnlistenFn | undefined

  function apply(next: Settings) {
    current.value = next
    applySkin(next.skin)
    // 界面字号（Q-04）驱动整体缩放；正文字号（Q-03）只放大正文文字（见 base.css 的 --body-scale）
    const ui = next.uiFontSize ?? Math.round(13 * next.fontScale)
    document.documentElement.style.setProperty('--scale', String(ui / 13))
    document.documentElement.style.setProperty('--body-scale', String((next.bodyFontSize ?? 13) / 13))
    // 页签栏宽度（A-20）：像素直设，不随字号缩放
    document.documentElement.style.setProperty('--rail-w', `${next.railWidth ?? 56}px`)
    applyTranslucency(next.opacity, next.calendar?.fontColor, next.fontColor)
    // 页签字号（A-21）：13 号是默认，对应实测的 10.5/11.5 号；调大按比例放大，不叠加界面字号
    document.documentElement.style.setProperty('--tab-scale', String(next.tabSize / 13))
    applyFonts(next)
  }

  async function load() {
    apply(await api.settings.get())
    unlisten?.()
    // 别的窗口（比如日历）改了设置，这里也跟着更新
    unlisten = await listen<Settings>('settings-changed', async () => apply(await api.settings.get()))
  }

  /** 只改提到的项 */
  async function patch(changes: Partial<Record<keyof Settings, unknown>>) {
    apply(await api.settings.patch(changes))
  }

  const skin = computed(() => (current.value ? findSkin(current.value.skin) : findSkin('')))
  const numbering = computed(() => current.value?.numbering ?? true)

  return { current, load, patch, skin, numbering }
})
