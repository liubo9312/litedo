// 界面上的临时状态：提示条、右键菜单、确认询问，以及统一的失败处理。

import { defineStore } from 'pinia'
import { ref } from 'vue'
import { messageOf } from '../lib/api'
import type { IconName } from '../lib/icons'
import type { Todo } from '../types'

export interface Toast {
  id: number
  text: string
  actionLabel?: string
  action?: () => Promise<unknown>
  /** 提示条左侧的图标，缺省是铃铛 */
  icon?: IconName
}

/** 确认询问（K-07 删除清单、K-01 未保存离开）。点按钮后经 resolve 把结果带回去 */
export interface ConfirmState {
  title: string
  text: string
  confirmLabel?: string
  cancelLabel?: string
  danger?: boolean
  resolve: (ok: boolean) => void
}

export const useUi = defineStore('ui', () => {
  const toast = ref<Toast | null>(null)
  const menu = ref<{ x: number; y: number; todo: Todo; /** 这行是某个父待办的子任务时，记录父待办 id */ rootId?: string } | null>(null)
  const confirm = ref<ConfirmState | null>(null)
  /** 编辑待办弹窗（G-01）：右键“编辑详情”、双击标题、四象限 ＋ 都打开它。
   *  parentId：编辑的是子任务（存在父待办的 steps_json 里）时传父待办 id。 */
  const editor = ref<{ todo: Todo; parentId?: string } | null>(null)
  /** 便签编辑窗口（L 组）：当前打开的便签 id */
  const noteId = ref<string | null>(null)
  /** 便签库视图（N 组）：面板内视图，点页签栏的「便签库」进入 */
  const library = ref(false)
  /** 便签分组视图（本次更新）：点侧边的分组页签进入，显示该分组的便签 */
  const groupId = ref<string | null>(null)
  /** 完成动画（F-12）：今天的待办全部完成时展示，记录可撤销的那条 */
  const completion = ref<{ todoId: string } | null>(null)
  /** 待处理提醒数（页签消息角标，R-03） */
  const badge = ref(0)
  let seq = 0
  let timer: number | undefined

  /** 在底部弹一句提示；带撤销按钮时停留得久一些 */
  function notify(text: string, actionLabel?: string, action?: () => Promise<unknown>, icon?: IconName) {
    const id = ++seq
    toast.value = { id, text, actionLabel, action, icon }
    window.clearTimeout(timer)
    timer = window.setTimeout(() => {
      if (toast.value?.id === id) toast.value = null
    }, action ? 6000 : 3200)
  }

  function openMenu(event: MouseEvent, todo: Todo, rootId?: string) {
    menu.value = { x: event.clientX, y: event.clientY, todo, rootId }
  }

  function closeMenu() {
    menu.value = null
  }

  /** 弹一个确认框，等用户点确定或取消 */
  function ask(options: { title: string; text: string; confirmLabel?: string; cancelLabel?: string; danger?: boolean }): Promise<boolean> {
    return new Promise((resolve) => {
      confirm.value = { ...options, resolve }
    })
  }

  function openEditor(todo: Todo, parentId?: string) {
    editor.value = { todo, parentId }
  }

  function closeEditor() {
    editor.value = null
  }

  function answerConfirm(ok: boolean) {
    confirm.value?.resolve(ok)
    confirm.value = null
  }

  /** 执行一个操作；失败时把原因显示出来，返回是否成功 */
  async function perform(run: () => Promise<unknown>): Promise<boolean> {
    try {
      await run()
      return true
    } catch (error) {
      notify(messageOf(error))
      return false
    }
  }

  return { toast, menu, confirm, editor, noteId, library, groupId, completion, badge, notify, openMenu, closeMenu, openEditor, closeEditor, ask, answerConfirm, perform }
})
