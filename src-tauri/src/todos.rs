//! 待办：数据结构、按视图取数、完成规则和回收站（清单 02）。
//!
//! 子任务不单独建表，整棵树以 JSON 存在 `steps_json` 里。

use std::collections::{HashMap, HashSet};

use chrono::Local;
use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension, Row, ToSql};
use serde::{Deserialize, Serialize};

use crate::error::{fail, AppError, AppResult};
use crate::settings::{DateAttribution, OverdueMode, SortMode};
use crate::tags::{self, Tag};
use crate::timeutil::{self, is_date, is_time, new_id, now_stamp, today_str};

/// 标题长度上限。原版的数值要打开对照，先按 200 算。
pub const TITLE_MAX: usize = 200;

/// 0 不设，1 高，2 中，3 低。数值顺序就是“按优先级”排序的顺序。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(i64)]
pub enum Priority {
    #[default]
    None = 0,
    High = 1,
    Medium = 2,
    Low = 3,
}

impl Priority {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::High,
            2 => Self::Medium,
            3 => Self::Low,
            _ => Self::None,
        }
    }

    pub fn as_i64(self) -> i64 {
        self as i64
    }
}

impl Serialize for Priority {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_i64(self.as_i64())
    }
}

impl<'de> Deserialize<'de> for Priority {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self::from_i64(i64::deserialize(deserializer)?))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Step {
    pub id: String,
    pub title: String,
    pub notes: String,
    pub done: bool,
    /// 勾选父待办时被连带勾上的子任务。取消父待办时只还原这些，原本就完成的不动。
    pub auto_done: bool,
    pub due_date: Option<String>,
    pub start_time: Option<String>,
    pub remind_at: Option<String>,
    /// 手动设的进度，0 到 100；没设过是 None
    pub progress: Option<i64>,
    /// 进度显示状态（本次更新）：NULL 自动、0 关闭、1 开启
    pub progress_state: Option<i64>,
    /// 重复规则（本次更新）：标识存库，生成引擎后续版本接入
    pub repeat_rule: Option<String>,
    pub children: Vec<Step>,
}

fn find_step<'a>(steps: &'a mut [Step], id: &str) -> Option<&'a mut Step> {
    for step in steps {
        if step.id == id {
            return Some(step);
        }
        if let Some(found) = find_step(&mut step.children, id) {
            return Some(found);
        }
    }
    None
}

fn all_done(steps: &[Step]) -> bool {
    steps.iter().all(|s| s.done && all_done(&s.children))
}

/// 给没有编号、或者编号跟别人重复的子任务补上编号。界面靠编号找到具体是哪一条子任务。
fn assign_ids(steps: &mut [Step], seen: &mut HashSet<String>) {
    for step in steps {
        if step.id.is_empty() || seen.contains(&step.id) {
            step.id = new_id();
        }
        seen.insert(step.id.clone());
        assign_ids(&mut step.children, seen);
    }
}

/// 把整棵子任务树设为同一个完成状态；`mark_auto` 时记下这次被连带勾上的。
fn set_all(steps: &mut [Step], done: bool, mark_auto: bool) {
    for step in steps {
        if done && mark_auto && !step.done {
            step.auto_done = true;
        }
        step.done = done;
        set_all(&mut step.children, done, mark_auto);
    }
}

fn revert_auto(steps: &mut [Step]) {
    for step in steps {
        if step.auto_done {
            step.done = false;
            step.auto_done = false;
        }
        revert_auto(&mut step.children);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Todo {
    pub id: String,
    pub title: String,
    pub notes: String,
    pub done: bool,
    pub created_at: String,
    pub updated_at: String,
    /// 完成时间。待安排的事项完成后按它归到当天（TD-15）。
    pub completed_at: Option<String>,
    pub due_date: Option<String>,
    /// 跨日待办的结束日期（TD-21）
    pub due_end_date: Option<String>,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    pub remind_at: Option<String>,
    pub priority: Priority,
    pub list_id: Option<String>,
    /// 所属清单的名称，取数时带出来，不入库。
    pub list_name: Option<String>,
    pub pinned: bool,
    pub pin_order: i64,
    /// 越大越靠前。默认的“添加倒序”就靠它。
    pub sort_order: i64,
    /// 手动设的进度，0 到 100；没设过是 None。
    pub progress: Option<i64>,
    /// 进度显示状态（本次更新）：NULL 自动、0 关闭、1 开启
    pub progress_state: Option<i64>,
    /// 重复规则（本次更新）：标识存库，生成引擎后续版本接入
    pub repeat_rule: Option<String>,
    pub steps: Vec<Step>,
    pub tags: Vec<Tag>,
    /// 不为空表示在回收站里。
    pub deleted_at: Option<String>,
}

/// 新建待办时可以带的字段。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TodoInput {
    pub title: String,
    pub notes: String,
    pub due_date: Option<String>,
    pub due_end_date: Option<String>,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    pub remind_at: Option<String>,
    pub priority: Priority,
    pub list_id: Option<String>,
    pub progress: Option<i64>,
    pub steps: Vec<Step>,
    pub tag_ids: Vec<String>,
    /// 重复规则（E-05）：创建时就带上，四象限/日历的快速添加也能一步建重复待办
    pub repeat_rule: Option<String>,
}

/// 对已有待办的改动。没提到的字段不动；写成 null 表示清空。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TodoPatch {
    #[serde(deserialize_with = "double_option")]
    pub title: Option<Option<String>>,
    #[serde(deserialize_with = "double_option")]
    pub notes: Option<Option<String>>,
    #[serde(deserialize_with = "double_option")]
    pub due_date: Option<Option<String>>,
    #[serde(deserialize_with = "double_option")]
    pub due_end_date: Option<Option<String>>,
    #[serde(deserialize_with = "double_option")]
    pub start_time: Option<Option<String>>,
    #[serde(deserialize_with = "double_option")]
    pub end_time: Option<Option<String>>,
    #[serde(deserialize_with = "double_option")]
    pub remind_at: Option<Option<String>>,
    #[serde(deserialize_with = "double_option")]
    pub priority: Option<Option<Priority>>,
    #[serde(deserialize_with = "double_option")]
    pub progress: Option<Option<i64>>,
    #[serde(deserialize_with = "double_option")]
    pub progress_state: Option<Option<i64>>,
    #[serde(deserialize_with = "double_option")]
    pub repeat_rule: Option<Option<String>>,
    #[serde(deserialize_with = "double_option")]
    pub list_id: Option<Option<String>>,
    #[serde(deserialize_with = "double_option")]
    pub steps: Option<Option<Vec<Step>>>,
    #[serde(deserialize_with = "double_option")]
    pub tag_ids: Option<Option<Vec<String>>>,
}

/// 区分“没提这个字段”和“这个字段清空”。
fn double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Ok(Some(Option::<T>::deserialize(deserializer)?))
}

const COLUMNS: &str = "t.id, t.title, t.notes, t.is_done, t.created_at, t.updated_at, t.completed_at, \
     t.due_date, t.due_end_date, t.start_time, t.end_time, t.remind_at, t.priority, t.list_id, \
     t.is_pinned, t.pin_order, t.sort_order, t.progress, t.steps_json, t.deleted_at, t.progress_state, t.repeat_rule";

const ORDER: &str = "ORDER BY t.is_pinned DESC, t.pin_order ASC, t.sort_order DESC, t.created_at DESC, t.id ASC";

fn row_to_todo(row: &Row) -> rusqlite::Result<Todo> {
    let steps_json: String = row.get(18)?;
    Ok(Todo {
        id: row.get(0)?,
        title: row.get(1)?,
        notes: row.get(2)?,
        done: row.get::<_, i64>(3)? != 0,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
        completed_at: row.get(6)?,
        due_date: row.get(7)?,
        due_end_date: row.get(8)?,
        start_time: row.get(9)?,
        end_time: row.get(10)?,
        remind_at: row.get(11)?,
        priority: Priority::from_i64(row.get(12)?),
        list_id: row.get(13)?,
        list_name: None,
        pinned: row.get::<_, i64>(14)? != 0,
        pin_order: row.get(15)?,
        sort_order: row.get(16)?,
        progress: row.get(17)?,
        steps: serde_json::from_str(&steps_json).unwrap_or_default(),
        tags: Vec::new(),
        deleted_at: row.get(19)?,
        progress_state: row.get(20)?,
        repeat_rule: row.get(21)?,
    })
}

/// 给一批待办补上标签和清单名称。
fn attach(conn: &Connection, todos: &mut [Todo]) -> AppResult<()> {
    if todos.is_empty() {
        return Ok(());
    }
    let mut tags_of: HashMap<String, Vec<Tag>> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT tt.todo_id, g.id, g.name, g.color, g.sort_order
         FROM todo_tags tt JOIN tags g ON g.id = tt.tag_id
         ORDER BY g.sort_order, g.name",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            Tag { id: row.get(1)?, name: row.get(2)?, color: row.get(3)?, sort_order: row.get(4)? },
        ))
    })?;
    for row in rows {
        let (todo_id, tag) = row?;
        tags_of.entry(todo_id).or_default().push(tag);
    }

    let mut names: HashMap<String, String> = HashMap::new();
    let mut stmt = conn.prepare("SELECT id, name FROM lists")?;
    let rows = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?;
    for row in rows {
        let (id, name) = row?;
        names.insert(id, name);
    }

    for todo in todos {
        todo.tags = tags_of.remove(&todo.id).unwrap_or_default();
        todo.list_name = todo.list_id.as_ref().and_then(|id| names.get(id).cloned());
    }
    Ok(())
}

fn query(conn: &Connection, where_sql: &str, args: &[&dyn ToSql]) -> AppResult<Vec<Todo>> {
    query_ord(conn, where_sql, args, ORDER)
}

/// 同 query，但排序子句由调用方给（F-04 的四种排序方式）。
fn query_ord(conn: &Connection, where_sql: &str, args: &[&dyn ToSql], order: &str) -> AppResult<Vec<Todo>> {
    let sql = format!("SELECT {COLUMNS} FROM todos t WHERE {where_sql} {order}");
    let mut stmt = conn.prepare(&sql)?;
    let mut todos = stmt.query_map(args, row_to_todo)?.collect::<rusqlite::Result<Vec<_>>>()?;
    attach(conn, &mut todos)?;
    Ok(todos)
}

/// 按排序方式拼 ORDER BY（F-04）。置顶的永远在前（组内按固定顺序）；
/// 前端把未完成/已完成分成两段显示，所以完成状态不用参与排序，只需要每段内部有序。
/// - 倒排（默认）：手动顺序新的在前。正排：按添加时间从早到晚。
/// - 优先级：高、中、低、无，同级保持手动顺序。
/// - 安排时间：逾期先看（按截止时间从早到晚），再到跨日进行中、当天定时，全天在后；
///   日期类视图先按日期。已完成的按完成时间排。
fn order_clause(mode: SortMode, view: &str, today: &str) -> String {
    const HEAD: &str = "ORDER BY t.is_pinned DESC, t.pin_order ASC, ";
    match mode {
        SortMode::AddedDesc => format!("{HEAD}{ORDER_TAIL}"),
        // 同一秒创建的待办 created_at 相同，按创建时的序号兜底，顺序才稳定
        SortMode::AddedAsc => format!("{HEAD}t.created_at ASC, t.sort_order ASC, t.id ASC"),
        SortMode::Priority => format!(
            "{HEAD}CASE t.priority WHEN 1 THEN 0 WHEN 2 THEN 1 WHEN 3 THEN 2 ELSE 3 END ASC, {ORDER_TAIL}"
        ),
        SortMode::Due => {
            // 今天：逾期（按截止时间从早到晚）→ 跨日进行中 → 当天定时 → 当天全天 → 无日期。
            // 其余视图“先按日期”，同一天里定时的在前、全天在后。
            let rank = if view == "today" {
                format!(
                    "CASE
                        WHEN t.due_date IS NULL THEN 4
                        WHEN COALESCE(t.due_end_date, t.due_date) < '{today}' THEN 0
                        WHEN t.due_date < '{today}' THEN 1
                        WHEN t.start_time IS NOT NULL THEN 2
                        ELSE 3
                    END"
                )
            } else {
                "CASE WHEN t.due_date IS NULL THEN 1 ELSE 0 END".to_string()
            };
            // 逾期按原截止时间算先后，其余视图按安排日期
            let due_key = if view == "today" {
                "COALESCE(t.due_end_date, t.due_date)"
            } else {
                "t.due_date"
            };
            // 定时在前、全天在后：SQLite 里 NULL 排在最前面，所以先按“有没有时间”分
            format!(
                "{HEAD}
                CASE WHEN t.is_done = 1 THEN 5 ELSE {rank} END ASC,
                CASE WHEN t.is_done = 1 THEN t.completed_at ELSE {due_key} END ASC,
                CASE WHEN t.is_done = 1 THEN 0 ELSE t.start_time IS NULL END ASC,
                CASE WHEN t.is_done = 1 THEN NULL ELSE t.start_time END ASC,
                {ORDER_TAIL}"
            )
        }
        // 按截止时间（本次更新）：时间段按结束时间算截止，只有开始时间的按开始时间；
        // 同一天里定时的在前、全天在后；没安排日期的最后。
        SortMode::Deadline => {
            format!(
                "{HEAD}
                CASE WHEN t.is_done = 1 THEN 5 ELSE CASE WHEN t.due_date IS NULL THEN 1 ELSE 0 END END ASC,
                CASE WHEN t.is_done = 1 THEN t.completed_at ELSE t.due_date END ASC,
                CASE WHEN t.is_done = 1 THEN 0
                     ELSE COALESCE(NULLIF(t.end_time, ''), NULLIF(t.start_time, '')) IS NULL END ASC,
                CASE WHEN t.is_done = 1 THEN NULL
                     ELSE COALESCE(NULLIF(t.end_time, ''), NULLIF(t.start_time, '')) END ASC,
                {ORDER_TAIL}"
            )
        }
    }
}

/// 默认（倒排）的组内顺序：手动顺序新的在前。
const ORDER_TAIL: &str = "t.sort_order DESC, t.created_at DESC, t.id ASC";

pub fn get(conn: &Connection, id: &str) -> AppResult<Option<Todo>> {
    Ok(query(conn, "t.id = ?1", &[&id])?.into_iter().next())
}

/// “每天询问”弹窗要列的任务（F-06）：逾期未完成、用户没有明确保留的。
pub fn overdue_ask_list(conn: &Connection) -> AppResult<Vec<Todo>> {
    let today = today_str();
    query(
        conn,
        "t.deleted_at IS NULL AND t.is_done = 0 AND t.due_date IS NOT NULL
            AND COALESCE(t.due_end_date, t.due_date) < ?1 AND t.overdue_kept = 0",
        &[&today],
    )
}

/// 用户在弹窗里明确保留的任务不再每天问；重新改期后恢复询问（update 里清标记）。
pub fn set_overdue_kept(conn: &Connection, id: &str, kept: bool) -> AppResult<()> {
    conn.execute("UPDATE todos SET overdue_kept = ?1 WHERE id = ?2", params![kept as i64, id])?;
    Ok(())
}

/// 消息中心/提醒弹窗的一条（本次更新：含子任务的提醒）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemindItem {
    pub todo_id: String,
    /// Some = 子任务的提醒
    pub step_id: Option<String>,
    pub title: String,
    pub remind_at: String,
    /// 时间轴记录的提醒（本次更新）：todo_id 放的是便签 id，这里再带记录 id 和便签 id
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_id: Option<String>,
}

/// 提醒时刻归一到「YYYY-MM-DD HH:mm」再比较（生成端格式不一）。
fn norm_minute(at: &str) -> String {
    let mut t = at.to_string();
    if t.len() >= 16 {
        t = t[..16].to_string();
    }
    t.replace('T', " ")
}

/// 这一串时刻的提醒是否已经被处理过（键和 due_reminders 的拼法一致）。
fn reminder_logged(conn: &Connection, todo_id: &str, remind_at: &str) -> bool {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM reminder_log WHERE todo_id = ?1 AND remind_at = ?2)",
        params![todo_id, remind_at],
        |row| row.get(0),
    )
    .unwrap_or(false)
}

/// 递归收集一条待办里到点的子任务提醒。
/// 子任务的提醒日志键为「todo_id::step_id」，避免和顶层提醒、同时刻的其他子任务互相干扰。
fn collect_step_reminders(
    conn: &Connection,
    todo_id: &str,
    steps: &[Step],
    now: &str,
    out: &mut Vec<RemindItem>,
) {
    for s in steps {
        if let Some(at) = &s.remind_at {
            let at_n = norm_minute(at);
            if at_n.as_str() <= now {
                let key = format!("{}::{}", todo_id, s.id);
                let handled: bool = conn
                    .query_row(
                        "SELECT EXISTS (SELECT 1 FROM reminder_log r WHERE r.todo_id = ?1 AND r.remind_at = ?2)",
                        params![key, at_n],
                        |row| row.get(0),
                    )
                    .unwrap_or(false);
                if !handled {
                    out.push(RemindItem {
                        todo_id: todo_id.to_string(),
                        step_id: Some(s.id.clone()),
                        title: s.title.clone(),
                        remind_at: at_n,
                        note_id: None,
                        record_id: None,
                    });
                }
            }
        }
        collect_step_reminders(conn, todo_id, &s.children, now, out);
    }
}

/// 到点还没处理的提醒（B-05 消息中心）。启动或打开面板时都能查到错过没投递的。
/// remind_at 可能带秒、用 T 分隔（后端生成）或空格到分（前端生成），统一裁到分再比较。
/// 本次更新：子任务的提醒（存于 steps_json）也会被收集。
pub fn due_reminders(conn: &Connection) -> AppResult<Vec<RemindItem>> {
    let now = norm_minute(&Local::now().format("%Y-%m-%d %H:%M").to_string());
    let mut out: Vec<RemindItem> = Vec::new();

    // 顶层待办的提醒（非重复；重复待办单独按天拼键，见下面一块）
    let rows = query(
        conn,
        "t.deleted_at IS NULL AND t.is_done = 0 AND t.remind_at IS NOT NULL
            AND IFNULL(t.repeat_rule, '') = ''
            AND replace(substr(t.remind_at, 1, 16), 'T', ' ') <= ?1
            AND NOT EXISTS (SELECT 1 FROM reminder_log r WHERE r.todo_id = t.id AND r.remind_at = t.remind_at)",
        &[&now],
    )?;
    for t in rows {
        let at = t.remind_at.clone().unwrap_or_default();
        out.push(RemindItem {
            todo_id: t.id.clone(),
            step_id: None,
            title: t.title.clone(),
            remind_at: norm_minute(&at),
            note_id: None,
            record_id: None,
        });
    }

    // 重复待办的提醒（本次修复）。
    // 之前的做法：本体行上存一串 remind_at，处理过一次（忽略/再提醒/完成某天）就把这串
    // 时刻记进 reminder_log，本体从此被压制——之后每天的实例界面上照样显示提醒时间，
    // 实际却永远不再提醒（「到时间不会提醒」的主因）。
    // 现在改成按「今天的出现」现场拼键：今天按规则出现、没完成、没跳过，
    // 就用「今天 + 提醒时刻」当提醒键，处理日志也按这个键记，只压当天，明天是新键。
    let today = Local::now().format("%Y-%m-%d").to_string();
    let today_d = NaiveDate::parse_from_str(&today, "%Y-%m-%d").ok();
    let mut rep_stmt = conn.prepare(
        "SELECT id, title, remind_at, repeat_rule, due_date FROM todos
         WHERE deleted_at IS NULL AND is_done = 0 AND remind_at IS NOT NULL
           AND IFNULL(repeat_rule, '') <> ''",
    )?;
    let rep_rows = rep_stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    drop(rep_stmt);
    for (id, title, remind_at, rule, base_due) in rep_rows {
        let at_n = norm_minute(&remind_at);
        if at_n.len() < 16 {
            continue;
        }
        let date_part = &at_n[..10];
        let time_part = &at_n[11..16];
        // 提醒定在了将来的某天：只在那一天准点提醒（一次性预告）
        if date_part > today.as_str() {
            if at_n.as_str() <= now.as_str() && !reminder_logged(conn, &id, &at_n) {
                out.push(RemindItem {
                    todo_id: id,
                    step_id: None,
                    title,
                    remind_at: at_n,
                    note_id: None,
                    record_id: None,
                });
            }
            continue;
        }
        // 按今天这次出现拼键（Some = base/今天解析失败就不提醒，和展开逻辑一致）
        let (Some(base), Some(day)) = (
            base_due.as_deref().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()),
            today_d,
        ) else {
            continue;
        };
        if !crate::repeat::occurs_on(&rule, base, day) {
            continue;
        }
        let done_today = conn
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM todo_done_dates WHERE todo_id = ?1 AND day = ?2)",
                params![id, today],
                |row| row.get(0),
            )
            .unwrap_or(false);
        if done_today {
            continue;
        }
        let skip_today = conn
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM todo_skip_dates WHERE todo_id = ?1 AND day = ?2)",
                params![id, today],
                |row| row.get(0),
            )
            .unwrap_or(false);
        if skip_today {
            continue;
        }
        let composed = format!("{} {}", today, time_part);
        if composed.as_str() <= now.as_str() && !reminder_logged(conn, &id, &composed) {
            out.push(RemindItem {
                todo_id: id,
                step_id: None,
                title,
                remind_at: composed,
                note_id: None,
                record_id: None,
            });
        }
    }

    // 子任务的提醒：扫 steps_json（本次更新）
    let sql = "SELECT id, steps_json FROM todos WHERE deleted_at IS NULL AND is_done = 0 AND steps_json LIKE '%remind_at%'";
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt
        .query_map([], |row| {
            let id: String = row.get(0)?;
            let json: String = row.get(1)?;
            Ok((id, json))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for (id, json) in rows {
        if let Ok(steps) = serde_json::from_str::<Vec<Step>>(&json) {
            collect_step_reminders(conn, &id, &steps, &now, &mut out);
        }
    }
    // 时间轴记录的提醒（本次更新）：remind_at 到点的记录也进提醒列表；
    // todo_id 里放便签 id，record_id/note_id 让前端知道这是条记录、好跳到便签。
    let mut rec_stmt = conn.prepare(
        "SELECT r.id, r.note_id, r.remind_at, r.content FROM note_records r
         WHERE r.remind_at IS NOT NULL
           AND replace(substr(r.remind_at, 1, 16), 'T', ' ') <= ?1
           AND NOT EXISTS (SELECT 1 FROM reminder_log lg WHERE lg.todo_id = r.id AND lg.remind_at = r.remind_at)
           AND EXISTS (SELECT 1 FROM notes n WHERE n.id = r.note_id AND n.deleted_at IS NULL)",
    )?;
    let rec_rows = rec_stmt.query_map(params![&now], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
        ))
    })?;
    for rec in rec_rows {
        let (record_id, note_id, at, content) = rec?;
        out.push(RemindItem {
            todo_id: note_id.clone(),
            step_id: None,
            title: content,
            remind_at: norm_minute(&at),
            note_id: Some(note_id),
            record_id: Some(record_id),
        });
    }
    Ok(out)
}

/// 记一条提醒已处理（忽略、再提醒、完成之后都不再回到列表）。
pub fn log_reminder(conn: &Connection, id: &str, remind_at: &str) -> AppResult<()> {
    conn.execute(
        "INSERT OR IGNORE INTO reminder_log (todo_id, remind_at, handled_at) VALUES (?1, ?2, ?3)",
        params![id, remind_at, now_stamp()],
    )?;
    Ok(())
}

/// “再提醒”：这一条记成已处理，把待办上的提醒时间改到新的时刻。
pub fn snooze_reminder(conn: &Connection, id: &str, next_at: &str) -> AppResult<()> {
    snooze_reminder_for(conn, id, None, next_at, None)
}

/// 时间轴记录提醒的“再提醒”：旧的记成已处理，把记录上的提醒时刻挪到新的时刻。
pub fn snooze_record(conn: &Connection, record_id: &str, next_at: &str) -> AppResult<()> {
    let remind_at: Option<String> = conn
        .query_row(
            "SELECT remind_at FROM note_records WHERE id = ?1",
            params![record_id],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
    if let Some(at) = remind_at {
        log_reminder(conn, record_id, &at)?;
    }
    conn.execute(
        "UPDATE note_records SET remind_at = ?1 WHERE id = ?2",
        params![next_at, record_id],
    )?;
    Ok(())
}

/// 完整版（本次更新）：step_id 为空是顶层待办；有值则把该子任务的提醒时刻挪到新的时刻。
/// orig_at 是前端带回来的「正在提醒的那条时刻」：重复待办弹的是按天拼出来的时刻
/// （见 due_reminders），和本体行上存的可能不一样，记处理日志要按它记才能对上。
pub fn snooze_reminder_for(conn: &Connection, id: &str, step_id: Option<&str>, next_at: &str, orig_at: Option<&str>) -> AppResult<()> {
    match step_id {
        None => {
            match orig_at {
                Some(at) => log_reminder(conn, id, at)?,
                None => {
                    let remind_at: Option<String> = conn
                        .query_row("SELECT remind_at FROM todos WHERE id = ?1", params![id], |row| row.get(0))
                        .optional()?
                        .flatten();
                    if let Some(at) = remind_at {
                        log_reminder(conn, id, &at)?;
                    }
                }
            }
            conn.execute(
                "UPDATE todos SET remind_at = ?1, updated_at = ?2 WHERE id = ?3",
                params![next_at, now_stamp(), id],
            )?;
            Ok(())
        }
        Some(sid) => {
            // 子任务：把 steps_json 里对应子任务的 remind_at 改到新时刻，旧的记成已处理
            let key = format!("{}::{}", id, sid);
            let json: String = conn
                .query_row("SELECT steps_json FROM todos WHERE id = ?1", params![id], |row| row.get(0))
                .optional()?
                .unwrap_or_else(|| "[]".into());
            let mut steps: Vec<Step> = serde_json::from_str(&json).unwrap_or_default();
            fn walk(steps: &mut Vec<Step>, id: &str, at: &str) -> bool {
                for s in steps.iter_mut() {
                    if s.id == id {
                        s.remind_at = Some(at.to_string());
                        return true;
                    }
                    if walk(&mut s.children, id, at) {
                        return true;
                    }
                }
                false
            }
            if !walk(&mut steps, sid, next_at) {
                return Ok(());
            }
            log_reminder(conn, &key, &next_at)?;
            conn.execute(
                "UPDATE todos SET steps_json = ?1 WHERE id = ?2",
                params![serde_json::to_string(&steps)?, id],
            )?;
            Ok(())
        }
    }
}

/// 五个入口和回收站看到的待办（TD-01）。
///
/// - today：今天到期或逾期未完成的，加上这段时间完成的（按日期归属，F-08）。
/// - week / month：这段时间内到期或跨日进行中未完成的，加上这段时间完成的。
/// - unscheduled：没有安排日期、还没完成的。
/// 清单上“在日期列表中显示”关掉的（K-02），它的待办不进日期类视图，只在清单里看。
pub fn list_by_view(
    conn: &Connection,
    view: &str,
    arg: Option<&str>,
    options: &ViewOptions,
) -> AppResult<Vec<Todo>> {
    let today = today_str();
    let order = order_clause(options.sort, view, &today);
    let none: &[&dyn ToSql] = &[];
    // 清单上“在日期列表中显示”关掉的，它的待办不进日期类视图；没归清单的照常显示
    let hide_unlisted = "AND (t.list_id IS NULL OR EXISTS (SELECT 1 FROM lists l WHERE l.id = t.list_id AND l.show_in_dates <> 0))";
    match view {
        "today" => {
            let due = if options.overdue == OverdueMode::Hide { "t.due_date = ?1" } else { "t.due_date <= ?1" };
            let done = if options.attribution == DateAttribution::Work {
                "(t.is_done = 1 AND substr(t.completed_at, 1, 10) = ?1)".to_string()
            } else {
                "(t.is_done = 1 AND (
                    (substr(t.completed_at, 1, 10) = ?1 AND COALESCE(t.due_end_date, t.due_date) >= ?1)
                    OR (t.due_date IS NOT NULL
                        AND COALESCE(t.due_end_date, t.due_date) < substr(t.completed_at, 1, 10)
                        AND t.due_date <= ?1 AND ?1 <= COALESCE(t.due_end_date, t.due_date))
                ))"
                .to_string()
            };
            let step_today = STEP_DATE_IN_RANGE
                .replace("{end}", "?1")
                .replace("{start}", "?1");
            let sql = format!(
                "t.deleted_at IS NULL AND (
                    (t.is_done = 0 AND ({due} {step_today}) AND (t.due_end_date IS NULL OR t.due_end_date >= ?1))
                    OR {done}
                ) {hide_unlisted}",
                due = due,
                step_today = step_today
            );
            query_ord(conn, &sql, &[&today], &order)
                .and_then(|list| expand_repeats(conn, list, &today, &today, options.sort, "today", &today))
        }
        "week" | "month" => {
            let day = timeutil::today();
            let (start, end) = if view == "week" {
                timeutil::week_range(day, options.week_start_sunday)
            } else {
                timeutil::month_range(day)
            };
            let (start, end) = (start.format("%Y-%m-%d").to_string(), end.format("%Y-%m-%d").to_string());
            let done = done_in_range(options.attribution);
            let step_range = STEP_DATE_IN_RANGE
                .replace("{end}", "?2")
                .replace("{start}", "?1");
            query_ord(
                conn,
                &format!(
                    "t.deleted_at IS NULL AND (
                        (t.is_done = 0 AND (t.due_date <= ?2 {step_range}) AND (t.due_end_date IS NULL OR t.due_end_date >= ?1))
                        OR {done}
                    ) {hide_unlisted}"
                ),
                &[&start, &end],
                &order,
            )
            .and_then(|list| {
                let view2 = view;
                expand_repeats(conn, list, &start, &end, options.sort, view2, &today)
            })
        }
        "unscheduled" => query_ord(
            conn,
            &format!("t.deleted_at IS NULL AND t.is_done = 0 AND t.due_date IS NULL {hide_unlisted}"),
            none,
            &order,
        ),
        "all" => query_ord(conn, "t.deleted_at IS NULL", none, &order),
        "list" => {
            let id = arg.unwrap_or("");
            query_ord(conn, "t.deleted_at IS NULL AND t.list_id = ?1", &[&id], &order)
        }
        "trash" => query_ord(conn, "t.deleted_at IS NOT NULL", none, &ORDER),
        other => fail(format!("未知的视图：{other}")),
    }
}

/// 视图查询的选项：逾期显示方式（TD-13）、排序方式（F-04）、日期归属（F-08）。
pub struct ViewOptions {
    pub overdue: OverdueMode,
    pub sort: SortMode,
    pub attribution: DateAttribution,
    /// 一周从周日开始（R-05）；只影响“本周”视图的范围
    pub week_start_sunday: bool,
}

/// 已完成待办落在 [?1, ?2] 范围内的条件，按日期归属（F-08）展开。
/// 工作记录：看完成日。计划执行：没逾期的看完成日；逾期后才完成的留在原安排日期。
fn done_in_range(attribution: DateAttribution) -> String {
    if attribution == DateAttribution::Work {
        return "(t.is_done = 1 AND substr(t.completed_at, 1, 10) >= ?1 AND substr(t.completed_at, 1, 10) <= ?2)".to_string();
    }
    "(t.is_done = 1 AND (
        (substr(t.completed_at, 1, 10) >= ?1 AND substr(t.completed_at, 1, 10) <= ?2
            AND COALESCE(t.due_end_date, t.due_date) >= substr(t.completed_at, 1, 10))
        OR (t.due_date IS NOT NULL
            AND COALESCE(t.due_end_date, t.due_date) < substr(t.completed_at, 1, 10)
            AND t.due_date <= ?2 AND ?1 <= COALESCE(t.due_end_date, t.due_date))
    ))"
    .to_string()
}

/// 子任务独立日期（本次更新）：任意子任务的日期落在 [start, end] 内，父待办就进这个视图。
/// 用 json_each 扫 steps_json；子任务不设结束日期，单日即可。
const STEP_DATE_IN_RANGE: &str = "OR EXISTS (
    SELECT 1 FROM json_each(t.steps_json) je
    WHERE json_extract(je.value, '$.dueDate') IS NOT NULL
      AND json_extract(je.value, '$.dueDate') <= {end}
      AND json_extract(je.value, '$.dueDate') >= {start}
)";

// ---- 重复待办（E-05）----

/// 待办是否处于"重复展开"状态：设了有效规则、有安排日期、本体还没被完成。
fn is_repeating(todo: &Todo) -> bool {
    todo.due_date.is_some()
        && !todo.done
        && todo.repeat_rule.as_deref().map(crate::repeat::is_known_rule).unwrap_or(false)
}

/// 拉一批重复待办的完成日（todo_id → 那些完成了的日期）。
fn done_dates_for(conn: &Connection, todos: &[Todo]) -> AppResult<HashMap<String, HashSet<String>>> {
    dates_for(conn, todos, "todo_done_dates")
}

/// 拉一批重复待办的单次改期异常日（O-11）：这些天不再按规则出现。
fn skip_dates_for(conn: &Connection, todos: &[Todo]) -> AppResult<HashMap<String, HashSet<String>>> {
    dates_for(conn, todos, "todo_skip_dates")
}

/// 共用：按 todo_id 集合从指定的 日期表 里拉 (todo_id → day 集合)。
fn dates_for(conn: &Connection, todos: &[Todo], table: &str) -> AppResult<HashMap<String, HashSet<String>>> {
    let ids: Vec<&str> = todos.iter().filter(|t| is_repeating(t)).map(|t| t.id.as_str()).collect();
    let mut map: HashMap<String, HashSet<String>> = HashMap::new();
    if ids.is_empty() {
        return Ok(map);
    }
    let placeholders: Vec<String> = (1..=ids.len()).map(|i| format!("?{i}")).collect();
    let sql = format!("SELECT todo_id, day FROM {table} WHERE todo_id IN ({})", placeholders.join(", "));
    let params: Vec<&dyn ToSql> = ids.iter().map(|id| id as &dyn ToSql).collect();
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params.as_slice(), |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?;
    for row in rows {
        let (id, day) = row?;
        map.entry(id).or_default().insert(day);
    }
    Ok(map)
}

/// 把重复待办按规则展开成范围内的逐日实例（本体永不标完成，实例的完成状态查 todo_done_dates），
/// 展开完在 Rust 里按当前排序方式重排（SQL 的 ORDER BY 看不见展开出来的实例）。
fn expand_repeats(
    conn: &Connection,
    list: Vec<Todo>,
    start: &str,
    end: &str,
    mode: SortMode,
    view: &str,
    today: &str,
) -> AppResult<Vec<Todo>> {
    let mut result: Vec<Todo> = Vec::new();
    if !list.iter().any(|t| is_repeating(t)) {
        return Ok(list);
    }
    let done_map = done_dates_for(conn, &list)?;
    let skip_map = skip_dates_for(conn, &list)?;
    let start_d = NaiveDate::parse_from_str(start, "%Y-%m-%d").ok();
    let end_d = NaiveDate::parse_from_str(end, "%Y-%m-%d").ok();
    for todo in list {
        if !is_repeating(&todo) {
            result.push(todo);
            continue;
        }
        let (Some(base), Some(start_d), Some(end_d)) = (
            todo.due_date.as_deref().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()),
            start_d,
            end_d,
        ) else {
            result.push(todo);
            continue;
        };
        let rule = todo.repeat_rule.as_deref().unwrap_or("");
        let done_days = done_map.get(&todo.id);
        let skip_days = skip_map.get(&todo.id);
        let mut day = base.max(start_d);
        while day <= end_d {
            // 单次改期异常的那天不再按规则出现（O-11）
            let skipped = skip_days.map(|days| days.contains(&day.format("%Y-%m-%d").to_string())).unwrap_or(false);
            if !skipped && crate::repeat::occurs_on(rule, base, day) {
                let text = day.format("%Y-%m-%d").to_string();
                let done = done_days.map(|days| days.contains(&text)).unwrap_or(false);
                let mut instance = todo.clone();
                instance.due_date = Some(text.clone());
                instance.due_end_date = None;
                instance.done = done;
                instance.completed_at = done.then(|| format!("{text}T00:00:00"));
                result.push(instance);
            }
            day += chrono::Duration::days(1);
        }
    }
    sort_expanded(&mut result, mode, view, today);
    Ok(result)
}

fn priority_rank(priority: Priority) -> i64 {
    match priority {
        Priority::High => 0,
        Priority::Medium => 1,
        Priority::Low => 2,
        Priority::None => 3,
    }
}

/// 展开后的重排，对齐 order_clause 的四种方式：置顶在最前，完成的按归属排最后。
fn sort_expanded(list: &mut [Todo], mode: SortMode, view: &str, today: &str) {
    list.sort_by(|a, b| {
        let pin = b.pinned.cmp(&a.pinned).then_with(|| a.pin_order.cmp(&b.pin_order));
        if pin != std::cmp::Ordering::Equal {
            return pin;
        }
        // 完成的排最后，按完成时间（同 order_clause 的 is_done = 1 分支）
        if a.done != b.done {
            return if a.done { std::cmp::Ordering::Greater } else { std::cmp::Ordering::Less };
        }
        if a.done && b.done {
            return a.completed_at.cmp(&b.completed_at).then_with(|| a.id.cmp(&b.id));
        }
        match mode {
            SortMode::AddedDesc => tail(a, b),
            SortMode::AddedAsc => a.created_at.cmp(&b.created_at).then_with(|| a.sort_order.cmp(&b.sort_order)).then_with(|| a.id.cmp(&b.id)),
            SortMode::Priority => priority_rank(a.priority).cmp(&priority_rank(b.priority)).then_with(|| tail(a, b)),
            SortMode::Due => {
                if view == "today" {
                    // 今天视图的分组：逾期 → 当天定时 → 当天全天（同 order_clause 的 rank）
                    let rank = |t: &Todo| -> i64 {
                        let due = t.due_date.clone().unwrap_or_default();
                        let end = t.due_end_date.clone().unwrap_or_else(|| due.clone());
                        if end.as_str() < today {
                            0
                        } else if due.as_str() < today {
                            1
                        } else if t.start_time.is_some() {
                            2
                        } else {
                            3
                        }
                    };
                    let order = rank(a).cmp(&rank(b));
                    if order != std::cmp::Ordering::Equal {
                        return order;
                    }
                }
                let day = a.due_date.cmp(&b.due_date);
                if day != std::cmp::Ordering::Equal {
                    return day;
                }
                // 定时在前、全天在后
                let has_a = a.start_time.is_some();
                let has_b = b.start_time.is_some();
                let order = has_b.cmp(&has_a);
                if order != std::cmp::Ordering::Equal {
                    return order;
                }
                if a.start_time.is_some() {
                    let by_time = a.start_time.cmp(&b.start_time);
                    if by_time != std::cmp::Ordering::Equal {
                        return by_time;
                    }
                }
                // 组内同 order_clause 的尾序（sort_order DESC）
                tail(a, b)
            }
            SortMode::Deadline => {
                // 按截止时间（本次更新）：时间段按结束时间算，只有开始时间的按开始时间；
                // 同一天里定时的在前、全天在后，没安排日期的最后（同 order_clause 的 SQL 分支）。
                let day = match (&a.due_date, &b.due_date) {
                    (None, None) => std::cmp::Ordering::Equal,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (Some(x), Some(y)) => x.cmp(y),
                };
                if day != std::cmp::Ordering::Equal {
                    return day;
                }
                let key = |t: &Todo| t.end_time.clone().or_else(|| t.start_time.clone());
                let ka = key(a);
                let kb = key(b);
                match (ka.is_some(), kb.is_some()) {
                    (true, false) => return std::cmp::Ordering::Less,
                    (false, true) => return std::cmp::Ordering::Greater,
                    _ => {}
                }
                let by_time = ka.cmp(&kb);
                if by_time != std::cmp::Ordering::Equal {
                    return by_time;
                }
                tail(a, b)
            }
        }
    });
}

/// 默认（添加倒序）的组内尾序，同 order_clause 的 ORDER_TAIL。
fn tail(a: &Todo, b: &Todo) -> std::cmp::Ordering {
    b.sort_order.cmp(&a.sort_order).then_with(|| b.created_at.cmp(&a.created_at)).then_with(|| a.id.cmp(&b.id))
}

/// 重复待办的逐日完成（E-05）：完成记 (id, day)，取消删记录，本体不动。非重复待办走普通 set_done。
pub fn set_done_day(conn: &Connection, id: &str, done: bool, day: &str) -> AppResult<Todo> {
    let todo = get(conn, id)?.ok_or_else(|| AppError::Msg("待办不存在".into()))?;
    if !is_repeating(&todo) {
        return set_done(conn, id, done);
    }
    let now = now_stamp();
    if done {
        conn.execute(
            "INSERT OR REPLACE INTO todo_done_dates (todo_id, day, done_at) VALUES (?1, ?2, ?3)",
            params![id, day, now],
        )?;
    } else {
        conn.execute("DELETE FROM todo_done_dates WHERE todo_id = ?1 AND day = ?2", params![id, day])?;
    }
    Ok(get(conn, id)?.unwrap_or(todo))
}

/// 重复待办的单次改期（O-11）：原日期标记为跳过（那天不再出现），
/// 并生成一条独立的非重复待办放到新日期上，内容和子任务都带过去。
/// keep_reminder = true 保留原提醒时间；false 随改期一起平移。
pub fn move_repeat_once(conn: &Connection, id: &str, original_day: &str, new_day: &str, keep_reminder: bool) -> AppResult<Todo> {
    let mut todo = get(conn, id)?.ok_or_else(|| AppError::Msg("待办不存在".into()))?;
    if !is_repeating(&todo) {
        return fail("只有重复待办才能单次改期");
    }
    let now = now_stamp();
    // 原日期标记跳过
    conn.execute(
        "INSERT OR IGNORE INTO todo_skip_dates (todo_id, day) VALUES (?1, ?2)",
        params![id, original_day],
    )?;
    // 生成一条独立待办放到新日期（非重复，内容和子任务照搬）
    let mut moved = todo.clone();
    moved.id = new_id();
    moved.due_date = Some(new_day.to_string());
    moved.due_end_date = None;
    moved.done = false;
    moved.completed_at = None;
    moved.repeat_rule = None;
    moved.pinned = false;
    moved.pin_order = 0;
    moved.sort_order = conn.query_row("SELECT COALESCE(MAX(sort_order), 0) + 1 FROM todos", [], |row| row.get(0))?;
    moved.created_at = now.clone();
    moved.updated_at = now.clone();
    moved.completed_at = None;
    // 提醒处理
    match (todo.remind_at.clone(), keep_reminder) {
        (Some(original_remind), false) => {
            // 随改期平移：提醒时间加上日期差的天数
            let from = NaiveDate::parse_from_str(original_day, "%Y-%m-%d").map_err(|_| AppError::Msg("日期格式不对".into()))?;
            let to = NaiveDate::parse_from_str(new_day, "%Y-%m-%d").map_err(|_| AppError::Msg("日期格式不对".into()))?;
            let delta = (to - from).num_days();
            let base = original_remind[..10].to_string();
            if let Ok(day) = NaiveDate::parse_from_str(&base, "%Y-%m-%d") {
                let shifted = (day + chrono::Duration::days(delta)).format("%Y-%m-%d").to_string();
                moved.remind_at = Some(format!("{}{}", shifted, &original_remind[10..]));
            }
        }
        _ => moved.remind_at = todo.remind_at.clone(),
    }
    insert_todo(conn, &moved)?;
    Ok(get(conn, &moved.id)?.ok_or_else(|| AppError::Msg("改期失败".into()))?)
}

/// 某个日期范围内的待办，日历/周板/月板用（CL-02、CL-03、CL-08）：
/// 这段时间内到期或跨日进行中未完成的，加上这段时间内完成的（按日期归属，F-08）。
/// 没有安排日期的不在其中。
pub fn list_range(conn: &Connection, start: &str, end: &str, options: &ViewOptions) -> AppResult<Vec<Todo>> {
    if !is_date(start) || !is_date(end) {
        return fail("日期范围不对");
    }
    let today = today_str();
    let order = order_clause(options.sort, "range", &today);
    let done = done_in_range(options.attribution);
    let step_range = STEP_DATE_IN_RANGE
        .replace("{end}", "?2")
        .replace("{start}", "?1");
    query_ord(
        conn,
        &format!(
            "t.deleted_at IS NULL AND (
                (t.is_done = 0 AND (t.due_date IS NOT NULL AND t.due_date <= ?2 {step_range}) AND (t.due_end_date IS NULL OR t.due_end_date >= ?1))
                OR {done}
            )"
        ),
        &[&start, &end],
        &order,
    )
    .and_then(|list| expand_repeats(conn, list, start, end, options.sort, "range", &today))
}

/// 日历工具栏上的两个数：待安排的、逾期的（CL-01）。
pub fn counts(conn: &Connection) -> AppResult<(i64, i64)> {
    let unscheduled: i64 = conn.query_row(
        "SELECT COUNT(*) FROM todos WHERE deleted_at IS NULL AND is_done = 0 AND due_date IS NULL",
        [],
        |row| row.get(0),
    )?;
    let overdue: i64 = conn.query_row(
        "SELECT COUNT(*) FROM todos WHERE deleted_at IS NULL AND is_done = 0 AND due_date IS NOT NULL AND due_date < ?1",
        params![today_str()],
        |row| row.get(0),
    )?;
    Ok((unscheduled, overdue))
}

fn check_date(field: &str, value: &Option<String>) -> AppResult<()> {
    if let Some(v) = value {
        if !is_date(v) {
            return fail(format!("{field}的格式不对"));
        }
    }
    Ok(())
}

fn check_time(field: &str, value: &Option<String>) -> AppResult<()> {
    if let Some(v) = value {
        if !is_time(v) {
            return fail(format!("{field}的格式不对"));
        }
    }
    Ok(())
}

/// 标题允许为空：日历/象限里“先建后补”的待办标题留空，编辑弹窗里用占位符提示。
/// 只限制长度；子任务标题仍要求非空（见 check_steps）。
fn check_title(title: &str) -> AppResult<String> {
    let title = title.trim();
    if title.chars().count() > TITLE_MAX {
        return fail(format!("标题最多 {TITLE_MAX} 个字"));
    }
    Ok(title.to_string())
}

/// 把一条完整的待办插入库里（create 和重复改期生成新实例共用）。
/// 注意 is_pinned/pin_order/deleted_at 不在这里写：置顶走 todo_set_pinned，删除走回收站。
fn insert_todo(conn: &Connection, todo: &Todo) -> AppResult<()> {
    conn.execute(
        "INSERT INTO todos (id, title, notes, is_done, created_at, updated_at, completed_at, due_date, due_end_date,
            start_time, end_time, remind_at, priority, list_id, is_pinned, pin_order, sort_order, progress,
            progress_state, repeat_rule, steps_json, deleted_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, NULL)",
        params![
            todo.id,
            todo.title,
            todo.notes,
            todo.done as i64,
            todo.created_at,
            todo.completed_at,
            todo.due_date,
            todo.due_end_date,
            todo.start_time,
            todo.end_time,
            todo.remind_at,
            todo.priority.as_i64(),
            todo.list_id,
            todo.pinned as i64,
            todo.pin_order,
            todo.sort_order,
            todo.progress,
            todo.progress_state,
            todo.repeat_rule,
            serde_json::to_string(&todo.steps)?,
        ],
    )?;
    Ok(())
}

fn check_steps(steps: &[Step], depth: usize) -> AppResult<()> {
    // TD-25：最多五级
    if depth >= 5 && steps.iter().any(|s| !s.children.is_empty()) {
        return fail("子任务最多五级");
    }
    for step in steps {
        if step.title.trim().is_empty() {
            return fail("子任务标题不能为空");
        }
        check_title(&step.title)?;
        check_date("子任务日期", &step.due_date)?;
        check_time("子任务时间", &step.start_time)?;
        if let Some(p) = step.progress {
            if !(0..=100).contains(&p) {
                return fail("进度要在 0% 到 100% 之间");
            }
        }
        check_steps(&step.children, depth + 1)?;
    }
    Ok(())
}

fn check_schedule(todo: &Todo) -> AppResult<()> {
    check_date("安排日期", &todo.due_date)?;
    check_date("结束日期", &todo.due_end_date)?;
    check_time("开始时间", &todo.start_time)?;
    check_time("结束时间", &todo.end_time)?;
    match (&todo.due_end_date, &todo.due_date) {
        (Some(end), Some(start)) if end < start => return fail("结束日期不能早于开始日期"),
        _ => {}
    }
    match (&todo.start_time, &todo.end_time) {
        (Some(start), Some(end)) if end <= start => return fail("结束时间要晚于开始时间"),
        _ => {}
    }
    if let Some(p) = todo.progress {
        if !(0..=100).contains(&p) {
            return fail("进度要在 0% 到 100% 之间");
        }
    }
    check_steps(&todo.steps, 0)
}

pub fn create(conn: &Connection, input: &TodoInput) -> AppResult<Todo> {
    let now = now_stamp();
    let todo = Todo {
        id: new_id(),
        title: input.title.clone(),
        notes: input.notes.clone(),
        done: false,
        created_at: now.clone(),
        updated_at: now,
        completed_at: None,
        due_date: input.due_date.clone(),
        due_end_date: input.due_end_date.clone(),
        start_time: input.start_time.clone(),
        end_time: input.end_time.clone(),
        remind_at: input.remind_at.clone(),
        priority: input.priority,
        list_id: input.list_id.clone(),
        list_name: None,
        pinned: false,
        pin_order: 0,
        sort_order: conn.query_row("SELECT COALESCE(MAX(sort_order), 0) + 1 FROM todos", [], |row| row.get(0))?,
        progress: input.progress,
        progress_state: None,
        repeat_rule: input.repeat_rule.clone(),
        steps: input.steps.clone(),
        tags: Vec::new(),
        deleted_at: None,
    };
    let todo = Todo { title: check_title(&todo.title)?, ..todo };
    let mut todo = todo;
    assign_ids(&mut todo.steps, &mut HashSet::new());
    check_schedule(&todo)?;
    if let Some(list_id) = &todo.list_id {
        let exists: Option<String> = conn
            .query_row("SELECT id FROM lists WHERE id = ?1", params![list_id], |row| row.get(0))
            .optional()?;
        if exists.is_none() {
            return fail("所属清单不存在");
        }
    }
    insert_todo(conn, &todo)?;
    tags::set_for_todo(conn, &todo.id, &input.tag_ids)?;
    get(conn, &todo.id)?.ok_or_else(|| AppError::Msg("创建失败".into()))
}

/// 按改动更新待办，返回更新后的完整数据。
pub fn update(conn: &Connection, id: &str, patch: &TodoPatch) -> AppResult<Todo> {
    let current = get(conn, id)?.ok_or_else(|| AppError::Msg("待办不存在".into()))?;
    let text = |value: &Option<Option<String>>, fallback: &str| match value.as_ref().and_then(|v| v.as_deref()) {
        Some(next) => next.to_string(),
        None => fallback.to_string(),
    };
    let mut todo = Todo {
        title: text(&patch.title, &current.title),
        notes: text(&patch.notes, &current.notes),
        due_date: patch.due_date.clone().unwrap_or(current.due_date.clone()),
        due_end_date: patch.due_end_date.clone().unwrap_or(current.due_end_date.clone()),
        start_time: patch.start_time.clone().unwrap_or(current.start_time.clone()),
        end_time: patch.end_time.clone().unwrap_or(current.end_time.clone()),
        remind_at: patch.remind_at.clone().unwrap_or(current.remind_at.clone()),
        priority: patch.priority.as_ref().and_then(|v| *v).unwrap_or(current.priority),
        progress: patch.progress.clone().unwrap_or(current.progress),
        progress_state: patch.progress_state.clone().unwrap_or(current.progress_state),
        repeat_rule: patch.repeat_rule.clone().unwrap_or(current.repeat_rule.clone()),
        list_id: patch.list_id.clone().unwrap_or(current.list_id.clone()),
        steps: patch.steps.as_ref().and_then(|v| v.as_ref()).cloned().unwrap_or(current.steps.clone()),
        ..current.clone()
    };
    assign_ids(&mut todo.steps, &mut HashSet::new());
    todo.title = check_title(&todo.title)?;
    check_schedule(&todo)?;
    if let Some(list_id) = &todo.list_id {
        let exists: Option<String> = conn
            .query_row("SELECT id FROM lists WHERE id = ?1", params![list_id], |row| row.get(0))
            .optional()?;
        if exists.is_none() {
            return fail("所属清单不存在");
        }
    }
    let now = now_stamp();
    todo.updated_at = now.clone();
    // “每天询问”里明确保留的任务，重新改期后就恢复询问（F-06）
    let rescheduled = todo.due_date != current.due_date || todo.due_end_date != current.due_end_date;
    let overdue_kept = if rescheduled { 0 } else { conn.query_row("SELECT overdue_kept FROM todos WHERE id = ?1", params![id], |row| row.get::<_, i64>(0)).unwrap_or(0) };
    conn.execute(
        "UPDATE todos SET title = ?1, notes = ?2, updated_at = ?3, due_date = ?4, due_end_date = ?5,
            start_time = ?6, end_time = ?7, remind_at = ?8, priority = ?9, progress = ?10, list_id = ?11, steps_json = ?12,
            overdue_kept = ?13, progress_state = ?14, repeat_rule = ?15
         WHERE id = ?16",
        params![
            todo.title,
            todo.notes,
            todo.updated_at,
            todo.due_date,
            todo.due_end_date,
            todo.start_time,
            todo.end_time,
            todo.remind_at,
            todo.priority.as_i64(),
            todo.progress,
            todo.list_id,
            serde_json::to_string(&todo.steps)?,
            overdue_kept,
            todo.progress_state,
            todo.repeat_rule,
            todo.id,
        ],
    )?;
    if let Some(tag_ids) = patch.tag_ids.as_ref().and_then(|v| v.as_ref()) {
        tags::set_for_todo(conn, id, tag_ids)?;
    }
    get(conn, id)?.ok_or_else(|| AppError::Msg("待办不存在".into()))
}

fn write_status(conn: &Connection, todo: &Todo, now: &str) -> AppResult<()> {
    conn.execute(
        "UPDATE todos SET is_done = ?1, completed_at = ?2, updated_at = ?3, steps_json = ?4 WHERE id = ?5",
        params![todo.done, todo.completed_at, now, serde_json::to_string(&todo.steps)?, todo.id],
    )?;
    Ok(())
}

/// 完成或取消完成（TD-14）：完成父待办时子任务一起完成；取消时只还原被连带勾上的。
pub fn set_done(conn: &Connection, id: &str, done: bool) -> AppResult<Todo> {
    let mut todo = get(conn, id)?.ok_or_else(|| AppError::Msg("待办不存在".into()))?;
    if todo.done == done {
        return Ok(todo);
    }
    let now = now_stamp();
    todo.done = done;
    todo.completed_at = done.then_some(now.clone());
    todo.updated_at = now.clone();
    if done {
        set_all(&mut todo.steps, true, true);
        // 已完成的提醒从消息中心里清掉（B-05）
        if let Some(at) = &todo.remind_at {
            log_reminder(conn, id, at)?;
        }
    } else {
        revert_auto(&mut todo.steps);
        // 取消完成后重新武装提醒（本次修复）：完成时会把当时的提醒记成已处理，
        // 勾错了反悔就该把这条处理记录删掉，不然到点提醒永远不再弹
        if let Some(at) = &todo.remind_at {
            let _ = conn.execute("DELETE FROM reminder_log WHERE todo_id = ?1 AND remind_at = ?2", params![id, at]);
        }
    }
    write_status(conn, &todo, &now)?;
    Ok(todo)
}

/// 补记/修改完成时间（H-07）：只修正完成记录，不影响安排日期、重复或提醒。
/// 只对已完成的待办有效；date 传 YYYY-MM-DD，时间取当天 12:00。
pub fn set_completed_at(conn: &Connection, id: &str, date: Option<String>) -> AppResult<Todo> {
    let mut todo = get(conn, id)?.ok_or_else(|| AppError::Msg("待办不存在".into()))?;
    if !todo.done {
        return Err(AppError::Msg("只能修改已完成待办的完成时间".into()));
    }
    let now = now_stamp();
    todo.completed_at = date.map(|d| format!("{}T12:00:00", d));
    todo.updated_at = now.clone();
    write_status(conn, &todo, &now)?;
    Ok(todo)
}

/// 勾选或取消一个子任务（TD-14、TD-25）。子任务全部完成时父待办也完成；
/// 取消任意一个子任务，父待办恢复未完成。
pub fn set_step_done(conn: &Connection, id: &str, step_id: &str, done: bool) -> AppResult<Todo> {
    let mut todo = get(conn, id)?.ok_or_else(|| AppError::Msg("待办不存在".into()))?;
    let step = find_step(&mut todo.steps, step_id).ok_or_else(|| AppError::Msg("子任务不存在".into()))?;
    step.done = done;
    step.auto_done = false;
    set_all(&mut step.children, done, true);
    if !todo.steps.is_empty() {
        todo.done = all_done(&todo.steps);
        todo.completed_at = todo.done.then_some(now_stamp());
    }
    todo.updated_at = now_stamp();
    write_status(conn, &todo, &todo.updated_at)?;
    Ok(todo)
}

/// 置顶（TD-34）。后置顶的排在前面。
pub fn set_pinned(conn: &Connection, id: &str, pinned: bool) -> AppResult<Todo> {
    let _ = get(conn, id)?.ok_or_else(|| AppError::Msg("待办不存在".into()))?;
    let pin_order = if pinned {
        conn.query_row("SELECT COALESCE(MAX(pin_order), 0) + 1 FROM todos", [], |row| row.get(0))?
    } else {
        0
    };
    conn.execute(
        "UPDATE todos SET is_pinned = ?1, pin_order = ?2, updated_at = ?3 WHERE id = ?4",
        params![pinned, pin_order, now_stamp(), id],
    )?;
    get(conn, id)?.ok_or_else(|| AppError::Msg("待办不存在".into()))
}

/// 按给定的顺序重排。只改显示顺序，不改日期（TD-12）。
pub fn reorder(conn: &Connection, ids: &[String]) -> AppResult<()> {
    let total = ids.len() as i64;
    for (index, id) in ids.iter().enumerate() {
        conn.execute("UPDATE todos SET sort_order = ?1 WHERE id = ?2", params![total - index as i64, id])?;
    }
    Ok(())
}

/// 移进回收站，子任务跟着一起（TD-32）。
pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("UPDATE todos SET deleted_at = ?1, is_pinned = 0, pin_order = 0 WHERE id = ?2", params![now_stamp(), id])?;
    Ok(())
}

pub fn restore(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("UPDATE todos SET deleted_at = NULL WHERE id = ?1", params![id])?;
    Ok(())
}

/// 彻底删除。
pub fn purge(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM todos WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn empty_trash(conn: &Connection) -> AppResult<()> {
    conn.execute("DELETE FROM todos WHERE deleted_at IS NOT NULL", [])?;
    Ok(())
}

pub fn trash(conn: &Connection) -> AppResult<Vec<Todo>> {
    list_by_view(
        conn,
        "trash",
        None,
        &ViewOptions {
        overdue: OverdueMode::Show,
        sort: SortMode::AddedDesc,
        attribution: DateAttribution::Work,
        week_start_sunday: false,
    },
    )
}
