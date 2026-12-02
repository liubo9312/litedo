//! 清单：一条待办最多属于一个清单（TD-24）。

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::error::{fail, AppError, AppResult};
use crate::timeutil::{new_id, now_stamp};

pub const NAME_MAX: usize = 30;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoList {
    pub id: String,
    pub name: String,
    pub sort_order: i64,
    /// 清单颜色，编辑弹窗里选（K-01）；没选过是空
    pub color: Option<String>,
    /// “在日期列表中显示”（K-02）：关掉后这个清单的待办只在清单里出现
    pub show_in_dates: bool,
    /// 固定到侧边（K-03）：开着时侧边栏出现同名页签
    pub pinned: bool,
}

/// 编辑清单时允许改的字段；None 表示不动（K-01）
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListPatch {
    pub name: Option<String>,
    pub color: Option<String>,
    pub show_in_dates: Option<bool>,
}

fn row_to_list(row: &Row) -> rusqlite::Result<TodoList> {
    Ok(TodoList {
        id: row.get(0)?,
        name: row.get(1)?,
        sort_order: row.get(2)?,
        color: row.get(3)?,
        show_in_dates: row.get::<_, Option<i64>>(4)?.map(|v| v != 0).unwrap_or(true),
        pinned: row.get::<_, Option<i64>>(5)?.map(|v| v != 0).unwrap_or(false),
    })
}

/// 拖动排序（K-05）：按传入的先后写 sort_order。
pub fn reorder(conn: &Connection, ids: &[String]) -> AppResult<()> {
    for (index, id) in ids.iter().enumerate() {
        conn.execute("UPDATE lists SET sort_order = ?1 WHERE id = ?2", params![(index + 1) as i64, id])?;
    }
    Ok(())
}

pub fn list(conn: &Connection) -> AppResult<Vec<TodoList>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, sort_order, color, show_in_dates, pinned FROM lists ORDER BY sort_order, created_at",
    )?;
    let lists = stmt.query_map([], row_to_list)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(lists)
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Option<TodoList>> {
    conn.query_row(
        "SELECT id, name, sort_order, color, show_in_dates, pinned FROM lists WHERE id = ?1",
        params![id],
        row_to_list,
    )
    .optional()
    .map_err(Into::into)
}

fn check_name(conn: &Connection, name: &str, own_id: Option<&str>) -> AppResult<String> {
    let name = name.trim();
    let count = name.chars().count();
    if count == 0 {
        return fail("清单名称不能为空");
    }
    if count > NAME_MAX {
        return fail(format!("清单名称最多 {NAME_MAX} 个字"));
    }
    let taken: Option<String> = conn
        .query_row(
            "SELECT id FROM lists WHERE name = ?1 COLLATE NOCASE AND id <> ?2",
            params![name, own_id.unwrap_or("")],
            |row| row.get(0),
        )
        .optional()?;
    if taken.is_some() {
        return fail(format!("已经有叫“{name}”的清单了"));
    }
    Ok(name.to_string())
}

pub fn create(conn: &Connection, name: &str, color: Option<&str>) -> AppResult<TodoList> {
    let name = check_name(conn, name, None)?;
    let item = TodoList {
        id: new_id(),
        name,
        sort_order: conn.query_row("SELECT COALESCE(MAX(sort_order), 0) + 1 FROM lists", [], |row| row.get(0))?,
        color: color.filter(|c| !c.trim().is_empty()).map(|c| c.trim().to_string()),
        show_in_dates: true,
        pinned: false,
    };
    conn.execute(
        "INSERT INTO lists (id, name, sort_order, color, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![item.id, item.name, item.sort_order, item.color, now_stamp()],
    )?;
    Ok(item)
}

/// 编辑清单（K-01）：改名、选颜色、开关“在日期列表中显示”。没传的字段不动。
pub fn update(conn: &Connection, id: &str, patch: &ListPatch) -> AppResult<TodoList> {
    let _ = get(conn, id)?.ok_or_else(|| AppError::Msg("清单不存在".into()))?;
    if let Some(name) = &patch.name {
        let name = check_name(conn, name, Some(id))?;
        conn.execute("UPDATE lists SET name = ?1 WHERE id = ?2", params![name, id])?;
    }
    // 颜色传空串表示清掉颜色
    if let Some(color) = &patch.color {
        let color = color.trim();
        let color = if color.is_empty() { None } else { Some(color.to_string()) };
        conn.execute("UPDATE lists SET color = ?1 WHERE id = ?2", params![color, id])?;
    }
    if let Some(show) = patch.show_in_dates {
        conn.execute("UPDATE lists SET show_in_dates = ?1 WHERE id = ?2", params![show as i64, id])?;
    }
    get(conn, id)?.ok_or_else(|| AppError::Msg("清单不存在".into()))
}

/// 固定到侧边（K-03）：开着时侧边栏出现同名页签。
pub fn set_pinned(conn: &Connection, id: &str, pinned: bool) -> AppResult<TodoList> {
    let _ = get(conn, id)?.ok_or_else(|| AppError::Msg("清单不存在".into()))?;
    conn.execute("UPDATE lists SET pinned = ?1 WHERE id = ?2", params![pinned as i64, id])?;
    get(conn, id)?.ok_or_else(|| AppError::Msg("清单不存在".into()))
}

/// 这个清单里有多少条待办（删除确认的提示用，K-07）。
pub fn todo_count(conn: &Connection, id: &str) -> AppResult<i64> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM todos WHERE list_id = ?1 AND deleted_at IS NULL",
        params![id],
        |row| row.get(0),
    )?)
}

/// 删除清单。里面的待办保留，变成不属于任何清单。
pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM lists WHERE id = ?1", params![id])?;
    Ok(())
}
