// 调用 Rust 端命令的统一出口。命令名和参数名与 src-tauri/src/commands.rs 一一对应。

/** 检索结果行（V-01）：前端勾选后原样传回导出 */
export interface SearchRow {
  id: string
  title: string
  listName: string | null
  dueDate: string | null
  startTime: string | null
  priority: number
  done: boolean
  completedAt: string | null
  notes: string
  repeatRule: string | null
  tags: string[]
  stepTitles: string[]
}

import { invoke } from '@tauri-apps/api/core'
import type {
  CalendarCounts,
  RemindItem,
  TodoTemplate,
  Note,
  NoteGroup,
  NoteRecord,
  RecordLink,
  RecordLinkInput,
  TimelineArchiveRule,
  Settings,
  Tag,
  Todo,
  TodoInput,
  TodoList,
  TodoPatch,
  TodoView,
  DockState,
  DailyLogCollected,
  DailyLogRecord,
  FeishuStatus,
} from '../types'

/** 命令失败时 reject 出来的是一句中文说明（见 Rust 端的 AppError） */
export function messageOf(error: unknown): string {
  return typeof error === 'string' ? error : error instanceof Error ? error.message : String(error)
}

function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  return invoke<T>(command, args)
}

export const api = {
  todos: {
    list: (view: TodoView, arg?: string) => call<Todo[]>('todos_list', { view, arg }),
    /** 某个日期范围内的待办，日历视图用 */
    range: (start: string, end: string) => call<Todo[]>('todos_range', { start, end }),
    trash: () => call<Todo[]>('todo_trash'),
    create: (input: TodoInput) => call<Todo>('todo_create', { input }),
    update: (id: string, patch: TodoPatch) => call<Todo>('todo_update', { id, patch }),
    /** 完成待办；重复待办（E-05）带出现日期 day，完成记在那一天 */
    setDone: (id: string, done: boolean, day?: string) => call<Todo>('todo_set_done', { id, done, day: day ?? null }),
    setStepDone: (id: string, stepId: string, done: boolean) =>
      call<Todo>('todo_set_step_done', { id, stepId, done }),
    /** 补记/修改完成时间（H-07），date 传 YYYY-MM-DD；只对已完成的待办有效 */
    setCompletedAt: (id: string, date: string | null) => call<Todo>('todo_set_completed_at', { id, date }),
    setPinned: (id: string, pinned: boolean) => call<Todo>('todo_set_pinned', { id, pinned }),
    reorder: (ids: string[]) => call<void>('todo_reorder', { ids }),
    /** “每天询问”弹窗要列的任务（F-06） */
    overdueAsk: () => call<Todo[]>('overdue_ask_list'),
    setOverdueKept: (id: string, kept: boolean) => call<void>('todo_set_overdue_kept', { id, kept }),
    /** 到点还没处理的提醒（B-05 消息中心） */
    remindersDue: () => call<RemindItem[]>('reminders_due'),
    dismissReminder: (id: string, remindAt: string, stepId?: string | null, recordId?: string | null) =>
      call<void>('reminder_dismiss', { id, remindAt, stepId: stepId ?? null, recordId: recordId ?? null }),
    snoozeReminder: (id: string, nextAt: string, stepId?: string | null, recordId?: string | null, remindAt?: string | null) =>
      call<void>('reminder_snooze', { id, nextAt, remindAt: remindAt ?? null, stepId: stepId ?? null, recordId: recordId ?? null }),
    remove: (id: string) => call<void>('todo_delete', { id }),
    restore: (id: string) => call<void>('todo_restore', { id }),
    purge: (id: string) => call<void>('todo_purge', { id }),
    emptyTrash: () => call<void>('todo_empty_trash'),
  },
  tags: {
    list: () => call<Tag[]>('tags_list'),
    create: (name: string, color?: string) => call<Tag>('tag_create', { name, color }),
    update: (id: string, patch: { name?: string; color?: string }) => call<Tag>('tag_update', { id, patch }),
    remove: (id: string) => call<void>('tag_delete', { id }),
    reorder: (ids: string[]) => call<void>('tags_reorder', { ids }),
    usage: () => call<{ tagId: string; count: number }[]>('tags_usage'),
  },
  lists: {
    list: () => call<TodoList[]>('lists_list'),
    create: (name: string, color?: string | null) => call<TodoList>('list_create', { name, color: color ?? null }),
    update: (id: string, patch: { name?: string; color?: string; showInDates?: boolean }) =>
      call<TodoList>('list_update', { id, patch }),
    setPinned: (id: string, pinned: boolean) => call<TodoList>('list_set_pinned', { id, pinned }),
    todoCount: (id: string) => call<number>('list_todo_count', { id }),
    remove: (id: string) => call<void>('list_delete', { id }),
    /** 清单拖动排序（K-05）：按传入顺序写 sort_order */
    reorder: (ids: string[]) => call<void>('lists_reorder', { ids }),
  },
  settings: {
    get: () => call<Settings>('settings_get'),
    patch: (changes: Record<string, unknown>) => call<Settings>('settings_patch', { changes }),
  },
  fonts: {
    /** 本机已装字体的显示名（Q-05） */
    list: () => call<string[]>('fonts_list'),
  },
  updates: {
    /** 检查更新：返回最新版本信息（null 是已是最新）和本次检查时间（R-10/X-01） */
    check: () => call<{ latest: string | null; checkedAt: string }>('update_check'),
  },
  data: {
    /** 数据保存位置（W-04） */
    dir: () => call<string>('data_dir'),
    location: () => call<{ path: string; portable: boolean; custom: boolean }>('data_location'),
    migrateAndUse: (newDir: string) => call<string>('data_migrate_and_use', { newDir }),
    /** 迁回默认位置（AppData）：清掉自选指针后自动重启 */
    useDefault: () => call<string>('data_use_default'),
    /** 导出整库备份快照（W-01） */
    exportBackup: (path: string) => call<void>('backup_export', { path }),
    /** 导出可阅读副本 HTML（W-03），只用于查看不能导回 */
    exportReadable: (path: string) => call<void>('export_readable', { path }),
    /** 打开文件或文件夹（V-04 结果弹窗用） */
    openPath: (path: string) => call<void>('open_path', { path }),
    /** 读走启动时的数据库恢复说明（W-05），读完即删 */
    consumeRecoveryNotice: () => call<string | null>('consume_recovery_notice'),
    /** 重复待办单次改期（O-11）：原日期标跳过，新日期生成独立待办 */
    moveRepeatOnce: (id: string, originalDay: string, newDay: string, keepReminder: boolean) =>
      call<void>('todo_move_repeat_once', { id, originalDay, newDay, keepReminder }),
    /** 检查备份文件：返回备份时间（W-02 第一步） */
    checkBackup: (path: string) => call<{ time: string }>('backup_check', { path }),
    /** 还原备份：整库替换，本机设置保持不变（W-02 第二步） */
    applyBackup: (path: string) => call<void>('backup_apply', { path }),
    /** 在资源管理器里打开数据目录（W-04） */
    openDir: () => call<void>('open_data_dir'),
  },
  dock: {
    state: () => call<DockState>('dock_state'),
    /** 收起。`stripWidth` 是顶部贴边时页签栏横着的宽度；`stripHeight` 是左右贴边时页签内容的高 */
    collapse: (stripWidth?: number, stripHeight?: number) => call<DockState>('window_collapse', { stripWidth, stripHeight }),
    /** 收起状态下把贴边条窗口缩回页签内容那么高（多余的透明窗口会挡住桌面点不了） */
    restrip: (stripWidth?: number, stripHeight?: number) => call<void>('window_restrip', { stripWidth, stripHeight }),
    expand: () => call<DockState>('window_expand'),
    /** 恢复默认大小 480×680 并重新贴边 */
    resetLayout: () => call<DockState>('window_reset_layout'),
  },
  window: {
    hide: () => call<void>('window_hide'),
    minimize: () => call<void>('window_minimize'),
    /** 返回现在是否最大化 */
    toggleMaximize: () => call<boolean>('window_toggle_maximize'),
  },
  notes: {
    list: () => call<Note[]>('notes_list'),
    create: (kind: 'doc' | 'timeline', title: string) => call<Note>('notes_create', { kind, title }),
    update: (id: string, patch: { title?: string; content?: string; pinned?: boolean; topmost?: boolean }) =>
      call<Note>('notes_update', { id, patch }),
    trash: (id: string) => call<void>('notes_trash', { id }),
    restore: (id: string) => call<void>('notes_restore', { id }),
    purge: (id: string) => call<void>('notes_purge', { id }),
    records: (noteId: string, archived?: boolean) => call<NoteRecord[]>('notes_records', { noteId, archived: archived ?? false }),
    recordLinks: (noteId: string) => call<RecordLink[]>('notes_record_links', { noteId }),
    setRecordLinks: (recordId: string, links: RecordLinkInput[]) =>
      call<void>('notes_record_links_set', { recordId, links }),
    setRecordArchived: (noteId: string, recordId: string, archived: boolean) =>
      call<void>('notes_set_record_archived', { noteId, recordId, archived }),
    timelineRuleGet: (noteId: string) => call<TimelineArchiveRule>('timeline_rule_get', { noteId }),
    timelineRuleSave: (rule: TimelineArchiveRule) => call<void>('timeline_rule_save', { rule }),
    setRecordArchived: (noteId: string, recordId: string, archived: boolean) =>
      call<void>('notes_set_record_archived', { noteId, recordId, archived }),
    addRecord: (noteId: string, input: { happenedAt: string; content: string; remindAt: string | null }) =>
      call<NoteRecord>('notes_add_record', { noteId, input }),
    updateRecord: (noteId: string, recordId: string, input: { happenedAt: string; content: string; remindAt: string | null }) =>
      call<void>('notes_update_record', { noteId, recordId, input }),
    deleteRecord: (noteId: string, recordId: string) => call<void>('notes_delete_record', { noteId, recordId }),
    setTags: (id: string, tagIds: string[]) => call<void>('notes_set_tags', { id, tagIds }),
    setGroup: (id: string, groupId: string | null) => call<void>('notes_set_group', { id, groupId }),
    setSide: (id: string, show: boolean) => call<void>('notes_set_side', { id, show }),
    setArchived: (id: string, archived: boolean) => call<void>('notes_set_archived', { id, archived }),
    setSideAll: (show: boolean) => call<void>('notes_set_side_all', { show }),
    /** L-17 附件 */
    attachments: (id: string) => call<{ name: string; size: number }[]>('note_attachment_add', { id, paths: [] }).catch(() => []),
    attachmentAdd: (id: string, paths: string[]) => call<{ name: string; size: number }[]>('note_attachment_add', { id, paths }),
    attachmentRemove: (id: string, name: string) => call<{ name: string; size: number }[]>('note_attachment_remove', { id, name }),
    attachmentOpen: (id: string, name: string) => call<void>('note_attachment_open', { id, name }),
    attachmentSaveAs: (id: string, name: string, dest: string) => call<void>('note_attachment_save_as', { id, name, dest }),
    /** L-22 本地历史 */
    history: (id: string) => call<{ id: number; createdAt: string; content: string }[]>('note_history_list', { id }),
    historyRestore: (id: string, histId: number) => call<void>('note_history_restore', { id, histId }),
    /** L-24 独立便签窗口 */
    openWindow: (id: string) => call<void>('note_window_open', { id }),
    getById: (id: string) => call<Note>('notes_get', { id }),
    groupsList: () => call<NoteGroup[]>('note_groups_list'),
    groupCreate: (name: string) => call<NoteGroup>('note_group_create', { name }),
    groupRename: (id: string, name: string) => call<void>('note_group_rename', { id, name }),
    groupDelete: (id: string) => call<void>('note_group_delete', { id }),
    /** 分组“生成到侧边”/收起（本次更新） */
    groupPin: (id: string, pinned: boolean) => call<void>('note_group_set_pinned', { id, pinned }),
    /** 便签页签拖动排序 */
    reorder: (ids: string[]) => call<void>('notes_reorder', { ids }),
    /** 复制便签（整份拷贝，标题加"副本"） */
    duplicate: (id: string) => call<Note>('notes_duplicate', { id }),
    /** 隐藏锁：标记/解除 */
    setLocked: (id: string, locked: boolean) => call<void>('notes_set_locked', { id, locked }),
  },
  privacy: {
    /** 是否已设置过隐藏锁密码 */
    status: () => call<boolean>('privacy_lock_status'),
    setup: (password: string) => call<void>('privacy_lock_setup', { password }),
    verify: (password: string) => call<boolean>('privacy_lock_verify', { password }),
    /** 解除：清密码 + 全部便签解锁 */
    clear: (password: string) => call<void>('privacy_lock_clear', { password }),
  },
  files: {
    /** 前端拼好的纯文本落盘（便签导出等） */
    exportText: (path: string, content: string) => call<void>('export_text_file', { path, content }),
  },
  searchExport: {
    /** 打开检索和导出窗口 */
    open: () => call<boolean>('search_export_toggle'),
    /** 按条件检索待办（V-01/V-02） */
    search: (query: { search: string; start: string | null; end: string | null; tag: string; status: string; priority: number | null }) =>
      call<SearchRow[]>('search_todos', { query }),
    /** 导出勾选结果（V-03/V-04） */
    exportResults: (rows: SearchRow[], format: string, path: string) => call<number>('export_search_results', { rows, format, path }),
    /** PDF 走系统打印：返回打印用 HTML，前端放进 iframe 调打印对话框 */
    printHtml: (rows: SearchRow[]) => call<string>('search_print_html', { rows }),
    /** 关闭窗口（点 × 只是隐藏） */
    hide: () => call<void>('search_export_hide'),
  },
  tagsWindow: {
    toggle: () => call<boolean>('tags_window_toggle'),
    hide: () => call<void>('tags_window_hide'),
  },
  templates: {
    list: () => call<TodoTemplate[]>('template_list'),
    create: (name: string, payload: Record<string, unknown>) => call<TodoTemplate>('template_create', { name, payload }),
    update: (id: string, name: string, payload: Record<string, unknown>) => call<void>('template_update', { id, name, payload }),
    remove: (id: string) => call<void>('template_delete', { id }),
  },
  templates: {
    list: () => call<TodoTemplate[]>('template_list'),
    create: (name: string, payload: Record<string, unknown>) => call<TodoTemplate>('template_create', { name, payload }),
    update: (id: string, name: string, payload: Record<string, unknown>) => call<void>('template_update', { id, name, payload }),
    remove: (id: string) => call<void>('template_delete', { id }),
  },
  settingsWindow: {
    toggle: () => call<boolean>('settings_window_toggle'),
    hide: () => call<void>('settings_window_hide'),
  },
  calendar: {
    /** 打开或收起日历视图，返回现在是否显示 */
    toggle: () => call<boolean>('calendar_toggle'),
    hide: () => call<void>('calendar_hide'),
    counts: () => call<CalendarCounts>('calendar_counts'),
    /** 透明度 0 到 1，返回存下来的值 */
    setOpacity: (value: number) => call<number>('calendar_set_opacity', { value }),
    setPinned: (value: boolean) => call<boolean>('calendar_set_pinned', { value }),
  },
  feishu: {
    /** 授权状态：配没配凭证、授没授权 */
    status: () => call<FeishuStatus>('feishu_status'),
    /** 弹浏览器授权（本地回环回调），结果走 feishu-auth-changed 事件 */
    authorize: () => call<void>('feishu_authorize'),
    disconnect: () => call<void>('feishu_disconnect'),
    /** 推送一篇日志：飞书个人云空间新建文档（仅自己可见 = 草稿）；含图自动走 docx */
    pushLog: (day: string, title: string, markdown: string) =>
      call<{ url: string; token: string }>('feishu_push_daily_log', { day, title, markdown }),
    /** 打开网页链接（飞书文档） */
    openUrl: (url: string) => call<void>('feishu_open_url', { url }),
  },
  dailyLog: {
    /** 打开或收起每日日志窗口 */
    toggle: () => call<boolean>('daily_log_toggle'),
    hide: () => call<void>('daily_log_hide'),
    /** 收集某天的素材（完成 + 计划），拼模板在前端 */
    collect: (day: string) => call<DailyLogCollected[]>('daily_log_collect', { day }),
    get: (day: string) => call<DailyLogRecord | null>('daily_log_get', { day }),
    /** 保存正文；feishu_* 传 null 保持原值（不抹推送记录） */
    save: (record: { day: string; markdown: string; feishuUrl: string | null; feishuToken: string | null; pushedAt: string | null }) =>
      call<DailyLogRecord>('daily_log_save', { ...record }),
    list: () => call<DailyLogRecord[]>('daily_log_list'),
    /** 删除某天的本地存档（不影响已推送的飞书文档），插图文件一并清 */
    remove: (day: string) => call<void>('daily_log_remove', { day }),
    /** 插入图片：拷进数据目录，返回 markdown 占位符（litedo-log: 文件名） */
    addImages: (day: string, paths: string[]) => call<string[]>('daily_log_image_add', { day, paths }),
  },
  app: {
    quit: () => call<void>('app_quit'),
  },
}
