//! 每日日志：从待办收集当天完成/明日计划，日志正文本地存档（一张表按天一行）。

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::timeutil;

/// 收集出来的一行：标题 + 它是怎么进这条日志的。
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectedRow {
    pub title: String,
    /// true 是今日完成，false 是计划
    pub done: bool,
    pub completed_at: Option<String>,
    pub due_date: Option<String>,
}

/// 收集某天（YYYY-MM-DD）的内容：
/// 今日工作内容 = 当天完成的待办（按完成时间）+ 重复待办当天补记的完成实例；
/// 明日工作计划 = 今天和明天安排且未完成的待办（逾期的老账不自动带，保持日志干净）。
pub fn collect(conn: &Connection, day: &str) -> AppResult<Vec<CollectedRow>> {
    let tomorrow = timeutil::day_offset(day, 1);
    let mut rows: Vec<CollectedRow> = Vec::new();

    // 普通完成：完成日在这一天
    let mut stmt = conn.prepare(
        "SELECT title, completed_at FROM todos
         WHERE deleted_at IS NULL AND is_done = 1 AND substr(completed_at, 1, 10) = ?1
         ORDER BY completed_at",
    )?;
    let mut mapped = stmt.query_map(params![day], |row| {
        Ok(CollectedRow {
            title: row.get(0)?,
            done: true,
            completed_at: row.get(1)?,
            due_date: None,
        })
    })?;
    while let Some(row) = mapped.next() {
        rows.push(row?);
    }

    // 重复待办（E-05）：本体不标完成，哪天完成记在 todo_done_dates
    let mut stmt = conn.prepare(
        "SELECT t.title, d.done_at FROM todo_done_dates d
         JOIN todos t ON t.id = d.todo_id
         WHERE d.day = ?1 AND t.deleted_at IS NULL
         ORDER BY d.done_at",
    )?;
    let mut mapped = stmt.query_map(params![day], |row| {
        Ok(CollectedRow {
            title: row.get(0)?,
            done: true,
            completed_at: Some(row.get(1)?),
            due_date: None,
        })
    })?;
    while let Some(row) = mapped.next() {
        rows.push(row?);
    }

    // 完成过的普通待办不再进计划区
    let done_titles: std::collections::HashSet<String> =
        rows.iter().map(|row| row.title.trim().to_string()).collect();

    // 计划：今天没做完的 + 明天安排的（今天的排前面）
    let mut stmt = conn.prepare(
        "SELECT title, due_date FROM todos
         WHERE deleted_at IS NULL AND is_done = 0 AND due_date IN (?1, ?2)
         ORDER BY due_date ASC, priority, created_at",
    )?;
    let mut mapped = stmt.query_map(params![day, tomorrow], |row| {
        Ok(CollectedRow {
            title: row.get(0)?,
            done: false,
            completed_at: None,
            due_date: row.get(1)?,
        })
    })?;
    let mut plan: Vec<CollectedRow> = Vec::new();
    while let Some(row) = mapped.next() {
        let row = row?;
        if done_titles.contains(&row.title.trim().to_string()) {
            continue;
        }
        plan.push(row);
    }
    rows.extend(plan);
    Ok(rows)
}

// ---- 本地存档 ----

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyLogRecord {
    pub day: String,
    pub markdown: String,
    pub feishu_url: Option<String>,
    pub feishu_token: Option<String>,
    pub pushed_at: Option<String>,
    pub updated_at: String,
}

fn row_of(row: &rusqlite::Row<'_>) -> rusqlite::Result<DailyLogRecord> {
    Ok(DailyLogRecord {
        day: row.get(0)?,
        markdown: row.get(1)?,
        feishu_url: row.get(2)?,
        feishu_token: row.get(3)?,
        pushed_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

/// 某天的存档，没有就是 None（当天还没写过）。
pub fn get(conn: &Connection, day: &str) -> AppResult<Option<DailyLogRecord>> {
    let record = conn
        .query_row(
            "SELECT day, markdown, feishu_url, feishu_token, pushed_at, updated_at FROM daily_logs WHERE day = ?1",
            params![day],
            row_of,
        )
        .optional()?;
    Ok(record)
}

/// 保存某天的正文。feishu_* 传 None 表示保持原值不动（编辑保存不该抹掉推送记录）。
pub fn save(
    conn: &Connection,
    day: &str,
    markdown: &str,
    feishu_url: Option<String>,
    feishu_token: Option<String>,
    pushed_at: Option<String>,
) -> AppResult<DailyLogRecord> {
    let existing = get(conn, day)?;
    let record = DailyLogRecord {
        day: day.to_string(),
        markdown: markdown.to_string(),
        feishu_url: feishu_url.or_else(|| existing.as_ref().and_then(|r| r.feishu_url.clone())),
        feishu_token: feishu_token.or_else(|| existing.as_ref().and_then(|r| r.feishu_token.clone())),
        pushed_at: pushed_at.or(existing.as_ref().and_then(|r| r.pushed_at.clone())),
        updated_at: timeutil::now_stamp(),
    };
    conn.execute(
        "INSERT INTO daily_logs (day, markdown, feishu_url, feishu_token, pushed_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(day) DO UPDATE SET
            markdown = excluded.markdown,
            feishu_url = excluded.feishu_url,
            feishu_token = excluded.feishu_token,
            pushed_at = excluded.pushed_at,
            updated_at = excluded.updated_at",
        params![record.day, record.markdown, record.feishu_url, record.feishu_token, record.pushed_at, record.updated_at],
    )?;
    Ok(record)
}

/// 删除某天的存档（不影响已推送的飞书文档）。
pub fn remove(conn: &Connection, day: &str) -> AppResult<()> {
    conn.execute("DELETE FROM daily_logs WHERE day = ?1", params![day])?;
    Ok(())
}

/// 最近写的若干天，新的在前。
pub fn list(conn: &Connection, limit: i64) -> AppResult<Vec<DailyLogRecord>> {
    let mut stmt = conn.prepare(
        "SELECT day, markdown, feishu_url, feishu_token, pushed_at, updated_at
         FROM daily_logs ORDER BY day DESC LIMIT ?1",
    )?;
    let mut mapped = stmt.query_map(params![limit.clamp(1, 200)], row_of)?;
    let mut records = Vec::new();
    while let Some(record) = mapped.next() {
        records.push(record?);
    }
    Ok(records)
}
