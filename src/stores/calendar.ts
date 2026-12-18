// 日历视图的状态：显示哪个期间、月视图还是周视图、取到的待办（清单 04 的 CL）。

import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { api } from '../lib/api'
import { addDays, addMonths, daySpan, daysInMonth, monthStart, startOfWeek, todayString } from '../lib/date'
import type { CalendarCounts, Todo } from '../types'
import type { TodoColorMode } from '../lib/todoColor'

export type CalendarMode = 'month' | 'week'

import { useSettings } from './settings'

export const useCalendar = defineStore('calendar', () => {
  const settings = useSettings()
  const mode = ref<CalendarMode>('month')
  /** 当前期间里的某一天，翻页以它为基准 */
  const anchor = ref(todayString())
  /** 点某一天筛选当天；再点同一天取消（CL-03） */
  const selected = ref<string | null>(null)
  const items = ref<Todo[]>([])
  const counts = ref<CalendarCounts>({ unscheduled: 0, overdue: 0 })
  /** 日历里当天待办的排序方式（本次更新）：日历设置里独立选，和主列表、四象限互不影响 */
  const sortMode = ref<'manual' | 'deadline' | 'time' | 'priority' | 'added'>('manual')
  /** 月视图显示模式（本次更新）：default 常规 / compact 紧凑（原版风格，色块铺满格子） */
  const displayMode = ref<'default' | 'compact'>('default')
  /** 待办配色模式（本次更新）：list 清单色（默认）/ priority 优先级色 / status 状态色 */
  const colorMode = ref<TodoColorMode>('list')
  let ticket = 0
  let unlisten: UnlistenFn | undefined

  /** 一周从周日开始吗（R-05，跟着设置走） */
  const sunStart = computed(() => settings.current?.weekStart === 'sun')

  /** 现在显示的日期范围，含首尾 */
  const range = computed<[string, string]>(() => {
    if (mode.value === 'week') {
      const start = startOfWeek(anchor.value, sunStart.value)
      return [start, addDays(start, 6)]
    }
    const first = monthStart(anchor.value)
    const start = startOfWeek(first, sunStart.value)
    const cells = daySpan(start, first) - 1 + daysInMonth(first)
    return [start, addDays(start, Math.ceil(cells / 7) * 7 - 1)]
  })

  const days = computed(() => {
    const [start, end] = range.value
    return Array.from({ length: daySpan(start, end) }, (_, index) => addDays(start, index))
  })

  /**
   * 每一天该显示的待办。没完成的安排在从开始日期到结束日期的每一天里；已完成的显示在实际完成那天。
   * 没有安排日期的待办不进格子（CL-08）。
   */
  const byDay = computed(() => {
    const map = new Map<string, Todo[]>()
    const put = (day: string, todo: Todo) => {
      const list = map.get(day)
      if (list) list.push(todo)
      else map.set(day, [todo])
    }
    for (const todo of items.value) {
      if (todo.done) {
        const day = todo.completedAt?.slice(0, 10)
        if (day) put(day, todo)
        continue
      }
      if (!todo.dueDate) {
        // 子任务独立日期（本次更新）：待办自身没有日期时，子任务的日期也能让它进格子
        for (const step of todo.steps) {
          if (!step.dueDate) continue
          if (step.dueDate < range.value[0] || step.dueDate > range.value[1]) continue
          const list = map.get(step.dueDate)
          if (list?.some((t) => t.id === todo.id)) continue
          put(step.dueDate, todo)
        }
        continue
      }
      let end = todo.dueEndDate ?? todo.dueDate
      if (end < todo.dueDate) end = todo.dueDate
      for (let day = todo.dueDate; day <= end && day <= range.value[1]; day = addDays(day, 1)) {
        if (day >= range.value[0]) put(day, todo)
      }
    }
    for (const list of map.values()) {
      list.sort((a, b) => {
        if (a.pinned !== b.pinned) return a.pinned ? -1 : 1
        const manual = () => b.sortOrder - a.sortOrder
        switch (sortMode.value) {
          case 'deadline': {
            // 按截止时间（本次更新）：时间段按结束时间算，只有开始时间的按开始时间；定时的在前、全天在后
            const key = (t: Todo) => t.endTime || t.startTime || ''
            const timed = (t: Todo) => (key(t) ? 0 : 1)
            if (timed(a) !== timed(b)) return timed(a) - timed(b)
            if (key(a) !== key(b)) return key(a) < key(b) ? -1 : 1
            return manual()
          }
          case 'time':
            if ((a.startTime ?? '') !== (b.startTime ?? '')) return (a.startTime ?? '') < (b.startTime ?? '') ? -1 : 1
            return manual()
          case 'priority': {
            const rank = (t: Todo) => (t.priority === 1 ? 0 : t.priority === 2 ? 1 : t.priority === 3 ? 2 : 3)
            if (rank(a) !== rank(b)) return rank(a) - rank(b)
            return manual()
          }
          case 'added':
            return a.createdAt < b.createdAt ? -1 : a.createdAt > b.createdAt ? 1 : 0
          default:
            if ((a.startTime ?? '') !== (b.startTime ?? '')) return (a.startTime ?? '') < (b.startTime ?? '') ? -1 : 1
            return manual()
        }
      })
    }
    return map
  })

  function tasksOf(day: string): Todo[] {
    return (byDay.value.get(day) ?? []).filter(matchesFilter)
  }

  /** 同日拖拽排序（本次更新）：拖到同一天的另一条待办上，在该天内部调整先后 */
  async function reorderWithinDay(day: string, dragId: string, targetId: string) {
    const ids = tasksOf(day).filter((t) => !t.done).map((t) => t.id)
    const from = ids.indexOf(dragId)
    const to = ids.indexOf(targetId)
    if (from < 0 || to < 0 || from === to) return
    ids.splice(to, 0, ...ids.splice(from, 1))
    await api.todos.reorder(ids)
  }

  // ---- 筛选栏（和"显示日"是两个功能）：搜索 + 清单/状态/优先级/标签，全空 = 不筛 ----
  const filter = ref({
    search: '',
    listId: '',
    /** ''=全部，undone/done */
    status: '' as '' | 'undone' | 'done',
    /** null=全部，0=无优先级，1-3=高中低 */
    priority: null as number | null,
    tagId: '',
  })

  const filterActive = computed(() => {
    const f = filter.value
    return f.search !== '' || f.listId !== '' || f.status !== '' || f.priority !== null || f.tagId !== ''
  })

  function setFilter(patch: Partial<{ search: string; listId: string; status: '' | 'undone' | 'done'; priority: number | null; tagId: string }>) {
    filter.value = { ...filter.value, ...patch }
  }

  function resetFilter() {
    filter.value = { search: '', listId: '', status: '', priority: null, tagId: '' }
  }

  function matchesFilter(todo: Todo): boolean {
    const f = filter.value
    if (f.search) {
      const q = f.search.trim()
      const inSelf = todo.title.includes(q) || (todo.detail ?? '').includes(q) || todo.tags.some((tag) => tag.name.includes(q))
      const inSteps = todo.steps.some((step) => step.title.includes(q))
      if (!inSelf && !inSteps) return false
    }
    if (f.listId && todo.listId !== f.listId) return false
    if (f.status === 'undone' && todo.done) return false
    if (f.status === 'done' && !todo.done) return false
    if (f.priority !== null && todo.priority !== f.priority) return false
    if (f.tagId && !todo.tags.some((tag) => tag.id === f.tagId)) return false
    return true
  }

  async function load() {
    const [start, end] = range.value
    const mine = ++ticket
    const [list, nextCounts] = await Promise.all([api.todos.range(start, end), api.calendar.counts()])
    if (mine !== ticket) return
    items.value = list
    counts.value = nextCounts
  }

  /** 上一期间、下一期间 */
  function shift(direction: 1 | -1) {
    anchor.value = mode.value === 'week' ? addDays(anchor.value, 7 * direction) : addMonths(anchor.value, direction)
    selected.value = null
    return load()
  }

  /** 回到今天，并选中今天（CL-03） */
  function goToday() {
    anchor.value = todayString()
    selected.value = anchor.value
    return load()
  }

  function setMode(next: CalendarMode) {
    mode.value = next
    selected.value = null
    return load()
  }

  function toggleSelected(day: string) {
    selected.value = selected.value === day ? null : day
  }

  /** 点圆圈完成或取消完成（CL-04）。改完后 Rust 端会广播，各窗口自己重新取数 */
  async function toggleDone(todo: Todo) {
    await api.todos.setDone(todo.id, !todo.done, todo.dueDate ?? undefined)
  }

  async function start() {
    await load()
    unlisten?.()
    unlisten = await listen('todos-changed', () => load())
  }

  function stop() {
    unlisten?.()
  }

  return { mode, anchor, selected, counts, range, days, items, sortMode, displayMode, colorMode, load, tasksOf, reorderWithinDay, shift, goToday, setMode, toggleSelected, toggleDone, start, stop, filter, filterActive, setFilter, resetFilter }
})
