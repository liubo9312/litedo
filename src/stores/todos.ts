// 当前视图里的待办列表，以及对待办的各种操作。
// 排序和筛选都在 Rust 端的查询里，所以每次改动后重新取一遍当前视图。

import { defineStore } from 'pinia'
import { computed, nextTick, ref } from 'vue'
import { api } from '../lib/api'
import { todayString } from '../lib/date'
import type { Priority, Step, Todo, TodoInput, TodoPatch, TodoView } from '../types'
import { useUi } from './ui'

export const useTodos = defineStore('todos', () => {
  const view = ref<TodoView>('today')
  const listId = ref<string | null>(null)
  const items = ref<Todo[]>([])
  const loaded = ref(false)
  // 视图切换很快时，只采纳最后一次请求的结果
  let ticket = 0

  async function load() {
    const mine = ++ticket
    const list = view.value === 'list' ? (listId.value ?? undefined) : undefined
    const result = await api.todos.list(view.value, list)
    if (mine === ticket) {
      items.value = result
      loaded.value = true
    }
  }

  async function open(next: TodoView, id?: string | null) {
    view.value = next
    listId.value = id ?? null
    await load()
  }

  // TD-08：列表分成置顶、未完成、已完成三段
  const pinned = computed(() => items.value.filter((todo) => todo.pinned && !todo.done))
  const pending = computed(() => items.value.filter((todo) => !todo.done && !todo.pinned))
  const done = computed(() => items.value.filter((todo) => todo.done))

  /**
   * 在当前视图里新建一条。今天、本周、本月视图里新建的都算今天的；
   * 清单视图里新建的归入这个清单，默认也安排为今天（LS-05）。
   */
  async function add(title: string, extra: Partial<TodoInput> = {}) {
    const input: TodoInput = { title, ...extra }
    if (view.value !== 'unscheduled') input.dueDate ??= todayString()
    if (view.value === 'list') input.listId ??= listId.value
    await api.todos.create(input)
    await load()
  }

  const setDone = (todo: Todo, done: boolean) =>
    api.todos.setDone(todo.id, done, todo.dueDate ?? undefined)
      .then(load)
      .then(() => {
        if (done) void maybeCelebrate(todo)
      })

  /** F-12：今天的待办全部完成时播放动画（每天最多一次），可撤销最后一条 */
  async function maybeCelebrate(todo: Todo) {
    const { useSettings } = await import('./settings')
    const settings = useSettings()
    if ((settings.current?.completionAnim ?? 'cat') === 'off') return
    const today = await api.todos.list('today')
    if (!today.length || !today.every((t) => t.done)) return
    const key = `celebrated-${new Date().toLocaleDateString('sv')}`
    if (sessionStorage.getItem(key)) return
    sessionStorage.setItem(key, '1')
    const { useUi } = await import('./ui')
    useUi().completion = { todoId: todo.id }
  }

const setStepDone = (todoId: string, stepId: string, done: boolean) =>
  api.todos.setStepDone(todoId, stepId, done).then(load)

/** 子任务：改到今天（TD-14 子任务菜单） */
async function setStepToday(rootId: string, stepId: string) {
  const todo = items.value.find((t) => t.id === rootId)
  if (!todo) return
  const edit = (steps: Step[]): Step[] =>
    steps.map((s) => (s.id === stepId ? { ...s, dueDate: todayString() } : { ...s, children: edit(s.children) }))
  await update(todo, { steps: edit(todo.steps) })
}

/** 子任务：改安排日期（H-03，传 null 移到待安排） */
async function setStepDueDate(rootId: string, stepId: string, day: string | null) {
  const todo = items.value.find((t) => t.id === rootId)
  if (!todo) return
  const edit = (steps: Step[]): Step[] =>
    steps.map((s) => (s.id === stepId ? { ...s, dueDate: day ?? undefined } : { ...s, children: edit(s.children) }))
  await update(todo, { steps: edit(todo.steps) })
}

/** 子任务：永久删除（不过回收站，原版行为：无法撤销） */
async function removeStep(rootId: string, stepId: string) {
  const todo = items.value.find((t) => t.id === rootId)
  if (!todo) return
  const cut = (steps: Step[]): Step[] =>
    steps.filter((s) => s.id !== stepId).map((s) => ({ ...s, children: cut(s.children) }))
  await update(todo, { steps: cut(todo.steps) })
}

/** 补记/修改完成时间（H-07），date 为 YYYY-MM-DD；只对已完成的待办有效 */
const setCompletedAt = (todo: Todo, date: string | null) => api.todos.setCompletedAt(todo.id, date).then(load)

/** 创建副本（H-09）：同标题同字段的独立待办，子任务重新编号 */
async function duplicate(todo: Todo) {
  const strip = (steps: Step[]): Step[] =>
    steps.map((s) => ({ ...s, id: '', autoDone: false, children: strip(s.children) }))
  await api.todos.create({
    title: todo.title,
    notes: todo.notes || undefined,
    dueDate: todo.dueDate ?? undefined,
    dueEndDate: todo.dueEndDate ?? undefined,
    startTime: todo.startTime ?? undefined,
    endTime: todo.endTime ?? undefined,
    remindAt: todo.remindAt ?? undefined,
    priority: todo.priority,
    progress: todo.progress,
    listId: todo.listId ?? undefined,
    steps: strip(todo.steps),
    tagIds: todo.tags.map((t) => t.id),
  })
  await load()
}

/** 删除（TD-32）：确认后移到回收站（原版无撤销，恢复走回收站） */
async function remove(todo: Todo) {
  await api.todos.remove(todo.id)
  await load()
  useUi().notify('已移至回收站，需要时可从回收站恢复', undefined, undefined, 'trash')
}

  const update = (todo: Todo, patch: TodoPatch) => api.todos.update(todo.id, patch).then(load)

  const setPinned = (todo: Todo, pinned: boolean) => api.todos.setPinned(todo.id, pinned).then(load)
  const reorder = (ids: string[]) => api.todos.reorder(ids).then(load)

  /** 定位（H-10）：切到这条待办所在的视图，把行滚到中间并闪一下。右键菜单和消息中心都用 */
  async function locate(todo: Todo) {
    if (todo.listId && view.value !== 'list') await open('list', todo.listId)
    else if (view.value === 'trash' || view.value === 'list') await open('today')
    await nextTick()
    const row = document.querySelector(`.row[data-id="${todo.id}"]`)
    if (row) {
      row.scrollIntoView({ block: 'center' })
      row.animate([{ backgroundColor: 'var(--tint-26)' }, { backgroundColor: 'transparent' }], { duration: 900 })
    }
  }

  const setPriority = (todo: Todo, priority: Priority) => update(todo, { priority })

  const restore = (todo: Todo) => api.todos.restore(todo.id).then(load)
  const purge = (todo: Todo) => api.todos.purge(todo.id).then(load)
  const emptyTrash = () => api.todos.emptyTrash().then(load)

  return {
    view,
    listId,
    items,
    loaded,
    pinned,
    pending,
    reorder,
    locate,
    done,
    load,
    open,
    add,
    setDone,
    setStepDone,
    setStepToday,
    setStepDueDate,
    removeStep,
    setCompletedAt,
    duplicate,
    update,
    setPinned,
    setPriority,
    remove,
    restore,
    purge,
    emptyTrash,
  }
})
