// 标签和清单：数量少、改动少，整份放在内存里，改完后重新取一遍。

import { defineStore } from 'pinia'
import { ref } from 'vue'
import { api } from '../lib/api'
import type { Tag, TodoList } from '../types'

export const useCollections = defineStore('collections', () => {
  const tags = ref<Tag[]>([])
  const lists = ref<TodoList[]>([])

  async function load() {
    ;[tags.value, lists.value] = await Promise.all([api.tags.list(), api.lists.list()])
  }

  const createList = (name: string, color?: string | null) => api.lists.create(name, color).then(load)
  const updateList = (id: string, patch: { name?: string; color?: string; showInDates?: boolean }) =>
    api.lists.update(id, patch).then(load)
  const setListPinned = (id: string, pinned: boolean) => api.lists.setPinned(id, pinned).then(load)
  const removeList = (id: string) => api.lists.remove(id).then(load)

  return { tags, lists, load, createList, updateList, setListPinned, removeList }
})
