//! 标签：名称 1 到 20 个字，不能重名，带颜色（TD-23）。

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::error::{fail, AppError, AppResult};
use crate::timeutil::new_id;

pub const NAME_MAX: usize = 20;

/// 新标签的默认颜色，按顺序轮换。
const PALETTE: &[&str] = &[
    "#d96842", "#c99a3a", "#5b8c5a", "#3f8f8a", "#4a7fb5", "#7b6fb1", "#c06a8a", "#8b7355",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    pub id: String,
    pub name: String,
    pub color: String,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TagPatch {
    pub name: Option<String>,
    pub color: Option<String>,
}

fn row_to_tag(row: &Row) -> rusqlite::Result<Tag> {
    Ok(Tag { id: row.get(0)?, name: row.get(1)?, color: row.get(2)?, sort_order: row.get(3)? })
}

pub fn list(conn: &Connection) -> AppResult<Vec<Tag>> {
    let mut stmt = conn.prepare("SELECT id, name, color, sort_order FROM tags ORDER BY sort_order, name")?;
    let tags = stmt.query_map([], row_to_tag)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(tags)
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Option<Tag>> {
    conn.query_row("SELECT id, name, color, sort_order FROM tags WHERE id = ?1", params![id], row_to_tag)
        .optional()
        .map_err(Into::into)
}

/// 检查名称是否可用：长度合适，且没有被别的标签占用（不区分大小写）。
fn check_name(conn: &Connection, name: &str, own_id: Option<&str>) -> AppResult<String> {
    let name = name.trim();
    let count = name.chars().count();
    if count == 0 {
        return fail("标签名称不能为空");
    }
    if count > NAME_MAX {
        return fail(format!("标签名称最多 {NAME_MAX} 个字"));
    }
    let taken: Option<String> = conn
        .query_row(
            "SELECT id FROM tags WHERE name = ?1 COLLATE NOCASE AND id <> ?2",
            params![name, own_id.unwrap_or("")],
            |row| row.get(0),
        )
        .optional()?;
    if taken.is_some() {
        return fail(format!("已经有叫“{name}”的标签了"));
    }
    Ok(name.to_string())
}

fn check_color(color: &str) -> AppResult<()> {
    let ok = color.len() == 7
        && color.starts_with('#')
        && color[1..].chars().all(|c| c.is_ascii_hexdigit());
    if ok { Ok(()) } else { fail("标签颜色格式不对") }
}

pub fn create(conn: &Connection, name: &str, color: Option<&str>) -> AppResult<Tag> {
    let name = check_name(conn, name, None)?;
    let color = match color {
        Some(c) => {
            check_color(c)?;
            c.to_string()
        }
        None => {
            let count: i64 = conn.query_row("SELECT COUNT(*) FROM tags", [], |row| row.get(0))?;
            PALETTE[(count as usize) % PALETTE.len()].to_string()
        }
    };
    let tag = Tag {
        id: new_id(),
        name,
        color,
        sort_order: conn.query_row("SELECT COALESCE(MAX(sort_order), 0) + 1 FROM tags", [], |row| row.get(0))?,
    };
    conn.execute(
        "INSERT INTO tags (id, name, color, sort_order) VALUES (?1, ?2, ?3, ?4)",
        params![tag.id, tag.name, tag.color, tag.sort_order],
    )?;
    Ok(tag)
}

pub fn update(conn: &Connection, id: &str, patch: &TagPatch) -> AppResult<Tag> {
    let _ = get(conn, id)?.ok_or_else(|| AppError::Msg("标签不存在".into()))?;
    if let Some(name) = &patch.name {
        let name = check_name(conn, name, Some(id))?;
        conn.execute("UPDATE tags SET name = ?1 WHERE id = ?2", params![name, id])?;
    }
    if let Some(color) = &patch.color {
        check_color(color)?;
        conn.execute("UPDATE tags SET color = ?1 WHERE id = ?2", params![color, id])?;
    }
    get(conn, id)?.ok_or_else(|| AppError::Msg("标签不存在".into()))
}

/// 拖动排序（K-09）：按传入的顺序重写 sort_order。
pub fn reorder(conn: &Connection, ids: &[String]) -> AppResult<()> {
    // 标签列表按 sort_order 升序显示，顺序就是传入的先后
    for (index, id) in ids.iter().enumerate() {
        conn.execute("UPDATE tags SET sort_order = ?1 WHERE id = ?2", params![(index + 1) as i64, id])?;
    }
    Ok(())
}

/// 每个标签被多少条未删除的待办使用（K-09 的使用计数）。
pub fn usage_counts(conn: &Connection) -> AppResult<Vec<(String, i64)>> {
    let mut stmt = conn.prepare(
        "SELECT tt.tag_id, COUNT(*) FROM todo_tags tt
         JOIN todos t ON t.id = tt.todo_id AND t.deleted_at IS NULL
         GROUP BY tt.tag_id",
    )?;
    let rows = stmt
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// 删除标签。挂在待办上的引用一并去掉，待办本身保留。
pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM tags WHERE id = ?1", params![id])?;
    Ok(())
}

/// 替换一条待办的标签。不存在的标签会被忽略。
pub fn set_for_todo(conn: &Connection, todo_id: &str, tag_ids: &[String]) -> AppResult<()> {
    conn.execute("DELETE FROM todo_tags WHERE todo_id = ?1", params![todo_id])?;
    for tag_id in tag_ids {
        conn.execute(
            "INSERT OR IGNORE INTO todo_tags (todo_id, tag_id) VALUES (?1, ?2)",
            params![todo_id, tag_id],
        )?;
    }
    Ok(())
}
