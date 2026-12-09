//! 本机时间的读写格式。库里统一存本机时间：
//! 日期 `YYYY-MM-DD`，时刻 `HH:mm`，时间戳 `YYYY-MM-DDTHH:mm:SS`（不带时区）。

use chrono::{Datelike, Local, NaiveDate, NaiveTime};

pub fn now_stamp() -> String {
    Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

pub fn today_str() -> String {
    today().format("%Y-%m-%d").to_string()
}

pub fn is_date(s: &str) -> bool {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

/// 日期字符串加减 N 天（YYYY-MM-DD 进出）。解析失败按今天算，调用方一般刚校验过。
pub fn day_offset(day: &str, offset: i64) -> String {
    NaiveDate::parse_from_str(day, "%Y-%m-%d")
        .unwrap_or_else(|_| today())
        .checked_add_signed(chrono::Duration::days(offset))
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| day.to_string())
}

pub fn is_time(s: &str) -> bool {
    NaiveTime::parse_from_str(s, "%H:%M").is_ok()
}

/// 本周（周一到周日）的首尾日期。
pub fn week_range(day: NaiveDate, start_sunday: bool) -> (NaiveDate, NaiveDate) {
    let back = if start_sunday {
        day.weekday().num_days_from_sunday() as i64
    } else {
        day.weekday().num_days_from_monday() as i64
    };
    let start = day - chrono::Duration::days(back);
    (start, start + chrono::Duration::days(6))
}

/// 当月的首尾日期。
pub fn month_range(day: NaiveDate) -> (NaiveDate, NaiveDate) {
    let first = NaiveDate::from_ymd_opt(day.year(), day.month(), 1).expect("每月有 1 号");
    let next = if day.month() == 12 {
        NaiveDate::from_ymd_opt(day.year() + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(day.year(), day.month() + 1, 1)
    }
    .expect("下个月存在");
    (first, next - chrono::Duration::days(1))
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
