// 便签（L/M/N 组）：列表、增删改、自动保存。
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { defineStore } from 'pinia'
import { ref } from 'vue'
import { api } from '../lib/api'
import type { Note, NoteGroup, NoteRecord } from '../types'

export const useNotes = defineStore('notes', () => {
  const notes = ref<Note[]>([])
  /** 便签分组（N 组），含 pinned（是否已生成侧边分组页签） */
  const groups = ref<NoteGroup[]>([])
  let unlisten: UnlistenFn | undefined

  async function loadGroups() {
    groups.value = await api.notes.groupsList()
  }

  /** 分组“生成到侧边”/收起（本次更新） */
  async function pinGroup(id: string, pinned: boolean) {
    await api.notes.groupPin(id, pinned)
    await loadGroups()
  }

  async function load() {
    notes.value = await api.notes.list()
  }

  // 待办变动（含便签的增删改）时自动刷新列表
  async function start() {
    unlisten = await listen('todos-changed', () => void load())
  }

  function stop() {
    unlisten?.()
  }

  /** 当前打开的便签（编辑窗口用） */
  const activeId = ref<string | null>(null)

  async function create(kind: 'doc' | 'timeline', title: string): Promise<Note | null> {
    try {
      const note = await api.notes.create(kind, title)
      await load()
      return note
    } catch {
      return null
    }
  }

  async function save(id: string, patch: { title?: string; content?: string; pinned?: boolean; topmost?: boolean }) {
    await api.notes.update(id, patch)
    const note = notes.value.find((n) => n.id === id)
    if (note) Object.assign(note, patch)
  }

  async function trash(id: string) {
    await api.notes.trash(id)
    await load()
  }

  async function purge(id: string) {
    await api.notes.purge(id)
    await load()
  }

  return { notes, groups, activeId, load, loadGroups, pinGroup, create, save, trash, purge, start, stop }
})

/** 时间轴便签的记录加载（M 组），编辑窗口里直接用 api.notes.records */
export type { Note, NoteRecord } from '../types'
