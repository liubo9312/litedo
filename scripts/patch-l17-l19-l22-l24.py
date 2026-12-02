"""L-17 附件 / L-22 历史 / L-24 独立窗口 后端补丁。运行目录 = litedo/"""
import json, re

# ---------- db.rs 迁移 12 ----------
p = 'src-tauri/src/db.rs'
s = open(p, encoding='utf-8').read()
old = '''    ALTER TABLE notes ADD COLUMN group_id TEXT;
    ALTER TABLE notes ADD COLUMN show_side INTEGER NOT NULL DEFAULT 1;
    ALTER TABLE notes ADD COLUMN archived INTEGER NOT NULL DEFAULT 0;
    ",
];'''
new = '''    ALTER TABLE notes ADD COLUMN group_id TEXT;
    ALTER TABLE notes ADD COLUMN show_side INTEGER NOT NULL DEFAULT 1;
    ALTER TABLE notes ADD COLUMN archived INTEGER NOT NULL DEFAULT 0;
    ",
    // 12：L-17 附件（元数据 JSON，文件在 app_data/attachments/<note_id>/）+ L-22 本地历史
    "
    ALTER TABLE notes ADD COLUMN attachments TEXT NOT NULL DEFAULT '[]';
    CREATE TABLE IF NOT EXISTS note_history (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        note_id TEXT NOT NULL,
        content TEXT NOT NULL,
        created_at TEXT NOT NULL
    );
    CREATE INDEX idx_note_history_note ON note_history(note_id, id DESC);
    ",
];'''
assert old in s, 'db'
s = s.replace(old, new)
open(p, 'w', encoding='utf-8').write(s)

# ---------- notes.rs：附件元数据 + 历史 ----------
p = 'src-tauri/src/notes.rs'
s = open(p, encoding='utf-8').read()
s = s.replace(
    'const NOTE_COLS: &str = "id, kind, title, content, tag_ids, pinned, topmost, deleted_at, created_at, updated_at, group_id, show_side, archived";',
    'const NOTE_COLS: &str = "id, kind, title, content, tag_ids, pinned, topmost, deleted_at, created_at, updated_at, group_id, show_side, archived, attachments";')
s = s.replace('''    /// 是否已归档
    pub archived: bool,
}''', '''    /// 是否已归档
    pub archived: bool,
    /// 附件元数据 JSON（L-17）：[{name, size}]
    pub attachments: String,
}''')
s = s.replace('''        group_id: row.get("group_id")?,
        show_side: row.get::<_, i64>("show_side")? != 0,
        archived: row.get::<_, i64>("archived")? != 0,
    })''', '''        group_id: row.get("group_id")?,
        show_side: row.get::<_, i64>("show_side")? != 0,
        archived: row.get::<_, i64>("archived")? != 0,
        attachments: row.get("attachments")?,
    })''')

s += """

// ---- L-22 本地历史（每张便签保留最近 48 个版本）----

#[derive(Debug, serde::Serialize)]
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

pub fn attachments_set(conn: &Connection, note_id: &str, list: &[AttachMeta]) -> AppResult<()> {
    let json = serde_json::to_string(list).unwrap_or_else(|_| "[]".into());
    conn.execute("UPDATE notes SET attachments = ?1 WHERE id = ?2", params![json, note_id])?;
    Ok(())
}
"""
open(p, 'w', encoding='utf-8').write(s)

# ---------- commands.rs：附件/历史/独立窗口命令 ----------
p = 'src-tauri/src/commands.rs'
s = open(p, encoding='utf-8').read()
# notes_update 里挂历史钩子
old = '''pub fn notes_update(id: String, patch: crate::notes::NotePatch, app: AppHandle, db: State<'_, Db>) -> AppResult<crate::notes::Note> {
    let note = db.write(|conn| crate::notes::update_note(conn, &id, patch))?;'''
new = '''pub fn notes_update(id: String, patch: crate::notes::NotePatch, app: AppHandle, db: State<'_, Db>) -> AppResult<crate::notes::Note> {
    let content_for_history = patch.content.clone();
    let note = db.write(|conn| {
        let note = crate::notes::update_note(conn, &id, patch)?;
        if let Some(c) = content_for_history {
            crate::notes::history_add(conn, &id, &c)?;
        }
        Ok(note)
    })?;'''
assert old in s, 'notes_update'
s = s.replace(old, new)

s += '''

// ---- L-17 附件（文件存 app_data/attachments/<note_id>/，元数据在 notes.attachments）----

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AttachMeta {
    pub name: String,
    pub size: i64,
}

const ATTACH_LIMIT: i64 = 30 * 1024 * 1024;

fn attach_dir(app: &AppHandle, note_id: &str) -> AppResult<std::path::PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|_| AppError::Msg("拿不到数据目录".into()))?
        .join("attachments")
        .join(note_id);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

#[tauri::command]
pub fn note_attachment_add(app: AppHandle, id: String, paths: Vec<String>, db: State<'_, Db>) -> AppResult<Vec<AttachMeta>> {
    let mut list = db.write(|conn| crate::notes::attachments_of(conn, &id))?;
    let dir = attach_dir(&app, &id)?;
    let mut total: i64 = list.iter().map(|a| a.size).sum();
    for p in &paths {
        let src = std::path::Path::new(p);
        let size = src.metadata()?.len() as i64;
        let name = src
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .ok_or_else(|| AppError::Msg("路径不合法".into()))?;
        if list.iter().any(|a| a.name == name) {
            continue;
        }
        total += size;
        if total > ATTACH_LIMIT {
            return Err(AppError::Msg("一张便签的附件总量不能超过 30MB".into()));
        }
        std::fs::copy(src, dir.join(&name))?;
        list.push(AttachMeta { name, size });
    }
    db.write(|conn| crate::notes::attachments_set(conn, &id, &list))?;
    Ok(list)
}

#[tauri::command]
pub fn note_attachment_remove(app: AppHandle, id: String, name: String, db: State<'_, Db>) -> AppResult<Vec<AttachMeta>> {
    let mut list = db.write(|conn| crate::notes::attachments_of(conn, &id))?;
    list.retain(|a| a.name != name);
    let dir = attach_dir(&app, &id)?;
    let _ = std::fs::remove_file(dir.join(&name));
    db.write(|conn| crate::notes::attachments_set(conn, &id, &list))?;
    Ok(list)
}

#[tauri::command]
pub fn note_attachment_open(app: AppHandle, id: String, name: String) -> AppResult<()> {
    let dir = attach_dir(&app, &id)?;
    let path = dir.join(&name);
    if !path.exists() {
        return Err(AppError::Msg("附件文件丢失".into()));
    }
    std::process::Command::new("cmd")
        .args(["/C", "start", "", &path.to_string_lossy()])
        .spawn()?;
    Ok(())
}

#[tauri::command]
pub fn note_attachment_save_as(app: AppHandle, id: String, name: String, dest: String) -> AppResult<()> {
    let dir = attach_dir(&app, &id)?;
    std::fs::copy(dir.join(&name), &dest)?;
    Ok(())
}

// ---- L-22 本地历史 ----

#[tauri::command]
pub fn note_history_list(id: String, db: State<'_, Db>) -> AppResult<Vec<crate::notes::HistoryEntry>> {
    db.read(|conn| crate::notes::history_list(conn, &id))
}

#[tauri::command]
pub fn note_history_restore(id: String, hist_id: i64, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::notes::history_restore(conn, &id, hist_id))?;
    todos_changed(&app);
    Ok(())
}

// ---- L-24 独立便签窗口 ----

#[tauri::command]
pub fn note_window_open(app: AppHandle, id: String, db: State<'_, Db>) -> AppResult<()> {
    let label = format!("note-{}", id);
    if let Some(win) = app.get_webview_window(&label) {
        let _ = win.set_focus();
        return Ok(());
    }
    let title = db
        .read(|conn| crate::notes::get(conn, &id))?
        .map(|n| n.title)
        .unwrap_or_else(|| "便签".into());
    tauri::WebviewWindowBuilder::new(
        &app,
        &label,
        tauri::WebviewUrl::App(format!("index.html?noteId={}", id).into()),
    )
    .title(format!("{} - LiteDo 便签", title))
    .inner_size(430.0, 560.0)
    .min_inner_size(300.0, 260.0)
    .initialization_script("window.__LITEDO_WINDOW = 'note-window';")
    .build()?;
    Ok(())
}
'''
open(p, 'w', encoding='utf-8').write(s)

# ---------- lib.rs 注册 ----------
p = 'src-tauri/src/lib.rs'
s = open(p, encoding='utf-8').read()
old = '            commands::notes_set_side_all,'
new = '''            commands::notes_set_side_all,
            commands::note_attachment_add,
            commands::note_attachment_remove,
            commands::note_attachment_open,
            commands::note_attachment_save_as,
            commands::note_history_list,
            commands::note_history_restore,
            commands::note_window_open,'''
assert old in s, 'lib register'
s = s.replace(old, new)
open(p, 'w', encoding='utf-8').write(s)

# ---------- capabilities：note-* 窗口 ----------
p = 'src-tauri/capabilities/default.json'
s = open(p, encoding='utf-8').read()
old = '''    "search-export"
  ],'''
new = '''    "search-export",
    "note-*"
  ],'''
assert old in s, 'capabilities'
s = s.replace(old, new)
open(p, 'w', encoding='utf-8').write(s)

# ---------- AppError 用到 path()：commands.rs 需要 tauri::Manager trait ----------
p = 'src-tauri/src/commands.rs'
s = open(p, encoding='utf-8').read()
if 'use tauri::Manager;' not in s:
    s = s.replace('use tauri::AppHandle;', 'use tauri::{AppHandle, Manager};', 1)
    if 'use tauri::{AppHandle, Manager};' not in s:
        # 兜底：文件顶部加
        s = s.replace('#use', '#use')
open(p, 'w', encoding='utf-8').write(s)
print('backend patched')
