//! 便签（L 组 / M 组 / N 组）：普通便签和时间轴便签的数据层。
//! 普通便签正文是 HTML（contenteditable 编辑器产出）；时间轴便签的记录在 note_records 表。

use chrono::Local;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::{fail, AppError, AppResult};
use crate::timeutil::{new_id, now_stamp};

pub const KIND_DOC: &str = "doc";
pub const KIND_TIMELINE: &str = "timeline";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub kind: String,
    pub title: String,
    /// doc 便签的 HTML 正文；timeline 便签为空（记录在 note_records）
    pub content: String,
    pub tags: Vec<String>,
    pub pinned: bool,
    pub topmost: bool,
    pub deleted_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    /// 所属便签分组（便签库 N 组）；NULL = 未分组
    pub group_id: Option<String>,
    /// 是否在侧边页签栏显示
    pub show_side: bool,
    /// 是否已归档
    pub archived: bool,
    /// 附件元数据 JSON（L-17）：[{name, size}]
    pub attachments: String,
    /// 隐藏锁：锁上的便签要输密码才能看内容
    pub locked: bool,
}

/// 附件元数据（L-17）
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AttachMeta {
    pub name: String,
    pub size: i64,
}

/// 便签分组（便签库 N 组）
#[derive(serde::Serialize)]
pub struct Group {
    pub id: String,
    pub name: String,
    /// 组内未删除、未归档的便签数
    pub count: i64,
    /// 是否已“生成到侧边”成为分组页签（本次更新）
    pub pinned: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteRecord {
    pub id: String,
    pub note_id: String,
    pub happened_at: String,
    pub content: String,
    pub remind_at: Option<String>,
    pub archived: bool,
}

fn map_note(row: &rusqlite::Row) -> rusqlite::Result<Note> {
    let tag_ids: String = row.get("tag_ids")?;
    Ok(Note {
        id: row.get("id")?,
        kind: row.get("kind")?,
        title: row.get("title")?,
        content: row.get("content")?,
        tags: serde_json::from_str(&tag_ids).unwrap_or_default(),
        pinned: row.get::<_, i64>("pinned")? != 0,
        topmost: row.get::<_, i64>("topmost")? != 0,
        deleted_at: row.get("deleted_at")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        group_id: row.get("group_id")?,
        show_side: row.get::<_, i64>("show_side")? != 0,
        archived: row.get::<_, i64>("archived")? != 0,
        attachments: row.get("attachments")?,
        locked: row.get::<_, i64>("locked")? != 0,
    })
}

const NOTE_COLS: &str = "id, kind, title, content, tag_ids, pinned, topmost, deleted_at, created_at, updated_at, group_id, show_side, archived, attachments, locked";

/// 全部未删除便签，置顶在前、更新时间倒序。
pub fn list(conn: &Connection) -> AppResult<Vec<Note>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {NOTE_COLS} FROM notes WHERE deleted_at IS NULL
         ORDER BY pinned DESC,
                  CASE WHEN pin_order IS NULL THEN 99999999 ELSE pin_order END ASC,
                  updated_at DESC"
    ))?;
    let rows = stmt.query_map([], map_note)?;
    let mut out: Vec<Note> = rows.collect::<Result<_, _>>()?;
    for note in &mut out {
        note.tags = load_tags(conn, &note.id)?;
    }
    Ok(out)
}

fn load_tags(conn: &Connection, note_id: &str) -> AppResult<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT t.name FROM note_tags nt JOIN tags t ON t.id = nt.tag_id
         WHERE nt.note_id = ?1 ORDER BY nt.rowid",
    )?;
    let rows = stmt.query_map(params![note_id], |row| row.get::<_, String>(0))?;
    Ok(rows.flatten().collect())
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Option<Note>> {
    let mut stmt = conn.prepare(&format!("SELECT {NOTE_COLS} FROM notes WHERE id = ?1"))?;
    let mut rows = stmt.query_map(params![id], map_note)?;
    match rows.next() {
        Some(row) => {
            let mut note = row?;
            note.tags = load_tags(conn, &note.id)?;
            Ok(Some(note))
        }
        None => Ok(None),
    }
}

pub fn create(conn: &Connection, kind: &str, title: &str) -> AppResult<Note> {
    if kind != KIND_DOC && kind != KIND_TIMELINE {
        return fail("便签类型不对");
    }
    let now = now_stamp();
    let id = new_id();
    conn.execute(
        "INSERT INTO notes (id, kind, title, content, tag_ids, pinned, pin_order, topmost, created_at, updated_at)
         VALUES (?1, ?2, ?3, '', '[]', 0, (SELECT COALESCE(MAX(pin_order), 0) + 1 FROM notes), 0, ?4, ?4)",
        params![id, kind, title, now],
    )?;
    get(conn, &id)?.ok_or_else(|| AppError::Msg("创建失败".into()))
}

/// 便签改动（L-04 自动保存）：标题、正文、置顶、独立窗口置顶。updated_at 总是刷新。
pub fn update_note(conn: &Connection, id: &str, patch: NotePatch) -> AppResult<Note> {
    let mut note = get(conn, id)?.ok_or_else(|| AppError::Msg("便签不存在".into()))?;
    let now = now_stamp();
    if let Some(title) = patch.title {
        conn.execute("UPDATE notes SET title = ?1 WHERE id = ?2", params![title, id])?;
    }
    if let Some(content) = &patch.content {
        conn.execute("UPDATE notes SET content = ?1 WHERE id = ?2", params![content, id])?;
    }
    if let Some(pinned) = patch.pinned {
        conn.execute("UPDATE notes SET pinned = ?1 WHERE id = ?2", params![pinned as i64, id])?;
    }
    if let Some(topmost) = patch.topmost {
        conn.execute("UPDATE notes SET topmost = ?1 WHERE id = ?2", params![topmost as i64, id])?;
    }
    conn.execute("UPDATE notes SET updated_at = ?1 WHERE id = ?2", params![now, id])?;
    note.updated_at = now;
    Ok(note)
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NotePatch {
    pub title: Option<String>,
    pub content: Option<String>,
    pub pinned: Option<bool>,
    pub topmost: Option<bool>,
}

/// 移到回收站 / 恢复 / 彻底删除
pub fn trash(conn: &Connection, id: &str) -> AppResult<()> {
    let now = now_stamp();
    conn.execute("UPDATE notes SET deleted_at = ?1 WHERE id = ?2", params![now, id])?;
    Ok(())
}

pub fn restore(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("UPDATE notes SET deleted_at = NULL WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn purge(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM notes WHERE id = ?1", params![id])?;
    conn.execute("DELETE FROM note_records WHERE note_id = ?1", params![id])?;
    conn.execute("DELETE FROM note_tags WHERE note_id = ?1", params![id])?;
    Ok(())
}

// ---- 时间轴便签的记录（M 组） ----

pub fn list_records(conn: &Connection, note_id: &str, archived: bool) -> AppResult<Vec<NoteRecord>> {
    let mut stmt = conn.prepare(
        "SELECT id, note_id, happened_at, content, remind_at, archived FROM note_records
         WHERE note_id = ?1 AND archived = ?2 ORDER BY happened_at DESC, created_at DESC",
    )?;
    let rows = stmt.query_map(params![note_id, archived], |row| {
        Ok(NoteRecord {
            id: row.get("id")?,
            note_id: row.get("note_id")?,
            happened_at: row.get("happened_at")?,
            content: row.get("content")?,
            remind_at: row.get("remind_at")?,
            archived: row.get("archived")?,
        })
    })?;
    Ok(rows.flatten().collect())
}

// ---- 时间轴自动归档（本次更新） ----

/// 一条时间轴便签的自动归档规则。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveRule {
    pub note_id: String,
    pub enabled: bool,
    /// 按天 day / 按周 week / 按月 month / 自定义 custom
    pub mode: String,
    pub keep_amount: i64,
    /// 天 day / 周 week / 月 month
    pub keep_unit: String,
    /// 每天 daily / 每周 weekly / 每月 monthly
    pub frequency: String,
    /// HH:mm
    pub exec_time: String,
    /// 最近一次执行落在哪一天（同一天内不重复跑）
    pub last_run_date: Option<String>,
    pub last_run_at: Option<String>,
}

impl Default for ArchiveRule {
    fn default() -> Self {
        Self {
            note_id: String::new(),
            enabled: false,
            mode: String::from("day"),
            keep_amount: 7,
            keep_unit: String::from("day"),
            frequency: String::from("daily"),
            exec_time: String::from("00:10"),
            last_run_date: None,
            last_run_at: None,
        }
    }
}

fn rule_row(row: &rusqlite::Row) -> rusqlite::Result<ArchiveRule> {
    Ok(ArchiveRule {
        note_id: row.get("note_id")?,
        enabled: row.get::<_, i64>("enabled")? != 0,
        mode: row.get("mode")?,
        keep_amount: row.get("keep_amount")?,
        keep_unit: row.get("keep_unit")?,
        frequency: row.get("frequency")?,
        exec_time: row.get("exec_time")?,
        last_run_date: row.get("last_run_date")?,
        last_run_at: row.get("last_run_at")?,
    })
}

pub fn archive_rule_get(conn: &Connection, note_id: &str) -> AppResult<ArchiveRule> {
    let mut stmt = conn.prepare(
        "SELECT note_id, enabled, mode, keep_amount, keep_unit, frequency, exec_time, last_run_date, last_run_at
         FROM timeline_archive_rules WHERE note_id = ?1",
    )?;
    let rule = stmt
        .query_row(params![note_id], rule_row)
        .optional()?
        .unwrap_or_else(|| ArchiveRule { note_id: note_id.to_string(), ..ArchiveRule::default() });
    Ok(rule)
}

pub fn archive_rule_save(conn: &Connection, rule: &ArchiveRule) -> AppResult<()> {
    conn.execute(
        "INSERT INTO timeline_archive_rules
         (note_id, enabled, mode, keep_amount, keep_unit, frequency, exec_time, last_run_date, last_run_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(note_id) DO UPDATE SET
           enabled = ?2, mode = ?3, keep_amount = ?4, keep_unit = ?5,
           frequency = ?6, exec_time = ?7, last_run_date = ?8, last_run_at = ?9",
        params![
            rule.note_id,
            rule.enabled as i64,
            rule.mode,
            rule.keep_amount,
            rule.keep_unit,
            rule.frequency,
            rule.exec_time,
            rule.last_run_date,
            rule.last_run_at,
        ],
    )?;
    Ok(())
}

/// keep_unit 折算成天数。
fn unit_days(unit: &str) -> i64 {
    match unit {
        "week" => 7,
        "month" => 30,
        _ => 1,
    }
}

/// 执行一条便签的自动归档：把截止日期之前的记录标记归档（今天的、带提醒的保留）。
/// 返回本次归档的条数。
pub fn archive_run_note(conn: &Connection, rule: &ArchiveRule) -> AppResult<usize> {
    use chrono::Datelike;
    let today = Local::now().date_naive();
    let keep = rule.keep_amount.max(1) * unit_days(&rule.keep_unit);
    let cutoff = today - chrono::Duration::days(keep);
    let cutoff = cutoff.format("%Y-%m-%d").to_string();
    let today = today.format("%Y-%m-%d").to_string();
    let archived = conn.execute(
        "UPDATE note_records SET archived = 1
         WHERE note_id = ?1 AND archived = 0
           AND substr(happened_at, 1, 10) < ?2
           AND substr(happened_at, 1, 10) < ?3
           AND remind_at IS NULL",
        params![rule.note_id, &cutoff, &today],
    )?;
    let now = crate::timeutil::now_stamp();
    let run_date = &now[..10];
    conn.execute(
        "UPDATE timeline_archive_rules SET last_run_date = ?1, last_run_at = ?2 WHERE note_id = ?3",
        params![run_date, &now, rule.note_id],
    )?;
    Ok(archived)
}

/// 巡检：把到点该跑的规则都跑一遍（前端/后台定时调用；启动后首次调用即“补做”）。
/// 返回 (便签数, 归档条数)。
pub fn archive_tick(conn: &Connection) -> AppResult<(usize, usize)> {
    use chrono::Datelike;
    let now = Local::now();
    let today = now.format("%Y-%m-%d").to_string();
    let hhmm = now.format("%H:%M").to_string();
    let iso_week = i64::from(now.iso_week().year()) * 100 + i64::from(now.iso_week().week());
    let month = format!("{:04}{:02}", now.year(), now.month());
    let mut stmt = conn.prepare(
        "SELECT note_id, mode, keep_amount, keep_unit, frequency, exec_time, last_run_date, last_run_at
         FROM timeline_archive_rules WHERE enabled = 1",
    )?;
    let rules = stmt
        .query_map([], rule_row)?
        .collect::<Result<Vec<_>, _>>()?;
    let mut notes = 0;
    let mut total = 0;
    for mut rule in rules {
        // 频率判重：天=今天没跑过；周=本周没跑过；月=本月没跑过
        let due = match rule.frequency.as_str() {
            "weekly" => {
                let last = rule.last_run_date.as_deref().map(|d| {
                    let parsed = chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d");
                    parsed.map(|d| i64::from(d.year()) * 100 + i64::from(d.iso_week().week())).unwrap_or(0)
                }).unwrap_or(0);
                last != iso_week
            }
            "monthly" => {
                let last = rule.last_run_date.as_deref().map(|d| {
                    let parsed = chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d");
                    parsed.map(|d| format!("{:04}{:02}", d.year(), d.month())).unwrap_or_default()
                }).unwrap_or_default();
                last != month
            }
            _ => rule.last_run_date.as_deref() != Some(today.as_str()),
        };
        if !due {
            continue;
        }
        // 到了执行时间（或已过点）才跑；catch-up 靠这里天然覆盖
        if rule.exec_time > hhmm {
            continue;
        }
        let n = archive_run_note(conn, &rule)?;
        notes += 1;
        total += n;
    }
    Ok((notes, total))
}

// ---- 时间轴记录的关联（本次更新）：记录 ↔ 待办/便签 ----

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordLink {
    pub record_id: String,
    /// todo | note
    pub target_type: String,
    pub target_id: String,
    /// 目标标题（待办标题/便签名，方便前端直接显示）
    pub title: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordLinkInput {
    pub target_type: String,
    pub target_id: String,
}

/// 一条便签下全部记录的关联（带目标标题）。
pub fn record_links_for_note(conn: &Connection, note_id: &str) -> AppResult<Vec<RecordLink>> {
    let mut out: Vec<RecordLink> = Vec::new();
    // 待办关联
    let mut stmt = conn.prepare(
        "SELECT l.record_id, l.target_id, COALESCE(t.title, '') FROM note_record_links l
         JOIN todos t ON t.id = l.target_id
         WHERE l.target_type = 'todo'
           AND EXISTS (SELECT 1 FROM note_records r WHERE r.id = l.record_id AND r.note_id = ?1)",
    )?;
    let rows = stmt.query_map(params![note_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?))
    })?;
    for r in rows.flatten() {
        out.push(RecordLink { record_id: r.0, target_type: String::from("todo"), target_id: r.1, title: r.2 });
    }
    // 便签关联
    let mut stmt = conn.prepare(
        "SELECT l.record_id, l.target_id, COALESCE(n.title, '') FROM note_record_links l
         JOIN notes n ON n.id = l.target_id
         WHERE l.target_type = 'note'
           AND EXISTS (SELECT 1 FROM note_records r WHERE r.id = l.record_id AND r.note_id = ?1)",
    )?;
    let rows = stmt.query_map(params![note_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?))
    })?;
    for r in rows.flatten() {
        out.push(RecordLink { record_id: r.0, target_type: String::from("note"), target_id: r.1, title: r.2 });
    }
    Ok(out)
}

/// 覆盖式保存一条记录的关联。
pub fn record_links_set(conn: &Connection, record_id: &str, links: &[RecordLinkInput]) -> AppResult<()> {
    conn.execute("DELETE FROM note_record_links WHERE record_id = ?1", params![record_id])?;
    let now = crate::timeutil::now_stamp();
    for link in links {
        conn.execute(
            "INSERT OR IGNORE INTO note_record_links (record_id, target_type, target_id, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![record_id, link.target_type, link.target_id, now],
        )?;
    }
    Ok(())
}

/// 归档/恢复一条时间轴记录（本次更新）。
pub fn set_record_archived(conn: &Connection, note_id: &str, record_id: &str, archived: bool) -> AppResult<()> {
    conn.execute(
        "UPDATE note_records SET archived = ?1 WHERE id = ?2 AND note_id = ?3",
        params![archived, record_id, note_id],
    )?;
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordInput {
    pub happened_at: String,
    pub content: String,
    pub remind_at: Option<String>,
}

pub fn add_record(conn: &Connection, note_id: &str, input: &RecordInput) -> AppResult<NoteRecord> {
    let note = get(conn, note_id)?.ok_or_else(|| AppError::Msg("便签不存在".into()))?;
    if note.kind != KIND_TIMELINE {
        return fail("只有时间轴便签能添加记录");
    }
    let id = new_id();
    let now = now_stamp();
    conn.execute(
        "INSERT INTO note_records (id, note_id, happened_at, content, remind_at, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, note_id, input.happened_at, input.content, input.remind_at, now],
    )?;
    conn.execute("UPDATE notes SET updated_at = ?1 WHERE id = ?2", params![now, note_id])?;
    let mut stmt = conn.prepare("SELECT id, note_id, happened_at, content, remind_at, archived FROM note_records WHERE id = ?1")?;
    let rec = stmt
        .query_row(params![id], |row| {
            Ok(NoteRecord {
                id: row.get("id")?,
                note_id: row.get("note_id")?,
                happened_at: row.get("happened_at")?,
                content: row.get("content")?,
                remind_at: row.get("remind_at")?,
                archived: row.get("archived")?,
            })
        })
        .map_err(|_| AppError::Msg("保存失败".into()))?;
    Ok(rec)
}

pub fn update_record(conn: &Connection, note_id: &str, record_id: &str, input: &RecordInput) -> AppResult<()> {
    conn.execute(
        "UPDATE note_records SET happened_at = ?1, content = ?2, remind_at = ?3 WHERE id = ?4 AND note_id = ?5",
        params![input.happened_at, input.content, input.remind_at, record_id, note_id],
    )?;
    Ok(())
}

pub fn delete_record(conn: &Connection, note_id: &str, record_id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM note_records WHERE id = ?1 AND note_id = ?2", params![record_id, note_id])?;
    Ok(())
}

/// 拖动排序（便签页签）：按传入的先后写 pin_order。
pub fn reorder(conn: &Connection, ids: &[String]) -> AppResult<()> {
    for (index, id) in ids.iter().enumerate() {
        conn.execute(
            "UPDATE notes SET pin_order = ?1 WHERE id = ?2",
            params![(index + 1) as i64, id],
        )?;
    }
    Ok(())
}

/// 便签标签（L-21）
pub fn set_tags(conn: &Connection, note_id: &str, tag_ids: &[String]) -> AppResult<()> {
    conn.execute("DELETE FROM note_tags WHERE note_id = ?1", params![note_id])?;
    for tag_id in tag_ids {
        conn.execute(
            "INSERT OR IGNORE INTO note_tags (note_id, tag_id) VALUES (?1, ?2)",
            params![note_id, tag_id],
        )?;
    }
    Ok(())
}


// ---- 便签库（N 组）：分组、侧边显示、归档 ----

pub fn groups_list(conn: &Connection) -> AppResult<Vec<Group>> {
    let mut stmt = conn.prepare("SELECT id, name, sort_order, created_at, pinned FROM note_groups ORDER BY sort_order ASC, created_at ASC")?;
    let rows = stmt.query_map([], |row| {
        Ok(Group {
            id: row.get("id")?,
            name: row.get("name")?,
            count: 0,
            pinned: row.get::<_, i64>("pinned")? != 0,
        })
    })?;
    let mut out: Vec<Group> = rows.collect::<Result<_, _>>()?;
    // 每组的便签数（未删除、未归档）
    let counts: Vec<(Option<String>, i64)> = {
        let mut stmt = conn.prepare("SELECT group_id, COUNT(*) FROM notes WHERE deleted_at IS NULL AND archived = 0 GROUP BY group_id")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    for g in &mut out {
        g.count = counts.iter().find(|(gid, _)| *gid == Some(g.id.clone())).map(|(_, c)| *c).unwrap_or(0) as i64;
    }
    Ok(out)
}

pub fn group_create(conn: &Connection, name: &str) -> AppResult<Group> {
    let id = new_id();
    conn.execute(
        "INSERT INTO note_groups (id, name, sort_order, created_at) VALUES (?1, ?2, (SELECT COALESCE(MAX(sort_order),0)+1 FROM note_groups), ?3)",
        params![id, name, now_stamp()],
    )?;
    Ok(Group { id, name: name.to_string(), count: 0, pinned: false })
}

pub fn group_rename(conn: &Connection, id: &str, name: &str) -> AppResult<()> {
    conn.execute("UPDATE note_groups SET name = ?1 WHERE id = ?2", params![name, id])?;
    Ok(())
}

/// 分组“生成到侧边”/从侧边收起（本次更新）：分组作为整块出现在页签栏
pub fn group_set_pinned(conn: &Connection, id: &str, pinned: bool) -> AppResult<()> {
    conn.execute("UPDATE note_groups SET pinned = ?1 WHERE id = ?2", params![pinned as i64, id])?;
    Ok(())
}

/// 删分组：组内便签回到未分组，不删便签
pub fn group_delete(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("UPDATE notes SET group_id = NULL WHERE group_id = ?1", params![id])?;
    conn.execute("DELETE FROM note_groups WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn set_group(conn: &Connection, id: &str, group_id: Option<&str>) -> AppResult<()> {
    conn.execute("UPDATE notes SET group_id = ?1 WHERE id = ?2", params![group_id, id])?;
    Ok(())
}

pub fn set_side(conn: &Connection, id: &str, show: bool) -> AppResult<()> {
    conn.execute("UPDATE notes SET show_side = ?1 WHERE id = ?2", params![show as i64, id])?;
    Ok(())
}

pub fn set_archived(conn: &Connection, id: &str, archived: bool) -> AppResult<()> {
    conn.execute("UPDATE notes SET archived = ?1 WHERE id = ?2", params![archived as i64, id])?;
    Ok(())
}

/// 侧边全部显示/收起
pub fn set_side_all(conn: &Connection, show: bool) -> AppResult<()> {
    conn.execute("UPDATE notes SET show_side = ?1 WHERE deleted_at IS NULL", params![show as i64])?;
    Ok(())
}


// ---- L-22 本地历史（每张便签保留最近 48 个版本）----

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: i64,
    pub created_at: String,
    pub content: String,
}

pub fn history_add(conn: &Connection, note_id: &str, content: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO note_history (note_id, content, created_at) VALUES (?1, ?2, ?3)",
        params![note_id, content, now_stamp()],
    )?;
    // 只保留最近 48 个
    conn.execute(
        "DELETE FROM note_history WHERE note_id = ?1 AND id NOT IN
         (SELECT id FROM note_history WHERE note_id = ?1 ORDER BY id DESC LIMIT 48)",
        params![note_id],
    )?;
    Ok(())
}

pub fn history_list(conn: &Connection, note_id: &str) -> AppResult<Vec<HistoryEntry>> {
    let mut stmt = conn.prepare(
        "SELECT id, created_at, content FROM note_history WHERE note_id = ?1 ORDER BY id DESC LIMIT 48",
    )?;
    let rows = stmt.query_map(params![note_id], |row| {
        Ok(HistoryEntry { id: row.get("id")?, created_at: row.get("created_at")?, content: row.get("content")? })
    })?;
    Ok(rows.flatten().collect())
}

pub fn history_restore(conn: &Connection, note_id: &str, hist_id: i64) -> AppResult<()> {
    let content: String = conn
        .query_row("SELECT content FROM note_history WHERE id = ?1 AND note_id = ?2", params![hist_id, note_id], |r| r.get(0))
        .map_err(|_| AppError::Msg("历史版本不存在".into()))?;
    conn.execute(
        "UPDATE notes SET content = ?1, updated_at = ?2 WHERE id = ?3",
        params![content, now_stamp(), note_id],
    )?;
    Ok(())
}

/// 附件元数据 JSON 列的读写
pub fn attachments_of(conn: &Connection, note_id: &str) -> AppResult<Vec<AttachMeta>> {
    let json: String = conn
        .query_row("SELECT attachments FROM notes WHERE id = ?1", params![note_id], |r| r.get(0))
        .map_err(|_| AppError::Msg("便签不存在".into()))?;
    Ok(serde_json::from_str(&json).unwrap_or_default())
}

/// 复制便签（对齐原版右键"复制"）：正文/标签/分组/时间轴记录/记录关联整份拷贝，
/// 标题加"副本"，不上侧边；附件文件由命令层（commands.rs）连目录一起拷。
pub fn duplicate(conn: &Connection, source_id: &str, created_at: &str) -> AppResult<Note> {
    let source = get(conn, source_id)?.ok_or_else(|| AppError::Msg("便签不存在".into()))?;
    let copied_id = new_id();
    let title = if source.title.trim().is_empty() {
        String::from("副本")
    } else {
        format!("{} 副本", source.title.trim())
    };
    conn.execute(
        "INSERT INTO notes (id, kind, title, content, tag_ids, pinned, topmost, group_id, show_side, archived, attachments, locked, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 0, 0, ?6, 0, 0, ?7, 0, ?8, ?8)",
        params![
            copied_id,
            source.kind,
            title,
            source.content,
            serde_json::to_string(&source.tags)?,
            source.group_id,
            source.attachments,
            created_at
        ],
    )?;
    // 复制 note_tags（标签关联在另一张表）
    conn.execute(
        "INSERT OR IGNORE INTO note_tags (note_id, tag_id)
         SELECT ?1, tag_id FROM note_tags WHERE note_id = ?2",
        params![copied_id, source_id],
    )?;
    // 复制时间轴记录（新记录 id），旧的→新的映射留给关联表
    let mut id_map: Vec<(String, String)> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, happened_at, content, remind_at, created_at, archived
             FROM note_records WHERE note_id = ?1 ORDER BY happened_at",
        )?;
        let rows = stmt.query_map(params![source_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, i64>(5)?,
            ))
        })?;
        for row in rows {
            let (old_record_id, happened_at, content, remind_at, record_created, archived) = row?;
            let record_id = new_id(); // timeutil::new_id 函数没被遮蔽，这里安全
            conn.execute(
                "INSERT INTO note_records (id, note_id, happened_at, content, remind_at, created_at, archived)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![record_id, copied_id, happened_at, content, remind_at, record_created, archived],
            )?;
            id_map.push((old_record_id, record_id));
        }
    }
    // 记录的关联映射到新记录 id 上
    for (old_record_id, record_id) in &id_map {
        let mut stmt = conn.prepare(
            "SELECT target_type, target_id, created_at FROM note_record_links WHERE record_id = ?1",
        )?;
        let rows = stmt.query_map(params![old_record_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        let links: Vec<(String, String, String)> = rows.flatten().collect();
        for (target_type, target_id, link_created) in links {
            conn.execute(
                "INSERT OR IGNORE INTO note_record_links (record_id, target_type, target_id, created_at)
                 VALUES (?1, ?2, ?3, ?4)",
                params![record_id, target_type, target_id, link_created],
            )?;
        }
    }
    get(conn, &copied_id)?.ok_or_else(|| AppError::Msg("复制便签失败".into()))
}

/// 隐藏锁：标记/解除某张便签的锁定。
pub fn set_locked(conn: &Connection, note_id: &str, locked: bool) -> AppResult<()> {
    conn.execute(
        "UPDATE notes SET locked = ?1, updated_at = ?2 WHERE id = ?3",
        params![locked as i64, crate::timeutil::now_stamp(), note_id],
    )?;
    Ok(())
}

pub fn attachments_set(conn: &Connection, note_id: &str, list: &[AttachMeta]) -> AppResult<()> {
    let json = serde_json::to_string(list).unwrap_or_else(|_| "[]".into());
    conn.execute("UPDATE notes SET attachments = ?1 WHERE id = ?2", params![json, note_id])?;
    Ok(())
}
