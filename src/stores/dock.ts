// 主面板的贴边状态：贴在哪一边、收起后保留页签还是完全隐藏、是不是收起着、展开时有多大。
//
// 贴边方式和原版一样是六种：左、右、顶部 × 保留页签、完全隐藏。
// “保留页签”收起的做法：窗口缩到只剩页签栏那一条，界面仍按展开时的大小排版，面板只是被窗口裁掉。
// 页签栏在面板左边时（贴右边缘），它排在整个界面的最左端，窗口缩窄后露出来的正好是它；
// 页签栏在面板右边时（贴左边缘），要把界面整体左移，它才落在窗口里。
// “完全隐藏”收起的做法：Rust 端把窗口整个藏起来，在屏幕边缘留一条感应条（SentinelApp.vue）。

import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { api } from '../lib/api'
import { useSettings } from './settings'
import type { DockState } from '../types'
import { useUi } from './ui'

/** 页签栏宽度的默认值，和 Rust 端的 RAIL_WIDTH 一致；实际宽度跟设置走（A-20） */
const RAIL_WIDTH_DEFAULT = 56

export type RailPosition = 'left' | 'right' | 'top'

export const useDock = defineStore('dock', () => {
  const state = ref<DockState>({ side: 'right', mode: 'tab', collapsed: false, docked: true, width: 480, height: 680 })
  const pending = ref(false)
  let unlisten: UnlistenFn | undefined
  let hoverLock = 0

  /** 展开的窗口是不是贴住了所选的屏幕边缘。原版要先把面板贴到边缘，离开后才会收起。 */
  const docked = computed(() => state.value.docked)
  const collapsed = computed(() => state.value.collapsed)

  /**
   * 页签栏在面板的哪一侧，跟着贴边方式走（同原版）：
   * 贴右边缘时在面板左边，贴左边缘时在面板右边，贴顶边缘时横着排在面板上方。
   */
  const railPosition = computed<RailPosition>(() => {
    if (state.value.side === 'right') return 'left'
    if (state.value.side === 'left') return 'right'
    return 'top'
  })

  function apply(next: DockState) {
    state.value = next
    pending.value = false
  }

  async function load() {
    apply(await api.dock.state())
    unlisten?.()
    unlisten = await listen<DockState>('dock-changed', (event) => apply(event.payload))
  }

  /** 贴顶边缘时页签栏横着的宽度：收起后窗口就这么宽。要在窗口缩小之前量。 */
  function topStripWidth(): number | undefined {
    if (state.value.side !== 'top') return undefined
    const rail = document.querySelector<HTMLElement>('.rail')
    return rail ? Math.ceil(rail.getBoundingClientRect().width) : undefined
  }

  async function collapse() {
    if (collapsed.value) return
    pending.value = true
    state.value = { ...state.value, collapsed: true }
    try {
      apply(await api.dock.collapse(topStripWidth()))
      // 刚收起的这一小段时间里不响应“移入就展开”：这时鼠标可能还没真正离开
      hoverLock = Date.now() + 650
    } catch (error) {
      state.value = { ...state.value, collapsed: false }
      pending.value = false
      useUi().notify(`收起失败：${error instanceof Error ? error.message : String(error)}`)
    }
  }

  async function expand() {
    if (!collapsed.value || pending.value) return
    // 刚收起的短锁内不响应任何展开（贴边收起时鼠标多半就在条上，误点/误手势会立马把面板顶开）
    if (Date.now() < hoverLock) return
    pending.value = true
    try {
      apply(await api.dock.expand())
    } catch (error) {
      pending.value = false
      useUi().notify(`展开失败：${error instanceof Error ? error.message : String(error)}`)
    }
  }

  /** 收起状态下鼠标一移进来就展开。窗口只剩页签栏，所以窗口里的任何移动都算。 */
  function expandOnHover() {
    if (!collapsed.value || pending.value) return
    // 刚收起的这一小段时间里不响应：这时鼠标可能还没真正离开
    if (Date.now() < hoverLock) return
    expand()
  }

  /** “保留页签”收起时界面仍按展开的大小排版。
   * 贴左边缘时页签栏在内容的右端，要整体左移才会露出来；贴右、贴顶时它本来就在窗口露出的那一块里。 */
  const shellStyle = computed(() => {
    const { side, mode, collapsed: isCollapsed, width, height } = state.value
    if (!isCollapsed || mode !== 'tab') return {}
    return {
      width: `${width}px`,
      height: `${height}px`,
      marginLeft: side === 'left' ? `${(useSettings().current?.railWidth ?? RAIL_WIDTH_DEFAULT) - width}px` : '0',
    }
  })

  return { state, docked, collapsed, railPosition, shellStyle, load, collapse, expand, expandOnHover }
})
