"""E-09 待办模板：迁移 13 + 后端 + api + 管理弹窗 + 菜单入口。"""
import json

# ---------- 迁移 13 ----------
p = 'src-tauri/src/db.rs'
s = open(p, encoding='utf-8').read()
old = '''    CREATE INDEX idx_note_history_note ON note_history(note_id, id DESC);
    ",
];'''
new = '''    CREATE INDEX idx_note_history_note ON note_history(note_id, id DESC);
    ",
    // 13：待办模板（E-09），payload 存 {title, dueRule, dueDays, priority, steps, notes, tagNames}
    "
    CREATE TABLE IF NOT EXISTS todo_templates (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        payload TEXT NOT NULL DEFAULT '{}',
        sort_order INTEGER,
        created_at TEXT NOT NULL
    );
    ",
];'''
assert old in s, 'migration anchor'
s = s.replace(old, new, 1)
open(p, 'w', encoding='utf-8').write(s)

# ---------- templates.rs ----------
open('src-tauri/src/templates.rs', 'w', encoding='utf-8').write('''//! 待办模板（E-09）：最多 50 个，payload 存模板内容 JSON。
use crate::error::{fail, AppError, AppResult};
use crate::timeutil::{new_id, now_stamp};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Template {
    pub id: String,
    pub name: String,
    /// {title, dueRule: none|today|next|ndays, dueDays, priority, steps[], notes, tagNames[]}
    pub payload: serde_json::Value,
}

pub fn list(conn: &Connection) -> AppResult<Vec<Template>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, payload FROM todo_templates ORDER BY sort_order ASC, created_at ASC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(Template {
            id: row.get("id")?,
            name: row.get("name")?,
            payload: serde_json::from_str(&row.get::<_, String>("payload")?).unwrap_or_else(|_| serde_json::json!({})),
        })
    })?;
    Ok(rows.flatten().collect())
}

pub fn create(conn: &Connection, name: &str, payload: &serde_json::Value) -> AppResult<Template> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM todo_templates", [], |r| r.get(0))?;
    if count >= 50 {
        return fail("模板最多 50 个");
    }
    let id = new_id();
    conn.execute(
        "INSERT INTO todo_templates (id, name, payload, sort_order, created_at) VALUES (?1, ?2, ?3, (SELECT COALESCE(MAX(sort_order),0)+1 FROM todo_templates), ?4)",
        params![id, name, serde_json::to_string(payload).unwrap_or_else(|_| "{}".into()), now_stamp()],
    )?;
    Ok(Template { id, name: name.to_string(), payload: payload.clone() })
}

pub fn update(conn: &Connection, id: &str, name: &str, payload: &serde_json::Value) -> AppResult<()> {
    conn.execute(
        "UPDATE todo_templates SET name = ?1, payload = ?2 WHERE id = ?3",
        params![name, serde_json::to_string(payload).unwrap_or_else(|_| "{}".into()), id],
    )?;
    Ok(())
}

pub fn remove(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM todo_templates WHERE id = ?1", params![id])?;
    Ok(())
}
''')

# ---------- commands.rs ----------
p = 'src-tauri/src/commands.rs'
s = open(p, encoding='utf-8').read()
s += '''

// ---- E-09 待办模板 ----

#[tauri::command]
pub fn template_list(db: State<'_, Db>) -> AppResult<Vec<crate::templates::Template>> {
    db.read(|conn| crate::templates::list(conn))
}

#[tauri::command]
pub fn template_create(name: String, payload: serde_json::Value, db: State<'_, Db>) -> AppResult<crate::templates::Template> {
    db.write(|conn| crate::templates::create(conn, &name, &payload))
}

#[tauri::command]
pub fn template_update(id: String, name: String, payload: serde_json::Value, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::templates::update(conn, &id, &name, &payload))
}

#[tauri::command]
pub fn template_delete(id: String, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::templates::remove(conn, &id))
}
'''
open(p, 'w', encoding='utf-8').write(s)

# ---------- lib.rs：mod + 注册 ----------
p = 'src-tauri/src/lib.rs'
s = open(p, encoding='utf-8').read()
if 'mod templates;' not in s:
    # 找 mod 声明区
    s = s.replace('mod tags;', 'mod tags;\nmod templates;', 1)
s = s.replace('            commands::notes_get,', '''            commands::notes_get,
            commands::template_list,
            commands::template_create,
            commands::template_update,
            commands::template_delete,''')
open(p, 'w', encoding='utf-8').write(s)
print('backend patched')
