// 农历与节日（日历视图日期格里显示）。
// 数据表见 lunar-data.ts（1900-2099，zhdate 逐月核对生成）。
// 节日分三套：农历传统节日、公历节日、浮动节日（母亲节/父亲节/感恩节）。
// 节气表见 lunar-table.ts（sTermInfo，jjonline/calendar.js 社区标准数据）。

import { LUNAR_DATA } from './lunar-data'
import { S_TERM_INFO } from './lunar-table'

const TERM_NAMES = ['小寒', '大寒', '立春', '雨水', '惊蛰', '春分', '清明', '谷雨', '立夏', '小满', '芒种', '夏至', '小暑', '大暑', '立秋', '处暑', '白露', '秋分', '寒露', '霜降', '立冬', '小雪', '大雪', '冬至']

/** 当天是节气则返回节名（第 n 个节气：小寒在 1 月=n1/n2，立春 2 月……即 2*月-1、2*月） */
function termOfDay(day: string): string | null {
  const y = Number(day.slice(0, 4))
  const m = Number(day.slice(5, 7))
  const d = Number(day.slice(8, 10))
  if (y < 1900 || y > 2100) return null
  const table = S_TERM_INFO[y - 1900]
  const calc: number[] = []
  for (let i = 0; i < table.length; i += 5) {
    const chunk = Number.parseInt('0x' + table.slice(i, i + 5)).toString()
    calc.push(Number(chunk[0]), Number(chunk.slice(1, 3)), Number(chunk[3]), Number(chunk.slice(4, 6)))
  }
  if (d === calc[2 * m - 2]) return TERM_NAMES[2 * m - 2]
  if (d === calc[2 * m - 1]) return TERM_NAMES[2 * m - 1]
  return null
}

const MONTH_NAMES: Record<number, string> = {
  1: '正月',
  2: '二月',
  3: '三月',
  4: '四月',
  5: '五月',
  6: '六月',
  7: '七月',
  8: '八月',
  9: '九月',
  10: '十月',
  11: '冬月',
  12: '腊月',
}

const DAY_NAMES = [
  '初一', '初二', '初三', '初四', '初五', '初六', '初七', '初八', '初九', '初十',
  '十一', '十二', '十三', '十四', '十五', '十六', '十七', '十八', '十九', '二十',
  '廿一', '廿二', '廿三', '廿四', '廿五', '廿六', '廿七', '廿八', '廿九', '三十',
]

/** 农历传统节日（农历月-日 → 节名；闰月不过节） */
const LUNAR_FESTIVALS: Record<string, string> = {
  '1-1': '春节',
  '1-15': '元宵节',
  '2-2': '龙抬头',
  '5-5': '端午节',
  '7-7': '七夕节',
  '7-15': '中元节',
  '8-15': '中秋节',
  '9-9': '重阳节',
  '10-1': '寒衣节',
  '10-15': '下元节',
  '12-8': '腊八节',
}

/** 公历节日（月-日 → 节名） */
const SOLAR_FESTIVALS: Record<string, string> = {
  '1-1': '元旦',
  '2-14': '情人节',
  '3-8': '妇女节',
  '3-12': '植树节',
  '4-1': '愚人节',
  '5-1': '劳动节',
  '5-4': '青年节',
  '6-1': '儿童节',
  '7-1': '建党节',
  '8-1': '建军节',
  '9-10': '教师节',
  '10-1': '国庆节',
  '10-31': '万圣节',
  '12-24': '平安夜',
  '12-25': '圣诞节',
}

/** 浮动公历节日：月份 →（第N个周几 → 节名；键 = N*7 + 周几，0=周日） */
const FLOATING_FESTIVALS: Record<number, Record<number, string>> = {
  5: { 14: '母亲节' }, // 5 月第 2 个周日
  6: { 21: '父亲节' }, // 6 月第 3 个周日
  11: { 32: '感恩节' }, // 11 月第 4 个周四
}

function fmt(date: Date): string {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`
}

function floatingFestival(day: string): string | undefined {
  const rules = FLOATING_FESTIVALS[Number(day.slice(5, 7))]
  if (!rules) return undefined
  const nth = Math.floor((Number(day.slice(8, 10)) - 1) / 7) + 1
  return rules[nth * 7 + new Date(`${day}T00:00:00`).getDay()]
}

interface LunarParts {
  monthName: string
  dayName: string
  month: number
  day: number
  isLeap: boolean
}

/** 解析农历日期；超出表范围返回 null */
function lunarParts(day: string): LunarParts | null {
  const year = Number(day.slice(0, 4))
  for (let y = year - 1; y <= year; y++) {
    const info = LUNAR_DATA[y]
    const nextInfo = LUNAR_DATA[y + 1]
    if (!info || !nextInfo) continue
    const target = new Date(`${day}T00:00:00`)
    const start = new Date(`${info.y}T00:00:00`)
    const end = new Date(`${nextInfo.y}T00:00:00`)
    if (target < start || target >= end) continue
    let cursor = start.getTime()
    let index = 0
    for (let m = 1; m <= 12; m++) {
      const isLeap = info.leap === m
      for (const leap of isLeap ? [false, true] : [false]) {
        const days = info.m[index]
        index++
        if (target.getTime() < cursor + days * 86400000) {
          const dayNum = Math.round((target.getTime() - cursor) / 86400000) + 1
          return {
            monthName: `${leap ? '闰' : ''}${MONTH_NAMES[m]}`,
            dayName: DAY_NAMES[dayNum - 1] ?? '',
            month: m,
            day: dayNum,
            isLeap: leap,
          }
        }
        cursor += days * 86400000
      }
    }
  }
  return null
}

/** 日期格上的农历/节日小字：节日优先，初一显示月名，其余显示农历日；无数据返回空串 */
export function lunarLabel(day: string): string {
  return lunarMark(day).text
}

/** 同 lunarLabel，并标注是不是节日（节日加粗显示） */
export function lunarMark(day: string): { text: string; festival: boolean } {
  const solar = SOLAR_FESTIVALS[`${Number(day.slice(5, 7))}-${Number(day.slice(8, 10))}`]
  if (solar) return { text: solar, festival: true }
  const floating = floatingFestival(day)
  if (floating) return { text: floating, festival: true }
  const parts = lunarParts(day)
  if (!parts) return { text: '', festival: false }
  // 节日优先于"初一显示月名"：春节、寒衣节都在初一并要显示节名
  const fest = !parts.isLeap ? LUNAR_FESTIVALS[`${parts.month}-${parts.day}`] : undefined
  if (fest) return { text: fest, festival: true }
  const term = termOfDay(day)
  if (term) return { text: term, festival: true }
  if (parts.day === 1) {
    return { text: parts.monthName, festival: false }
  }
  // 除夕 = 腊月的最后一天（明天就是正月初一）
  if (parts.month === 12 && !parts.isLeap) {
    const tomorrow = new Date(`${day}T00:00:00`)
    tomorrow.setDate(tomorrow.getDate() + 1)
    const next = lunarParts(fmt(tomorrow))
    if (next && next.monthName === '正月' && next.day === 1) return { text: '除夕', festival: true }
  }
  return { text: parts.dayName, festival: false }
}
