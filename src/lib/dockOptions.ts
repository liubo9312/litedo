// 贴边方式的六种选项（A-04）。说明文字取自原版设置页。
// 头像菜单和设置窗口都用这一份。

import type { DockMode, DockSide } from '../types'

export interface DockOption {
  side: DockSide
  mode: DockMode
  label: string
  hint: string
}

export const DOCK_OPTIONS: ReadonlyArray<DockOption> = [
  { side: 'right', mode: 'tab', label: '右侧保留页签', hint: '贴在屏幕右侧；收起后保留左侧页签，点击页签展开' },
  { side: 'right', mode: 'hidden', label: '右侧完全隐藏', hint: '贴在屏幕右侧；收起后隐藏整个面板，鼠标移到右边缘唤出' },
  { side: 'left', mode: 'tab', label: '左侧保留页签', hint: '贴在屏幕左侧；收起后保留右侧页签，点击页签展开' },
  { side: 'left', mode: 'hidden', label: '左侧完全隐藏', hint: '贴在屏幕左侧；收起后隐藏整个面板，鼠标移到左边缘唤出' },
  { side: 'top', mode: 'hidden', label: '顶部完全隐藏', hint: '贴在屏幕顶部；收起后隐藏整个面板，鼠标移到顶部对应位置唤出' },
  { side: 'top', mode: 'tab', label: '顶部保留页签', hint: '贴在屏幕顶部；页签横向排列，点击后面板向下展开' },
]
