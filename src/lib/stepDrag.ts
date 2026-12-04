import { ref } from 'vue'

// 子任务拖拽排序（本次更新）的状态：
// dragId = 正在拖的子任务 id；parentId = 它的直接父（同父的兄弟之间才允许排序）；
// overId = 当前悬停的落点兄弟 id（显示落位线）。
export const stepDragId = ref<string | null>(null)
export const stepDragParentId = ref<string | null>(null)
export const stepOverId = ref<string | null>(null)

export function stepDragStart(id: string, parentId: string | null) {
  stepDragId.value = id
  stepDragParentId.value = parentId
  stepOverId.value = null
}

export function stepDragStop() {
  stepDragId.value = null
  stepDragParentId.value = null
  stepOverId.value = null
}
