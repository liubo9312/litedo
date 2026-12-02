// 日期时间的显示与换算。库里存的是本机时间的字符串：日期 YYYY-MM-DD，时刻 HH:mm。

const pad = (n: number) => String(n).padStart(2, '0')

export const WEEKDAYS = ['周日', '周一', '周二', '周三', '周四', '周五', '周六'] as const

export function toDateString(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
}

export function todayString(): string {
  return toDateString(new Date())
}

export function parseDate(date: string): Date {
  const [year, month, day] = date.slice(0, 10).split('-').map(Number)
  return new Date(year, month - 1, day)
}

export function addDays(date: string, days: number): string {
  const d = parseDate(date)
  d.setDate(d.getDate() + days)
  return toDateString(d)
}

/** 取时间戳里的日期部分 */
export function dateOf(stamp: string | null | undefined): string | null {
  return stamp ? stamp.slice(0, 10) : null
}

/** 取时间戳里的时刻部分 */
export function timeOf(stamp: string | null | undefined): string | null {
  return stamp && stamp.length >= 16 ? stamp.slice(11, 16) : null
}

/** 顶栏的日期：11月24日 周二 */
export function dateLabel(d = new Date()): string {
  return `${d.getMonth() + 1}月${d.getDate()}日 ${WEEKDAYS[d.getDay()]}`
}

/** 列表右侧的日期：今天、明天、昨天，其余显示月日，跨年带年份 */
export function dueLabel(dueDate: string, today = todayString()): string {
  if (dueDate === today) return '今天'
  if (dueDate === addDays(today, 1)) return '明天'
  if (dueDate === addDays(today, -1)) return '昨天'
  const d = parseDate(dueDate)
  const sameYear = d.getFullYear() === parseDate(today).getFullYear()
  return sameYear ? `${d.getMonth() + 1}月${d.getDate()}日` : `${d.getFullYear()}年${d.getMonth() + 1}月${d.getDate()}日`
}

export function isOverdue(dueDate: string, today = todayString()): boolean {
  return dueDate < today
}

/** 周一是 0，周日是 6；一周从周日开始时周日是 0 */
export function weekdayIndex(date: string, startSunday = false): number {
  const day = parseDate(date).getDay()
  return startSunday ? day : (day + 6) % 7
}

/** 这一周的第一天（默认周一；一周从周日开始时是周日） */
export function startOfWeek(date: string, startSunday = false): string {
  return addDays(date, -weekdayIndex(date, startSunday))
}

/** 这个月的第一天 */
export function monthStart(date: string): string {
  const d = parseDate(date)
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-01`
}

/** 这个月的最后一天 */
export function monthEnd(date: string): string {
  const d = parseDate(date)
  return toDateString(new Date(d.getFullYear(), d.getMonth() + 1, 0))
}

/** 加减几个月，落在当月 1 号 */
export function addMonths(date: string, months: number): string {
  const d = parseDate(date)
  return toDateString(new Date(d.getFullYear(), d.getMonth() + months, 1))
}

export function daysInMonth(date: string): number {
  const d = parseDate(date)
  return new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate()
}

/** 两个日期之间相差几天（含首尾） */
export function daySpan(start: string, end: string): number {
  const a = parseDate(start)
  const b = parseDate(end)
  return Math.round((b.getTime() - a.getTime()) / 86_400_000) + 1
}

export const WEEKDAY_LABELS = ['一', '二', '三', '四', '五', '六', '日'] as const
