// 正在拖动的日历待办（本次更新）：dragover 阶段出于安全限制读不到 dataTransfer
// （恒为空串，只有 drop 能读），所以拖动身份用模块变量传递。
// 变量没清掉也没关系：里面是过期的 id/day，用于排序时 indexOf 不到就直接跳过。
export interface ChipDrag {
  id: string
  day: string
}

let dragging: ChipDrag | null = null

export function setDraggingChip(v: ChipDrag | null) {
  dragging = v
}

export function draggingChip(): ChipDrag | null {
  return dragging
}
