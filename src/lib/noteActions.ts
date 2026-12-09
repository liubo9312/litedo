// 便签右键菜单共用动作（复制 / 导出）：三处菜单（页签栏/便签库/分组视图）共用，别各写一份。
import { api, messageOf } from './api'
import { useUi } from '../stores/ui'
import { useNotes } from '../stores/notes'
import type { Note } from '../types'

function stripHtml(html: string): string {
  const div = document.createElement('div')
  div.innerHTML = html
  return (div.innerText || div.textContent || '').trim()
}

function safeName(title: string): string {
  return (title || '无标题').replace(/[\\/:*?"<>|]/g, '_').slice(0, 40)
}

/** 复制便签：整份拷贝（含时间轴记录），标题加"副本"，不上侧边 */
export async function duplicateNote(note: Note): Promise<Note | null> {
  const ui = useUi()
  const notes = useNotes()
  try {
    const created = await api.notes.duplicate(note.id)
    await notes.load()
    ui.notify(`已复制为「${created.title}」`)
    return created
  } catch (error) {
    ui.notify(messageOf(error))
    return null
  }
}

/** 导出便签为 .txt：doc 导纯文本；timeline 按时间顺序列记录（含归档的） */
export async function exportNoteText(note: Note): Promise<void> {
  const ui = useUi()
  try {
    const { save } = await import('@tauri-apps/plugin-dialog')
    const dest = await save({ title: '导出便签', defaultPath: `${safeName(note.title)}.txt` })
    if (!dest) return
    const lines: string[] = [note.title || '无标题', '']
    if (note.kind === 'timeline') {
      const current = await api.notes.records(note.id, false)
      const archived = await api.notes.records(note.id, true)
      const all = [...current, ...archived].sort((a, b) => a.happenedAt.localeCompare(b.happenedAt))
      if (!all.length) {
        lines.push('（还没有记录）')
      } else {
        for (const record of all) {
          lines.push(`[${record.happenedAt.replace('T', ' ')}] ${stripHtml(record.content)}`)
        }
      }
    } else {
      const body = stripHtml(note.content)
      lines.push(body || '（空白便签）')
    }
    await api.files.exportText(dest, lines.join('\n'))
    ui.notify('便签已导出')
  } catch (error) {
    ui.notify(messageOf(error))
  }
}
