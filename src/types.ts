// 前后端共用的数据类型。字段名与 Rust 端序列化出来的一致。

/** 0 不设，1 高，2 中，3 低 */
export type Priority = 0 | 1 | 2 | 3

/** 主导航的五个入口，外加回收站 */
export type TodoView = 'today' | 'week' | 'month' | 'unscheduled' | 'list' | 'trash' | 'quadrant'

export interface Step {
  id: string
  title: string
  notes: string
  done: boolean
  /** 勾选父待办时被连带勾上的子任务 */
  autoDone: boolean
  dueDate: string | null
  startTime: string | null
  remindAt: string | null
  /** 手动设的进度，0 到 100；没设过是 null */
  progress: number | null
  children: Step[]
}

export interface Tag {
  id: string
  name: string
  color: string
  sortOrder: number
}

export interface Todo {
  id: string
  title: string
  notes: string
  done: boolean
  createdAt: string
  updatedAt: string
  completedAt: string | null
  dueDate: string | null
  dueEndDate: string | null
  startTime: string | null
  endTime: string | null
  remindAt: string | null
  priority: Priority
  listId: string | null
  listName: string | null
  pinned: boolean
  pinOrder: number
  sortOrder: number
  progress: number | null
  /** 进度显示状态：null 自动、0 关闭、1 开启（本次更新） */
  progressState: number | null
  /** 重复规则标识（本次更新）：生成引擎后续版本 */
  repeatRule: string | null
  steps: Step[]
  tags: Tag[]
  deletedAt: string | null
}

/** 新建待办时可以带的字段 */
export interface TodoInput {
  title: string
  notes?: string
  dueDate?: string | null
  dueEndDate?: string | null
  startTime?: string | null
  endTime?: string | null
  remindAt?: string | null
  priority?: Priority
  progress?: number | null
  progressState?: number | null
  repeatRule?: string | null
  listId?: string | null
  steps?: Step[]
  tagIds?: string[]
}

/** 对已有待办的改动。没写的字段不动，写成 null 表示清空 */
export type TodoPatch = Partial<{
  [K in 'title' | 'notes' | 'dueDate' | 'dueEndDate' | 'startTime' | 'endTime' | 'remindAt' | 'listId' | 'repeatRule']: string | null
}> & {
  priority?: Priority
  progress?: number | null
  progressState?: number | null
  steps?: Step[]
  tagIds?: string[]
}

/** 待办模板（E-09） */
export interface TodoTemplate {
  id: string
  name: string
  payload: {
    title: string
    dueRule: 'none' | 'today' | 'next' | 'ndays'
    dueDays: number
    priority: 0 | 1 | 2 | 3
    steps: string[]
    notes: string
    tagNames: string[]
  }
}

/** 待办模板（E-09） */
export interface TodoTemplate {
  id: string
  name: string
  payload: {
    title: string
    dueRule: 'none' | 'today' | 'next' | 'ndays'
    dueDays: number
    priority: 0 | 1 | 2 | 3
    steps: string[]
    notes: string
    tagNames: string[]
  }
}

/** 便签（L 组）：doc 普通便签 / timeline 时间轴便签 */
export interface Note {
  id: string
  kind: 'doc' | 'timeline'
  title: string
  content: string
  tags: string[]
  pinned: boolean
  topmost: boolean
  deletedAt: string | null
  createdAt: string
  updatedAt: string
  /** 所属便签分组；null = 未分组（便签库 N 组） */
  groupId: string | null
  /** 是否在侧边页签栏显示 */
  showSide: boolean
  /** 是否已归档 */
  archived: boolean
  /** 隐藏锁：锁上的便签要输密码才能看内容 */
  locked: boolean
}

/** 便签分组（便签库 N 组） */
export interface NoteGroup {
  id: string
  name: string
  /** 组内未删除、未归档的便签数 */
  count: number
  /** 是否已“生成到侧边”成为分组页签（本次更新） */
  pinned: boolean
}

/** 时间轴便签的一条记录（M 组） */
/** 时间轴记录的关联（本次更新）：记录 ↔ 待办/便签 */
export interface RecordLink {
  recordId: string
  targetType: 'todo' | 'note'
  targetId: string
  title: string
}

export interface RecordLinkInput {
  targetType: 'todo' | 'note'
  targetId: string
}

/** 时间轴自动归档规则（每条时间轴便签一份） */
export interface TimelineArchiveRule {
  noteId: string
  enabled: boolean
  /** 按天 day / 按周 week / 按月 month / 自定义 custom */
  mode: 'day' | 'week' | 'month' | 'custom'
  keepAmount: number
  /** 天 day / 周 week / 月 month */
  keepUnit: 'day' | 'week' | 'month'
  /** 每天 daily / 每周 weekly / 每月 monthly */
  frequency: 'daily' | 'weekly' | 'monthly'
  /** HH:mm */
  execTime: string
  lastRunDate: string | null
  lastRunAt: string | null
}

export interface NoteRecord {
  id: string
  noteId: string
  happenedAt: string
  content: string
  remindAt: string | null
  archived: boolean
}

export interface TodoList {
  id: string
  name: string
  sortOrder: number
  /** 清单颜色，编辑弹窗里选；没选过是空 */
  color: string | null
  /** “在日期列表中显示”（K-02）：关掉后只在清单里看 */
  showInDates: boolean
  /** 固定到侧边（K-03） */
  pinned: boolean
}

/** 贴在哪一边屏幕边缘。和原版一样只有左、右、顶部三种，没有“不贴边”。 */
export type DockSide = 'left' | 'right' | 'top'
export type DockMode = 'tab' | 'hidden'
export type OverdueMode = 'show' | 'hide' | 'ask'

/** 列表排序方式（F-04）。 */
export type SortMode = 'added-desc' | 'added-asc' | 'priority' | 'due' | 'deadline'

/** 待办日期归属（F-08）：逾期完成后显示在哪一天。 */
export type DateAttribution = 'work' | 'plan'

/** 四象限归类模式（P-04）：默认按优先级映射，或按重要性+紧急性组合。 */
export type QuadrantMode = 'default' | 'advanced'
export type QuadrantShow = 'all' | 'pending' | 'done'
export type QuadrantDoneRange = 'today' | 'week' | 'month' | 'all'

export interface QuadrantSettings {
  mode: QuadrantMode
  /** 高级模式：哪些优先级算「重要」 */
  importantPriorities: number[]
  /** 高级模式：哪些时间安排算「紧急」：today / week / month / unscheduled */
  urgentArrangements: string[]
  /** 高级模式：截止临近天数（0 不启用） */
  deadlineDays: number
  listFilter: string | null
  priorityFilter: number | null
  showMode: QuadrantShow
  doneRange: QuadrantDoneRange
}

export interface WindowState {
  x: number
  y: number
  width: number
  height: number
  placed: boolean
  /** 收起到只剩页签栏；这时宽高仍是展开时的大小 */
  collapsed: boolean
}

/** 全局快捷键（S 组，S-06 默认组合键是自拟的 Ctrl+Alt 系） */
export interface ShortcutsSettings {
  /** 显示或聚焦主面板 */
  showPanel: string
  /** 打开快速添加 */
  quickAdd: string
  /** 隐藏主面板 */
  hidePanel: string
}

/** 十类文字的自定义颜色（Q-06）：页签/导航/待办标题/待办详情/日期与提醒/便签标题/便签详情/已完成待办/界面标题/辅助说明，单项 null 跟随皮肤 */
export interface FontColors {
  tab: string | null
  nav: string | null
  todoTitle: string | null
  todoDetail: string | null
  dateRemind: string | null
  noteTitle: string | null
  noteDetail: string | null
  doneTodo: string | null
  uiTitle: string | null
  hint: string | null
}

/** 日历视图自己的设置：透明度和主面板互不影响 */
export interface CalendarSettings {
  /** 不透明度，0 到 1 */
  opacity: number
  pinned: boolean
  /** 日历文字颜色（null 是跟随透明度自适应） */
  fontColor: string | null
  /** 显示日筛选：全部日期 / 工作日 / 休息日 / 自定义星期 */
  dayMode: 'all' | 'workday' | 'restday' | 'custom'
  /** 自定义星期的勾选（1=周一 … 7=周日） */
  customDays: number[]
  /** 保留有安排的日期：隐藏日期有待办时仍显示 */
  keepScheduled: boolean
  /** 待办条背景色（预留）：null 用主题默认 */
  todoBg: string | null
  /** 日历待办配色：list 清单色（默认）/ priority 优先级色 / status 状态色 */
  todoColorMode: 'list' | 'priority' | 'status'
  /** 日历里当天待办的排序方式（本次更新）：manual / deadline / time / priority / added */
  sort: string
  /** 月视图显示模式（本次更新）：default 常规 / compact 紧凑（原版风格色块） */
  displayMode: 'default' | 'compact'
  window: WindowState
}

export interface Settings {
  skin: string
  fontScale: number
  opacity: number
  autoCollapse: boolean
  alwaysOnTop: boolean
  dockSide: DockSide
  dockMode: DockMode
  numbering: boolean
  overdueMode: OverdueMode
  /** 列表排序方式（F-04） */
  sortMode: SortMode
  /** 最近一次弹出“逾期任务”询问的日期（F-06） */
  overdueAskedOn: string | null
  /** 页签字号 13-20（A-21），和界面字号取大 */
  tabSize: number
  /** 页签展示数量 3-20（A-22） */
  tabCount: number
  /** 页签宽度模式（A-20）：整列调整 / 按内容调整 */
  tabWidthMode: 'whole' | 'auto'
  /** 页签栏宽度 44-120（A-20 整列调整） */
  railWidth: number
  /** 正文字号 10-20（Q-03） */
  bodyFontSize: number
  /** 界面字号 12-17（Q-04） */
  uiFontSize: number
  /** 本机字体（Q-05）：待办和便签正文字体名，空串是系统默认 */
  fontFamily: string
  /** 十类文字的自定义颜色（Q-06），null 是整组跟随皮肤 */
  fontColors: FontColors | null
  /** 面板文字颜色（低透明度可读性），null 跟随深浅切换 */
  fontColor: string | null
  /** 发现新版本时自动提醒（R-10/X-01） */
  updateAutoRemind: boolean
  /** 上次检查更新的时间（R-10/X-01） */
  updateLastCheck: string | null
  /** 全局快捷键（S 组）：动作 → 组合键，空串未设置 */
  shortcuts: ShortcutsSettings
  /** 被隐藏的导航项 id（D-08），空数组是默认导航 */
  navHidden: string[]
  /** 便签库页签是否已隐藏（本次更新）：右键便签库隐藏，其他页签的右键菜单恢复 */
  libraryHidden: boolean
  /** 收起后的展开方式（本次更新）：hover 鼠标移入展开（默认）/ click 点击页签展开 */
  expandMode: 'hover' | 'click'
  /** 一周开始日（R-05） */
  weekStart: 'mon' | 'sun'
  /** 已完成的子任务排到同级末尾 */
  doneStepsEnd: boolean
  /** 列表显示详情（F-09） */
  showDetails: boolean
  /** 详情预览行数 1-8（F-09） */
  detailLines: number
  /** 系统通知（R-03） */
  notifySystem: boolean
  /** 页签消息角标（R-03） */
  notifyBadge: boolean
  /** 托盘图标闪烁（R-03，托盘就绪后生效） */
  notifyTrayBlink: boolean
  /** 勿扰开始/结束 HH:mm（R-03） */
  dndStart: string
  dndEnd: string
  /** 开机自动启动（R-02） */
  autostart: boolean
  /** 开机启动后隐藏到托盘（R-02） */
  autostartHide: boolean
  /** 四象限排序（本次更新） */
  quadrantSort: 'time' | 'added' | 'priority' | 'manual'
  /** 进度显示：指定待办 / 全部（本次更新） */
  progressMode: 'selected' | 'all'
  /** 进度展示方式：胶囊 / 进度条 / 细环 / 水位 */
  progressStyle: 'capsule' | 'bar' | 'ring' | 'water'
  /** 完成动画（F-12）：cat 可爱猫咪 / check 简洁勾选 / off 关闭 */
  completionAnim: string
  /** 提醒提示音（E-08）：ring-* 或 off；空 = ring-default */
  remindSound: string
  /** 快速录音（E-11）：输入框出现麦克风入口 */
  quickRecord: boolean
  /** 首次启动引导看过没有 */
  onboarded: boolean
  /** 首次启动已询问过数据存放位置 */
  dataLocAsked: boolean
  /** 四象限的归类和筛选（P-03、P-04） */
  quadrant: QuadrantSettings
  /** 待办日期归属（F-08） */
  dateAttribution: DateAttribution
  /** 飞书自建应用凭证（每日日志推草稿用） */
  feishuAppId: string
  feishuAppSecret: string
  /** 日志在飞书云空间落的文件夹名 */
  feishuFolder: string
  /** 日终提醒写日志（当天只提醒一次） */
  dailyLogRemind: boolean
  dailyLogRemindTime: string
  /** 最近一次弹出日志提醒的日期 */
  dailyLogRemindedOn: string | null
  /** 隐藏锁：salt/校验值，两个都空 = 未启用（不存明文） */
  privacySalt: string
  privacyVerifier: string
  window: WindowState
  calendar: CalendarSettings
}

/** 飞书授权状态（设置页和日志窗口共用） */
export interface FeishuStatus {
  /** App ID/Secret 是否已填写 */
  configured: boolean
  authorized: boolean
  /** 授权用户名 */
  name: string
  /** 访问令牌到期时刻（展示用） */
  expiresAt: string | null
  scope: string
  folder: string
}

/** 每日日志收集出来的一行素材 */
export interface DailyLogCollected {
  title: string
  /** true 今日完成 / false 计划 */
  done: boolean
  completedAt: string | null
  dueDate: string | null
}

/** 每日日志的一篇本地存档（按天一条） */
export interface DailyLogRecord {
  day: string
  markdown: string
  feishuUrl: string | null
  feishuToken: string | null
  pushedAt: string | null
  updatedAt: string
}

/** 到点提醒的一条（本次更新）：顶层待办或子任务 */
export interface RemindItem {
  todoId: string
  /** 子任务提醒时为子任务 id */
  stepId: string | null
  title: string
  remindAt: string
  /** 时间轴记录的提醒（本次更新）：带记录 id 和所在便签 id，todoId 里放的是便签 id */
  noteId?: string | null
  recordId?: string | null
}

/**
 * 主面板的贴边状态。贴边方式一共六种：左、右、顶部 × 保留页签、完全隐藏。
 * 保留页签：收起后窗口缩到只剩页签栏那一条，鼠标移上去展开（原版是点击页签）。
 * 完全隐藏：收起后面板整个藏起来，屏幕边缘原位置留一条感应条，鼠标在上面停留片刻展开。
 */
export interface DockState {
  side: DockSide
  mode: DockMode
  collapsed: boolean
  /** 展开的窗口是不是贴住了所选的屏幕边缘。贴住了才会自动收起。 */
  docked: boolean
  /** 展开时内容区的大小 */
  width: number
  height: number
}

export interface CalendarCounts {
  unscheduled: number
  overdue: number
}

/** 吉祥物的六种表情（CT-01） */
export type CatExpr = 'idle' | 'happy' | 'sleep' | 'remind' | 'privacy' | 'puzzled'
