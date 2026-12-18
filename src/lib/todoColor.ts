// 日历视图待办取色（月/周视图的色块、圆点共用）。
// 三种模式：list 清单色（默认）/ priority 优先级色 / status 状态色。
// 回退链：清单色 → 优先级色 → 状态色；完成态一律灰，完成语义不被配色模式覆盖。

import { todayString } from './date'
import type { Todo } from '../types'
import { useCollections } from '../stores/collections'

export type TodoColorMode = 'list' | 'priority' | 'status'

/** 优先级色（高红/中橙/低绿），返回 null 表示没设优先级 */
export function priorityColor(priority: number): string | null {
  if (priority === 1) return 'var(--danger)'
  if (priority === 2) return 'var(--warn)'
  if (priority === 3) return 'var(--ok)'
  return null
}

/** 状态色：逾期红 / 时间段蓝 / 今天到期橙 / 普通青绿 */
export function statusColor(todo: Todo): string {
  if (todo.done) return '#a8adb3'
  const today = todayString()
  const start = todo.dueDate
  const end = todo.dueEndDate ?? todo.dueDate
  if (start && (end ?? start) < today) return '#e05a6d'
  if (start && todo.startTime) return '#5a8fd0'
  if (start === today) return '#e8a23c'
  return '#57b39a'
}

/** 按模式算出一条待办的颜色 */
export function todoColor(todo: Todo, mode: TodoColorMode, listColor: string | null): string {
  if (todo.done) return '#a8adb3'
  const byPriority = priorityColor(todo.priority)
  if (mode === 'list') return listColor ?? byPriority ?? statusColor(todo)
  if (mode === 'priority') return byPriority ?? statusColor(todo)
  return statusColor(todo)
}

/** 组件里用的取色函数：从 collections 按 listId 查清单色，模式由调用方传入（日历 store） */
export function useTodoColor(mode: () => TodoColorMode) {
  const collections = useCollections()
  return (todo: Todo): string => {
    const listColor = todo.listId
      ? collections.lists.find((list) => list.id === todo.listId)?.color ?? null
      : null
    return todoColor(todo, mode(), listColor)
  }
}
