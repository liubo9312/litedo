//! 重复规则求值（E-05）：给定规则和日期，判断某个日期是不是一次出现。
//! 规则存的是标识串（todos.repeat_rule）：daily / weekly-workday / legal-workday / weekly / monthly。
//! 法定工作日表在 frontend 同款数据（2025–2026，未收录年份按周一至周五）。

use chrono::{Datelike, NaiveDate};

/// 法定休假日（国务院安排，2025/2026；和 src/lib/holidays.ts 同一份表）
const REST_DAYS: &[&str] = &[
    // 2025
    "2025-01-01",
    "2025-01-28", "2025-01-29", "2025-01-30", "2025-01-31", "2025-02-01", "2025-02-02", "2025-02-03", "2025-02-04",
    "2025-04-04", "2025-04-05", "2025-04-06",
    "2025-05-01", "2025-05-02", "2025-05-03", "2025-05-04", "2025-05-05",
    "2025-05-31", "2025-06-01", "2025-06-02",
    "2025-10-01", "2025-10-02", "2025-10-03", "2025-10-04", "2025-10-05", "2025-10-06", "2025-10-07", "2025-10-08",
    // 2026
    "2026-01-01", "2026-01-02", "2026-01-03",
    "2026-02-15", "2026-02-16", "2026-02-17", "2026-02-18", "2026-02-19", "2026-02-20", "2026-02-21", "2026-02-22", "2026-02-23",
    "2026-04-04", "2026-04-05", "2026-04-06",
    "2026-05-01", "2026-05-02", "2026-05-03", "2026-05-04", "2026-05-05",
    "2026-06-19", "2026-06-20", "2026-06-21",
    "2026-09-25", "2026-09-26", "2026-09-27",
    "2026-10-01", "2026-10-02", "2026-10-03", "2026-10-04", "2026-10-05", "2026-10-06", "2026-10-07",
];

/// 调休补班的周末（这天虽是周末但要上班）
const EXTRA_WORKDAYS: &[&str] = &[
    "2025-01-26", "2025-02-08", "2025-04-27", "2025-09-28", "2025-10-11",
    "2026-01-04", "2026-02-14", "2026-02-28", "2026-04-26", "2026-05-09", "2026-09-20", "2026-10-10",
];

/// 法定工作日：收录年份按"工作日不撞上放假、补班日要上班"，未收录年份按周一至周五
fn is_legal_workday(day: NaiveDate) -> bool {
    let text = day.format("%Y-%m-%d").to_string();
    let year = day.year();
    let covered = (2025..=2026).contains(&year);
    if !covered {
        return day.weekday().number_from_monday() <= 5;
    }
    if EXTRA_WORKDAYS.contains(&text.as_str()) {
        return true;
    }
    !REST_DAYS.contains(&text.as_str()) && day.weekday().number_from_monday() <= 5
}

/// 这个日期在规则下是不是一次出现。base 是待办的安排日期（第一次出现），出现总不早于它。
pub fn occurs_on(rule: &str, base: NaiveDate, day: NaiveDate) -> bool {
    if day < base {
        return false;
    }
    match rule {
        "daily" => true,
        "weekly" => day.weekday() == base.weekday(),
        // 每周工作日：周一至周五，不随节假日调休
        "weekly-workday" => day.weekday().number_from_monday() <= 5,
        // 法定工作日：跳过法定休假，包含调休补班
        "legal-workday" => is_legal_workday(day),
        // 每月：同一天（按月的第几天）
        "monthly" => day.day() == base.day(),
        // 自定义（J-02）：repeat_rule 里存 JSON，见 parse_custom
        r if r.starts_with('{') => occurs_custom(r, base, day),
        _ => false,
    }
}

/// 自定义规则（J-02）：repeat_rule 存 JSON。
/// { kind:'custom', mode:'weekday'|'monthDay'|'everyWeeks', weekdays:[1-7], monthDay, lastDay,
///   weeks, skipRest, start, end } —— start/end 是起止日期范围（end 为空表示不限）。
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct CustomRule {
    mode: String,
    weekdays: Vec<u8>,
    month_day: Option<u8>,
    last_day: bool,
    weeks: u32,
    skip_rest: bool,
    start: Option<String>,
    end: Option<String>,
}

impl Default for CustomRule {
    fn default() -> Self {
        Self {
            mode: "weekday".into(),
            weekdays: Vec::new(),
            month_day: None,
            last_day: false,
            weeks: 1,
            skip_rest: false,
            start: None,
            end: None,
        }
    }
}

fn occurs_custom(rule: &str, base: NaiveDate, day: NaiveDate) -> bool {
    let Ok(parsed) = serde_json::from_str::<CustomRule>(rule) else {
        return false;
    };
    // 生效范围：start 缺省用待办的安排日期；end 缺省不限
    let start = parsed
        .start
        .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok())
        .map(|s| s.max(base))
        .unwrap_or(base);
    if day < start {
        return false;
    }
    if let Some(end) = parsed.end.and_then(|e| NaiveDate::parse_from_str(&e, "%Y-%m-%d").ok()) {
        if day > end {
            return false;
        }
    }
    // 跳过法定休息日：落在法定休息上的候选日不算
    if parsed.skip_rest && !is_legal_workday(day) {
        return false;
    }
    match parsed.mode.as_str() {
        // 按星期：勾了的星期几都出
        "weekday" => parsed.weekdays.contains(&(day.weekday().number_from_monday() as u8)),
        // 按月日期：每月的指定日，或每月最后一天
        "monthDay" => {
            if parsed.last_day {
                let next_month_first = if day.month() == 12 {
                    NaiveDate::from_ymd_opt(day.year() + 1, 1, 1)
                } else {
                    NaiveDate::from_ymd_opt(day.year(), day.month() + 1, 1)
                };
                day.day() == next_month_first.and_then(|d| d.pred_opt()).map(|d| d.day()).unwrap_or(0)
            } else {
                parsed.month_day == Some(day.day() as u8)
            }
        }
        // 每隔几周：从锚点（start 或 base）所在周的周一起算，每 N 周的勾选星期出
        "everyWeeks" => {
            let weeks = parsed.weeks.max(1) as i64;
            let monday = |d: NaiveDate| d - chrono::Duration::days(d.weekday().num_days_from_monday() as i64);
            let anchor_monday = monday(start);
            let day_monday = monday(day);
            let diff = (day_monday - anchor_monday).num_days() / 7;
            diff % weeks == 0 && parsed.weekdays.contains(&(day.weekday().number_from_monday() as u8))
        }
        _ => false,
    }
}

/// 规则标识是否是有效规则（用于 set/update 校验和展示）：五种常用规则，或能解析的自定义 JSON
pub fn is_known_rule(rule: &str) -> bool {
    if matches!(rule, "daily" | "weekly-workday" | "legal-workday" | "weekly" | "monthly") {
        return true;
    }
    if rule.starts_with('{') {
        return serde_json::from_str::<CustomRule>(rule)
            .map(|r| matches!(r.mode.as_str(), "weekday" | "monthDay" | "everyWeeks"))
            .unwrap_or(false);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn daily_matches_every_day_from_base() {
        assert!(occurs_on("daily", d("2026-11-26"), d("2026-11-27")));
        assert!(!occurs_on("daily", d("2026-11-26"), d("2026-11-25")));
    }

    #[test]
    fn weekly_matches_same_weekday() {
        // 2026-11-26 是周四
        assert!(occurs_on("weekly", d("2026-11-26"), d("2026-12-03")));
        assert!(!occurs_on("weekly", d("2026-11-26"), d("2026-12-01")));
    }

    #[test]
    fn weekly_workday_skips_weekend() {
        // 2026-11-28 周六、2026-11-30 周一
        assert!(!occurs_on("weekly-workday", d("2026-11-26"), d("2026-11-28")));
        assert!(occurs_on("weekly-workday", d("2026-11-26"), d("2026-11-30")));
    }

    #[test]
    fn legal_workday_follows_statutory_table() {
        // 2026 春节：2-15 至 2-23 休，2-14、2-28 班（周六）
        assert!(!occurs_on("legal-workday", d("2026-02-10"), d("2026-02-17")));
        assert!(occurs_on("legal-workday", d("2026-02-10"), d("2026-02-14")));
        // 未收录年份按周一至周五：2027-02-15 是周一
        assert!(occurs_on("legal-workday", d("2026-02-10"), d("2027-02-15")));
    }

    #[test]
    fn monthly_matches_same_day() {
        assert!(occurs_on("monthly", d("2026-01-26"), d("2026-11-26")));
        assert!(!occurs_on("monthly", d("2026-01-26"), d("2026-11-25")));
    }

    #[test]
    fn custom_weekday_rule() {
        let rule = r#"{"kind":"custom","mode":"weekday","weekdays":[1,3,5],"start":"2026-11-01"}"#;
        assert!(occurs_on(rule, d("2026-11-01"), d("2026-11-02"))); // 周一
        assert!(occurs_on(rule, d("2026-11-01"), d("2026-11-04"))); // 周三
        assert!(!occurs_on(rule, d("2026-11-01"), d("2026-11-03"))); // 周二没勾
        assert!(!occurs_on(rule, d("2026-11-01"), d("2026-10-30"))); // 早于起点
        let rule_with_end = r#"{"kind":"custom","mode":"weekday","weekdays":[1],"start":"2026-11-01","end":"2026-11-10"}"#;
        assert!(occurs_on(rule_with_end, d("2026-11-01"), d("2026-11-09")));
        assert!(!occurs_on(rule_with_end, d("2026-11-01"), d("2026-11-16"))); // 超出范围
    }

    #[test]
    fn custom_month_day_and_last_day() {
        let rule = r#"{"kind":"custom","mode":"monthDay","monthDay":15,"start":"2026-01-01"}"#;
        assert!(occurs_on(rule, d("2026-01-01"), d("2026-03-15")));
        assert!(!occurs_on(rule, d("2026-01-01"), d("2026-03-16")));
        let last = r#"{"kind":"custom","mode":"monthDay","lastDay":true,"start":"2026-02-01"}"#;
        assert!(occurs_on(last, d("2026-02-01"), d("2026-02-28"))); // 2026 年 2 月 28 天
        assert!(!occurs_on(last, d("2026-02-01"), d("2026-02-27")));
    }

    #[test]
    fn custom_every_weeks_and_skip_rest() {
        // 每隔两周的周六：锚点 2026-02-02（周一），2-07 在第 0 周、2-14 在第 1 周
        let rule = r#"{"kind":"custom","mode":"everyWeeks","weeks":2,"weekdays":[6],"start":"2026-02-02"}"#;
        assert!(occurs_on(rule, d("2026-02-02"), d("2026-02-07")));
        assert!(!occurs_on(rule, d("2026-02-02"), d("2026-02-14")));
        assert!(occurs_on(rule, d("2026-02-02"), d("2026-02-21")));
        // 跳过法定休息日：2026-02-17 在春节假期里（周二）
        let skip = r#"{"kind":"custom","mode":"weekday","weekdays":[2],"start":"2026-02-01","skipRest":true}"#;
        assert!(!occurs_on(skip, d("2026-02-01"), d("2026-02-17")));
        let no_skip = r#"{"kind":"custom","mode":"weekday","weekdays":[2],"start":"2026-02-01"}"#;
        assert!(occurs_on(no_skip, d("2026-02-01"), d("2026-02-17")));
    }
}
