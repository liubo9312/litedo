// 法定节假日与调休（显示日筛选用）。
// 数据按国务院办公厅每年通知整理：2025（国办 2024-11 发布）、2026（国办 2025-11-04 发布）。
// 未收录的年份按"周一至周五上班"计算，与原版重复规则的说法一致。

/** 当年放假的日子（含调休连休），键是年份 */
const REST_DAYS: Record<number, string[]> = {
  2025: [
    // 元旦：1月1日放假
    '2025-01-01',
    // 春节：1月28日（除夕）至2月4日
    ...range('2025-01-28', '2025-02-04'),
    // 清明节：4月4日至6日
    ...range('2025-04-04', '2025-04-06'),
    // 劳动节：5月1日至5日
    ...range('2025-05-01', '2025-05-05'),
    // 端午节：5月31日至6月2日
    ...range('2025-05-31', '2025-06-02'),
    // 国庆节、中秋：10月1日至8日
    ...range('2025-10-01', '2025-10-08'),
  ],
  2026: [
    // 元旦：1月1日至3日
    ...range('2026-01-01', '2026-01-03'),
    // 春节：2月15日（腊月廿八）至2月23日（正月初七）
    ...range('2026-02-15', '2026-02-23'),
    // 清明节：4月4日至6日
    ...range('2026-04-04', '2026-04-06'),
    // 劳动节：5月1日至5日
    ...range('2026-05-01', '2026-05-05'),
    // 端午节：6月19日至21日
    ...range('2026-06-19', '2026-06-21'),
    // 中秋节：9月25日至27日
    ...range('2026-09-25', '2026-09-27'),
    // 国庆节：10月1日至7日
    ...range('2026-10-01', '2026-10-07'),
  ],
}

/** 当年调休补班的日子（周末但要上班） */
const EXTRA_WORKDAYS: Record<number, string[]> = {
  2025: [
    '2025-01-26', // 春节
    '2025-02-08', // 春节
    '2025-04-27', // 劳动节
    '2025-09-28', // 国庆中秋
    '2025-10-11', // 国庆中秋
  ],
  2026: [
    '2026-01-04', // 元旦
    '2026-02-14', // 春节
    '2026-02-28', // 春节
    '2026-04-26', // 劳动节
    '2026-05-09', // 劳动节
    '2026-09-20', // 国庆
    '2026-10-10', // 国庆
  ],
}

function range(from: string, to: string): string[] {
  const out: string[] = []
  const end = new Date(`${to}T00:00:00`)
  for (let day = new Date(`${from}T00:00:00`); day <= end; day.setDate(day.getDate() + 1)) {
    // 用本地日期拼字符串，toISOString 会按 UTC 偏移挪日子
    out.push(`${day.getFullYear()}-${String(day.getMonth() + 1).padStart(2, '0')}-${String(day.getDate()).padStart(2, '0')}`)
  }
  return out
}

/** 这个日期的年份有没有收录法定安排 */
export function holidayCovered(day: string): boolean {
  return day.slice(0, 4) in REST_DAYS
}

/** 法定工作日：收录年份按"工作日不撞上放假、补班日要上班"，未收录年份按周一至周五 */
export function isLegalWorkday(day: string): boolean {
  const year = Number(day.slice(0, 4))
  if (!(year in REST_DAYS)) return weekdayOf(day) <= 5
  if (EXTRA_WORKDAYS[year]?.includes(day)) return true
  return !REST_DAYS[year].includes(day) && weekdayOf(day) <= 5
}

/** 法定休息日：法定工作日之外的日子（周末 + 法定假期，补班的周末不算） */
export function isLegalRestday(day: string): boolean {
  return !isLegalWorkday(day)
}

/** 一周里的第几天，1=周一 … 7=周日 */
export function weekdayOf(day: string): number {
  return (new Date(`${day}T00:00:00`).getDay() + 6) % 7 + 1
}
