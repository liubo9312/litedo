//! 前端通过 invoke 调用的命令。这里只负责转交参数，业务规则写在各个模块里。
//! 改了待办、标签或清单之后会广播一个事件，让所有窗口（主面板、日历）重新取数。

use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

use crate::db::Db;
use crate::error::AppError;
use crate::error::AppResult;
use crate::lists::{self, ListPatch, TodoList};
use crate::settings::{self, DockMode, DockSide, Settings};
use crate::tags::{self, Tag, TagPatch};
use crate::todos::{self, Todo, TodoInput, TodoPatch};
use crate::{calendar, sentinel, settings_window, tags_window, window, SETTINGS_CHANGED, TODOS_CHANGED};

/// 标签使用计数（K-09）。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TagUsage {
    pub tag_id: String,
    pub count: i64,
}

fn todos_changed(app: &AppHandle) {
    let _ = app.emit(TODOS_CHANGED, ());
}

// ---------- 待办 ----------

#[tauri::command]
pub fn todos_list(view: String, arg: Option<String>, db: State<'_, Db>) -> AppResult<Vec<Todo>> {
    db.read(|conn| {
        let settings = settings::load(conn)?;
        todos::list_by_view(
            conn,
            &view,
            arg.as_deref(),
            &todos::ViewOptions {
                overdue: settings.overdue_mode,
                sort: settings.sort_mode,
                attribution: settings.date_attribution,
                week_start_sunday: settings.week_start == settings::WeekStart::Sun,
            },
        )
    })
}

#[tauri::command]
pub fn todos_range(start: String, end: String, db: State<'_, Db>) -> AppResult<Vec<Todo>> {
    db.read(|conn| {
        let settings = settings::load(conn)?;
        todos::list_range(
            conn,
            &start,
            &end,
            &todos::ViewOptions {
                overdue: settings.overdue_mode,
                sort: settings.sort_mode,
                attribution: settings.date_attribution,
                week_start_sunday: settings.week_start == settings::WeekStart::Sun,
            },
        )
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub unscheduled: i64,
    pub overdue: i64,
}

#[tauri::command]
pub fn calendar_counts(db: State<'_, Db>) -> AppResult<Counts> {
    let (unscheduled, overdue) = db.read(todos::counts)?;
    Ok(Counts { unscheduled, overdue })
}

#[tauri::command]
pub fn todo_trash(db: State<'_, Db>) -> AppResult<Vec<Todo>> {
    db.read(todos::trash)
}

#[tauri::command]
pub fn todo_create(input: TodoInput, app: AppHandle, db: State<'_, Db>) -> AppResult<Todo> {
    let todo = db.write(|conn| todos::create(conn, &input))?;
    todos_changed(&app);
    Ok(todo)
}

#[tauri::command]
pub fn todo_update(id: String, patch: TodoPatch, app: AppHandle, db: State<'_, Db>) -> AppResult<Todo> {
    let todo = db.write(|conn| todos::update(conn, &id, &patch))?;
    todos_changed(&app);
    Ok(todo)
}

#[tauri::command]
pub fn todo_set_done(id: String, done: bool, day: Option<String>, app: AppHandle, db: State<'_, Db>) -> AppResult<Todo> {
    // 重复待办（E-05）带出现日期：完成/取消记在那天上，本体不动
    let todo = match day.as_deref() {
        Some(day) if !day.is_empty() => db.write(|conn| todos::set_done_day(conn, &id, done, day))?,
        _ => db.write(|conn| todos::set_done(conn, &id, done))?,
    };
    todos_changed(&app);
    Ok(todo)
}

/// 重复待办单次改期（O-11）：原日期标跳过，生成一条独立待办放到新日期。
#[tauri::command]
pub fn todo_move_repeat_once(id: String, originalDay: String, newDay: String, keepReminder: bool, app: AppHandle, db: State<'_, Db>) -> AppResult<Todo> {
    let todo = db.write(|conn| todos::move_repeat_once(conn, &id, &originalDay, &newDay, keepReminder))?;
    todos_changed(&app);
    Ok(todo)
}

#[tauri::command]
pub fn todo_set_step_done(id: String, step_id: String, done: bool, app: AppHandle, db: State<'_, Db>) -> AppResult<Todo> {
    let todo = db.write(|conn| todos::set_step_done(conn, &id, &step_id, done))?;
    todos_changed(&app);
    Ok(todo)
}

/// 补记/修改完成时间（H-07）。date 传 YYYY-MM-DD；只对已完成的待办有效。
#[tauri::command]
pub fn todo_set_completed_at(id: String, date: Option<String>, app: AppHandle, db: State<'_, Db>) -> AppResult<Todo> {
    let todo = db.write(|conn| todos::set_completed_at(conn, &id, date))?;
    todos_changed(&app);
    Ok(todo)
}

/// “每天询问”弹窗要列的任务（F-06）。
#[tauri::command]
pub fn overdue_ask_list(db: State<'_, Db>) -> AppResult<Vec<Todo>> {
    db.read(todos::overdue_ask_list)
}

// ---------- 消息中心（B-05） ----------

/// 到点还没处理的提醒。
#[tauri::command]
pub fn reminders_due(db: State<'_, Db>) -> AppResult<Vec<todos::RemindItem>> {
    db.read(todos::due_reminders)
}

/// 忽略一条提醒。
#[tauri::command]
pub fn reminder_dismiss(id: String, remind_at: String, step_id: Option<String>, record_id: Option<String>, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    // 时间轴记录的提醒（本次更新）：记成已处理就不再回到列表
    if let Some(rid) = record_id {
        db.write(|conn| todos::log_reminder(conn, &rid, &remind_at))?;
        todos_changed(&app);
        return Ok(());
    }
    // 子任务提醒的日志键带 step_id，避免和顶层提醒互相覆盖
    let key = match &step_id {
        Some(sid) => format!("{}::{}", id, sid),
        None => id.clone(),
    };
    db.write(|conn| todos::log_reminder(conn, &key, &remind_at))?;
    todos_changed(&app);
    Ok(())
}

/// “再提醒”：把待办的提醒时间挪到新的时刻。remind_at 是弹窗带回来的原时刻
/// （重复待办是按天拼出来的键，见 due_reminders），处理日志按它记。
#[tauri::command]
pub fn reminder_snooze(id: String, next_at: String, remind_at: Option<String>, step_id: Option<String>, record_id: Option<String>, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    // 时间轴记录的提醒（本次更新）：挪记录上的提醒时刻
    if let Some(rid) = record_id {
        db.write(|conn| todos::snooze_record(conn, &rid, &next_at))?;
        todos_changed(&app);
        return Ok(());
    }
    db.write(|conn| todos::snooze_reminder_for(conn, &id, step_id.as_deref(), &next_at, remind_at.as_deref()))?;
    todos_changed(&app);
    Ok(())
}

/// 弹窗里明确保留的任务不再每天问（F-06）。
#[tauri::command]
pub fn todo_set_overdue_kept(id: String, kept: bool, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| todos::set_overdue_kept(conn, &id, kept))?;
    todos_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn todo_set_pinned(id: String, pinned: bool, app: AppHandle, db: State<'_, Db>) -> AppResult<Todo> {
    let todo = db.write(|conn| todos::set_pinned(conn, &id, pinned))?;
    todos_changed(&app);
    Ok(todo)
}

#[tauri::command]
pub fn todo_reorder(ids: Vec<String>, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| todos::reorder(conn, &ids))?;
    todos_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn todo_delete(id: String, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| todos::delete(conn, &id))?;
    todos_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn todo_restore(id: String, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| todos::restore(conn, &id))?;
    todos_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn todo_purge(id: String, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| todos::purge(conn, &id))?;
    todos_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn todo_empty_trash(app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(todos::empty_trash)?;
    todos_changed(&app);
    Ok(())
}

// ---------- 标签 ----------

#[tauri::command]
pub fn tags_list(db: State<'_, Db>) -> AppResult<Vec<Tag>> {
    db.read(tags::list)
}

#[tauri::command]
pub fn tag_create(name: String, color: Option<String>, app: AppHandle, db: State<'_, Db>) -> AppResult<Tag> {
    let tag = db.write(|conn| tags::create(conn, &name, color.as_deref()))?;
    todos_changed(&app);
    Ok(tag)
}

#[tauri::command]
pub fn tag_update(id: String, patch: TagPatch, app: AppHandle, db: State<'_, Db>) -> AppResult<Tag> {
    let tag = db.write(|conn| tags::update(conn, &id, &patch))?;
    todos_changed(&app);
    Ok(tag)
}

#[tauri::command]
pub fn tag_delete(id: String, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| tags::delete(conn, &id))?;
    todos_changed(&app);
    Ok(())
}

/// 拖动排序（K-09）。
#[tauri::command]
pub fn tags_reorder(ids: Vec<String>, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| tags::reorder(conn, &ids))?;
    todos_changed(&app);
    Ok(())
}

/// 每个标签的使用计数（K-09）。
#[tauri::command]
pub fn tags_usage(db: State<'_, Db>) -> AppResult<Vec<TagUsage>> {
    db.read(|conn| {
        Ok(tags::usage_counts(conn)?
            .into_iter()
            .map(|(tag_id, count)| TagUsage { tag_id, count })
            .collect())
    })
}

// ---------- 清单 ----------

#[tauri::command]
pub fn lists_list(db: State<'_, Db>) -> AppResult<Vec<TodoList>> {
    db.read(lists::list)
}

#[tauri::command]
pub fn list_create(name: String, color: Option<String>, app: AppHandle, db: State<'_, Db>) -> AppResult<TodoList> {
    let item = db.write(|conn| lists::create(conn, &name, color.as_deref()))?;
    todos_changed(&app);
    Ok(item)
}

/// 编辑清单（K-01）：名称、颜色、“在日期列表中显示”。
#[tauri::command]
pub fn list_update(id: String, patch: ListPatch, app: AppHandle, db: State<'_, Db>) -> AppResult<TodoList> {
    let item = db.write(|conn| lists::update(conn, &id, &patch))?;
    todos_changed(&app);
    Ok(item)
}

/// 固定到侧边（K-03）。
#[tauri::command]
pub fn list_set_pinned(id: String, pinned: bool, app: AppHandle, db: State<'_, Db>) -> AppResult<TodoList> {
    let item = db.write(|conn| lists::set_pinned(conn, &id, pinned))?;
    todos_changed(&app);
    Ok(item)
}

/// 清单里的待办条数（删除确认的提示用，K-07）。
#[tauri::command]
pub fn list_todo_count(id: String, db: State<'_, Db>) -> AppResult<i64> {
    db.read(|conn| lists::todo_count(conn, &id))
}

/// 清单拖动排序（K-05）。
#[tauri::command]
pub fn lists_reorder(ids: Vec<String>, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| lists::reorder(conn, &ids))?;
    todos_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn list_delete(id: String, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| lists::delete(conn, &id))?;
    todos_changed(&app);
    Ok(())
}

// ---------- 数据与备份（R-09 / W-01 / W-04）----------

/// 数据保存位置（W-04），数据页展示、打开目录和复制路径用。
#[tauri::command]
pub fn data_dir(app: AppHandle) -> AppResult<String> {
    Ok(crate::datapath::resolve_str(&app))
}

/// 数据位置信息（设置页展示 + 首次引导询问）
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataLocation {
    /// 当前生效的数据目录
    pub path: String,
    /// 是否便携模式（exe 旁标记）
    pub portable: bool,
    /// 是否用户自选目录
    pub custom: bool,
}

#[tauri::command]
pub fn data_location(app: AppHandle) -> AppResult<DataLocation> {
    let portable = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join("LiteDo.portable").exists()))
        .unwrap_or(false);
    let custom = crate::datapath::custom_dir(&app).is_some();
    Ok(DataLocation { path: crate::datapath::resolve_str(&app), portable, custom })
}

/// 更改数据位置：迁移数据到新目录（干净导出 + 附件/录音/备份），写指针，然后重启应用生效。
#[tauri::command]
pub async fn data_migrate_and_use(app: AppHandle, new_dir: String, db: State<'_, Db>) -> AppResult<String> {
    let trimmed = new_dir.trim().to_string();
    if trimmed.is_empty() {
        return Err(crate::error::AppError::Msg("目录不能为空".into()));
    }
    data_migrate_to(app, db, std::path::PathBuf::from(trimmed)).await
}

/// 迁回默认位置（本次更新）：“用默认位置”用——迁移后清掉 datapath.txt 指针再重启。
#[tauri::command]
pub async fn data_use_default(app: AppHandle, db: State<'_, Db>) -> AppResult<String> {
    // 迁回默认 AppData：迁移后清掉 datapath.txt 指针，再自动重启
    let target = crate::datapath::app_data_pub(&app);
    data_migrate_to(app, db, target).await
}

async fn data_migrate_to(app: AppHandle, db: State<'_, Db>, new_dir: std::path::PathBuf) -> AppResult<String> {
    let target = new_dir;
    std::fs::create_dir_all(&target)?;
    // 1) 数据库干净导出（VACUUM INTO，避免拷 wal）
    // 先导出到临时名再换名：目标已有旧文件（或被占用）时不至于失败，也绝不碰原数据
    let db_file = target.join("litedo.db");
    let db_new = target.join("litedo.db.new");
    let _ = std::fs::remove_file(&db_new);
    db.backup_to(&db_new)?;
    std::fs::rename(&db_new, &db_file)?;
    // 2) 备份、附件、录音一并搬运
    let old = crate::datapath::resolve(&app);
    for sub in ["backups", "attachments", "recordings"] {
        let src = old.join(sub);
        if src.is_dir() {
            let dst = target.join(sub);
            let _ = std::fs::create_dir_all(&dst);
            if let Ok(entries) = std::fs::read_dir(&src) {
                for e in entries.flatten() {
                    let _ = std::fs::copy(e.path(), dst.join(e.file_name()));
                }
            }
        }
    }
    // 3) 指针 + 重启（迁回默认 AppData 时清除指针）
    if target == crate::datapath::app_data_pub(&app) {
        crate::datapath::set_custom_dir(&app, None)?;
    } else {
        crate::datapath::set_custom_dir(&app, Some(&target))?;
    }
    app.restart();
    #[allow(unreachable_code)]
    Ok(target.to_string_lossy().into_owned())
}

/// 导出备份（W-01）：VACUUM INTO 生成整库快照（待办、清单、标签、设置全在里面），
/// 是带时间戳的完整副本，恢复时整体替换。目标文件已存在时 SQLite 会报错，让用户换个名字。
/// VACUUM 不能在事务里跑，所以直接拿连接，不走 db.write。
#[tauri::command]
pub fn backup_export(path: String, db: State<'_, Db>) -> AppResult<()> {
    let conn = db.connection();
    conn?.execute("VACUUM INTO ?1", [&path])?;
    Ok(())
}

/// 在资源管理器里打开数据目录（W-04）。
#[tauri::command]
pub fn open_data_dir(app: AppHandle) -> AppResult<()> {
    let dir = crate::datapath::resolve(&app);
    std::process::Command::new("explorer")
        .arg(dir.as_os_str())
        .spawn()
        .map_err(|_| crate::error::AppError::Msg("无法打开数据目录".into()))?;
    Ok(())
}

/// 检查备份（W-02 第一步）：确认是 LiteDo 的库快照，返回备份时间给确认框显示。
#[tauri::command]
pub fn backup_check(path: String) -> AppResult<Value> {
    let check = rusqlite::Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let count: i64 = check.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('todos','lists','tags','app_settings')",
        [],
        |row| row.get(0),
    )?;
    if count < 4 {
        return Err(crate::error::AppError::Msg("这不是 LiteDo 的备份文件".into()));
    }
    let modified = std::fs::metadata(&path)?.modified()?;
    let time: chrono::DateTime<chrono::Local> = modified.into();
    Ok(json!({ "time": time.format("%Y-%m-%d %H:%M").to_string() }))
}

// ---------- 检索和导出（V 组） ----------

/// 打开检索和导出窗口。
#[tauri::command]
pub async fn search_export_toggle(app: AppHandle) -> AppResult<bool> {
    crate::search_export::open(&app)?;
    Ok(true)
}

/// 关闭检索和导出窗口（点 × 只是隐藏）。
#[tauri::command]
pub fn search_export_hide(window: WebviewWindow) -> AppResult<()> {
    crate::search_export::hide(&window)
}

/// 打开文件或文件夹（V-04 的"打开文件/打开文件夹"）。文件用系统默认程序，文件夹用资源管理器。
#[tauri::command]
pub fn open_path(path: String) -> AppResult<()> {
    std::process::Command::new("explorer")
        .arg(&path)
        .spawn()
        .map_err(|_| crate::error::AppError::Msg("无法打开".into()))?;
    Ok(())
}

/// 按条件检索待办（V-01/V-02）。
#[tauri::command]
pub fn search_todos(query: crate::search_export_data::SearchQuery, db: State<'_, Db>) -> AppResult<Vec<crate::search_export_data::SearchRow>> {
    db.read(|conn| crate::search_export_data::search(conn, &query))
}

/// 导出勾选的待办（V-03/V-04/V-05）。rows 由前端把检索结果按勾选过滤后传回。
// ---------- 便签（L/M/N 组） ----------

#[tauri::command]
pub fn notes_list(db: State<'_, Db>) -> AppResult<Vec<crate::notes::Note>> {
    db.read(|conn| crate::notes::list(conn))
}

#[tauri::command]
pub fn notes_create(kind: String, title: String, app: AppHandle, db: State<'_, Db>) -> AppResult<crate::notes::Note> {
    let note = db.write(|conn| crate::notes::create(conn, &kind, &title))?;
    todos_changed(&app);
    Ok(note)
}

#[tauri::command]
pub fn notes_update(id: String, patch: crate::notes::NotePatch, app: AppHandle, db: State<'_, Db>) -> AppResult<crate::notes::Note> {
    let content_for_history = patch.content.clone();
    let note = db.write(|conn| {
        let note = crate::notes::update_note(conn, &id, patch)?;
        if let Some(c) = content_for_history {
            crate::notes::history_add(conn, &id, &c)?;
        }
        Ok(note)
    })?;
    todos_changed(&app);
    Ok(note)
}

#[tauri::command]
pub fn notes_trash(id: String, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::notes::trash(conn, &id))?;
    todos_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn notes_restore(id: String, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::notes::restore(conn, &id))?;
    todos_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn notes_purge(id: String, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::notes::purge(conn, &id))?;
    todos_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn notes_records(noteId: String, archived: Option<bool>, db: State<'_, Db>) -> AppResult<Vec<crate::notes::NoteRecord>> {
    let archived = archived.unwrap_or(false);
    db.read(|conn| crate::notes::list_records(conn, &noteId, archived))
}

/// 归档/恢复一条时间轴记录（本次更新）。
#[tauri::command]
pub fn notes_set_record_archived(noteId: String, recordId: String, archived: bool, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::notes::set_record_archived(conn, &noteId, &recordId, archived))?;
    let _ = app.emit(crate::TODOS_CHANGED, ());
    Ok(())
}

/// 时间轴记录的关联（本次更新）：一条便签下全部记录的关联（带目标标题）。
#[tauri::command]
pub fn notes_record_links(noteId: String, db: State<'_, Db>) -> AppResult<Vec<crate::notes::RecordLink>> {
    db.read(|conn| crate::notes::record_links_for_note(conn, &noteId))
}

/// 覆盖式保存一条记录的关联。
#[tauri::command]
pub fn notes_record_links_set(
    recordId: String,
    links: Vec<crate::notes::RecordLinkInput>,
    app: AppHandle,
    db: State<'_, Db>,
) -> AppResult<()> {
    db.write(|conn| crate::notes::record_links_set(conn, &recordId, &links))?;
    let _ = app.emit(crate::TODOS_CHANGED, ());
    Ok(())
}

/// 时间轴自动归档规则（本次更新）：读取，没有就给默认值。
#[tauri::command]
pub fn timeline_rule_get(noteId: String, db: State<'_, Db>) -> AppResult<crate::notes::ArchiveRule> {
    db.read(|conn| crate::notes::archive_rule_get(conn, &noteId))
}

/// 时间轴自动归档规则：保存。
#[tauri::command]
pub fn timeline_rule_save(rule: crate::notes::ArchiveRule, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    let total = db.write(|conn| {
        crate::notes::archive_rule_save(conn, &rule)?;
        crate::notes::archive_run_note(conn, &rule)
    })?;
    let _ = total;
    let _ = app.emit(crate::TODOS_CHANGED, ());
    Ok(())
}

/// 后台巡检入口：把到点该跑的自动归档规则都跑一遍（定时线程 + 启动补做共用）。
pub fn timeline_archive_tick(db: &State<'_, Db>) -> AppResult<(usize, usize)> {
    db.write(|conn| crate::notes::archive_tick(conn))
}

#[tauri::command]
pub fn notes_add_record(noteId: String, input: crate::notes::RecordInput, app: AppHandle, db: State<'_, Db>) -> AppResult<crate::notes::NoteRecord> {
    let record = db.write(|conn| crate::notes::add_record(conn, &noteId, &input))?;
    todos_changed(&app);
    Ok(record)
}

#[tauri::command]
pub fn notes_update_record(noteId: String, recordId: String, input: crate::notes::RecordInput, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::notes::update_record(conn, &noteId, &recordId, &input))?;
    todos_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn notes_delete_record(noteId: String, recordId: String, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::notes::delete_record(conn, &noteId, &recordId))?;
    todos_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn notes_set_tags(id: String, tagIds: Vec<String>, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::notes::set_tags(conn, &id, &tagIds))?;
    todos_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn notes_reorder(ids: Vec<String>, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::notes::reorder(conn, &ids))?;
    todos_changed(&app);
    Ok(())
}

/// 复制便签（对齐原版右键"复制"）：正文/标签/分组/附件/时间轴记录整份拷贝，标题加"副本"。
#[tauri::command]
pub fn notes_duplicate(app: AppHandle, id: String, db: State<'_, Db>) -> AppResult<crate::notes::Note> {
    let created_at = crate::timeutil::now_stamp();
    let note = db.write(|conn| crate::notes::duplicate(conn, &id, &created_at))?;
    // 附件文件跟着搬一份
    let src = crate::datapath::resolve(&app).join("attachments").join(&id);
    let dest = crate::datapath::resolve(&app).join("attachments").join(&note.id);
    if src.is_dir() {
        let _ = std::fs::create_dir_all(&dest);
        if let Ok(entries) = std::fs::read_dir(&src) {
            for entry in entries.flatten() {
                let _ = std::fs::copy(entry.path(), dest.join(entry.file_name()));
            }
        }
    }
    todos_changed(&app);
    Ok(note)
}

/// 隐藏锁：标记/解除某张便签。
#[tauri::command]
pub fn notes_set_locked(id: String, locked: bool, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::notes::set_locked(conn, &id, locked))?;
    todos_changed(&app);
    Ok(())
}

// ---- 隐藏锁密码（privacy-lock，对齐原版）----

/// 首次设置密码（要在设置某张便签的隐藏锁之前）。
#[tauri::command]
pub fn privacy_lock_setup(password: String, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::settings::privacy_setup(conn, &password))
}

/// 校验密码（解锁便签用）。
#[tauri::command]
pub fn privacy_lock_verify(password: String, db: State<'_, Db>) -> AppResult<bool> {
    db.read(|conn| Ok(crate::settings::privacy_verify(conn, &password)))
}

/// 解除隐私锁：清密码 + 全部便签解锁。
#[tauri::command]
pub fn privacy_lock_clear(password: String, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::settings::privacy_clear(conn, &password))?;
    todos_changed(&app);
    Ok(())
}

/// 隐私锁是否已设置密码。
#[tauri::command]
pub fn privacy_lock_status(db: State<'_, Db>) -> AppResult<bool> {
    Ok(db.read(|conn| crate::settings::load(conn).map(|s| crate::settings::privacy_configured(&s)))?)
}

/// 导出文本文件（便签导出等）：前端拼好纯文本，这里只负责落盘。
#[tauri::command]
pub fn export_text_file(path: String, content: String) -> AppResult<()> {
    if path.trim().is_empty() {
        return Err(AppError::Msg("导出路径不能为空".into()));
    }
    std::fs::write(&path, content.as_bytes())?;
    Ok(())
}

#[tauri::command]
pub fn export_search_results(rows: Vec<crate::search_export_data::SearchRow>, format: String, path: String, db: State<'_, Db>) -> AppResult<usize> {
    let generated = crate::timeutil::now_stamp().replace("T", " ");
    db.read(|_conn| crate::search_export_data::export(&rows, &format, &path, &generated))
}

/// 导出可阅读副本（W-03）：整库待办渲染成一个静态 HTML，只用于查看，不能导回应用。
#[tauri::command]
pub fn export_readable(path: String, db: State<'_, Db>) -> AppResult<()> {
    let html = db.read(|conn| crate::readable::render(conn, &crate::timeutil::now_stamp()))?;
    std::fs::write(&path, html)?;
    Ok(())
}

/// 读走恢复说明（W-05）：启动时数据库异常恢复后，lib.rs 把说明写到标记文件里，
/// 主面板启动后调这个命令读出来弹提示，读完即删。
#[tauri::command]
pub fn consume_recovery_notice(app: AppHandle) -> AppResult<Option<String>> {
    let path = crate::datapath::resolve(&app).join("recovery-notice.txt");
    match std::fs::read_to_string(&path) {
        Ok(message) => {
            let _ = std::fs::remove_file(&path);
            Ok(Some(message))
        }
        Err(_) => Ok(None),
    }
}

/// 导入备份（W-02 第二步，确认后调用）：整体还原。
/// 在锁内先把活连接换成内存库（旧连接随之关闭、文件锁释放），覆盖数据库文件并清掉
/// WAL 残留，再重新打开正式库（旧备份顺势补迁移）；随后把本机设置写回（原版：本机设置保持不变）。
#[tauri::command]
pub fn backup_apply(path: String, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    // 先按只读方式再验一遍，避免把坏文件盖到正式库上
    {
        let check = rusqlite::Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let count: i64 = check.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('todos','lists','tags','app_settings')",
            [],
            |row| row.get(0),
        )?;
        if count < 4 {
            return Err(crate::error::AppError::Msg("这不是 LiteDo 的备份文件".into()));
        }
    }
    // 本机设置留底，还原后写回
    let keep = db.read(crate::settings::load)?;

    let db_path = crate::datapath::resolve(&app).join("litedo.db");
    let mut guard = db.connection()?;
    // 活连接换成内存库：赋值的同时旧连接被丢弃，数据库文件解锁
    *guard = rusqlite::Connection::open_in_memory()?;
    std::fs::copy(&path, &db_path)?;
    let _ = std::fs::remove_file(db_path.with_extension("db-wal"));
    let _ = std::fs::remove_file(db_path.with_extension("db-shm"));
    *guard = crate::db::open_connection(&db_path)?;
    drop(guard);

    db.write(|conn| crate::settings::save(conn, &keep))?;
    let _ = app.emit(crate::SETTINGS_CHANGED, ());
    let _ = app.emit(crate::TODOS_CHANGED, ());
    Ok(())
}

// ---------- 设置 ----------

/// 本机已装字体的显示名（Q-05），给设置的"字体"下拉用。
#[tauri::command]
pub fn fonts_list() -> AppResult<Vec<String>> {
    Ok(crate::fonts::list())
}

/// 检查更新（R-10 / X-01）。LiteDo 目前没有发布源，检查只记录时间并返回"已是最新"；
/// 接入真实发布源后，在这里请求版本清单并和当前版本比较。
#[tauri::command]
pub fn update_check(app: AppHandle, db: State<'_, Db>) -> AppResult<Value> {
    let now = crate::timeutil::now_stamp();
    let next = db.write(|conn| {
        let mut settings = settings::load(conn)?;
        settings.update_last_check = Some(now.clone());
        settings::save(conn, &settings)
    })?;
    let _ = app.emit(crate::SETTINGS_CHANGED, ());
    let _ = next;
    Ok(json!({ "latest": null, "checkedAt": now }))
}

#[tauri::command]
pub fn settings_get(db: State<'_, Db>) -> AppResult<Settings> {
    db.read(settings::load)
}

/// 修改设置并立刻让需要生效的部分生效。
/// 这个命令可能从任何窗口调进来，所以一律按主面板来处理，不用调用者自己的窗口。
/// 改贴边方式时可能要新建感应条窗口，所以不能在主线程上跑（见 calendar_toggle 的说明）。
#[tauri::command(async)]
pub fn settings_patch(changes: Value, app: AppHandle, db: State<'_, Db>) -> AppResult<Settings> {
    let previous = db.read(settings::load)?;
    let next = db.write(|conn| settings::patch(conn, &changes))?;
    if let Some(main) = app.get_webview_window(window::MAIN) {
        if let Err(error) = window::apply(&main, &next) {
            return Err(error);
        }
        // 贴边方式（贴哪一边、收起后保留页签还是完全隐藏）变了：先把面板展开；
        // 面板原来就贴在边上的，贴的边换了就挪到新的边上。
        // 原来浮在别处的不动：原版是让用户自己把面板拖到对应的屏幕边缘。
        let dock_changed = previous.dock_side != next.dock_side || previous.dock_mode != next.dock_mode;
        if dock_changed {
            let was_at_edge = previous.is_collapsed() || window::is_docked(&main, previous.dock_side)?;
            if previous.is_collapsed() {
                window::expand(&app)?;
            }
            if previous.dock_side != next.dock_side && was_at_edge {
                window::redock(&main, previous.dock_side, next.dock_side)?;
            }
        }
        // 模式切回“保留页签”时收掉可能残留的感应条（完全隐藏 → 保留页签的孤儿状态）
        if next.dock_mode == DockMode::Tab {
            sentinel::hide(&app)?;
        }
        // 页签栏宽度变了（A-20）：收起中的左右贴边窗口跟着改宽，重新贴边
        if previous.rail_width != next.rail_width
            && next.is_collapsed()
            && next.dock_mode == DockMode::Tab
            && next.dock_side != DockSide::Top
        {
            let width = next.rail_width as f64;
            let height = next.window.height;
            if let Some(window) = app.get_webview_window(window::MAIN) {
                let _ = window.set_size(tauri::LogicalSize::new(width, height));
                let _ = window::place_at_edge(&window, next.dock_side, (width, height));
            }
        }
    }
    // 快捷键可能改了：按新设置整体重注册（S 组）
    crate::shortcuts::apply(&app, &next);
    let _ = app.emit(SETTINGS_CHANGED, ());
    Ok(next)
}

// ---------- 主面板窗口 ----------

#[tauri::command]
pub fn dock_state(app: AppHandle) -> AppResult<window::DockState> {
    window::state(&app)
}

/// 收起（A-06 到 A-09）。“完全隐藏”时要新建感应条窗口，所以在线程池上跑。
/// `strip_width`：顶部贴边时页签栏横着的宽度；`strip_height`：左右贴边时页签内容的高，都由界面量好传进来。
#[tauri::command(async)]
pub fn window_collapse(app: AppHandle, strip_width: Option<f64>, strip_height: Option<f64>) -> AppResult<window::DockState> {
    window::collapse(&app, strip_width, strip_height)
}

/// 收起后把贴边条窗口缩回页签内容那么高（多余的透明窗口会挡住桌面点不了）。
#[tauri::command(async)]
pub fn window_restrip(app: AppHandle, strip_width: Option<f64>, strip_height: Option<f64>) -> AppResult<()> {
    window::restrip(&app, strip_width, strip_height)
}

/// 展开。贴边后鼠标移进来就会走到这里。标成 async：同步命令在主线程上跑，
/// 撞上窗口拖动循环（按下页签拖动的那种）时只能一直排队，前端的展开请求会吊住。
#[tauri::command(async)]
pub fn window_expand(app: AppHandle) -> AppResult<window::DockState> {
    window::expand(&app)
}

/// 点右上角的 ×：隐藏到托盘（PN-13）。边缘上的感应条也收掉，不然鼠标碰到又会把面板叫出来。
#[tauri::command]
pub fn window_hide(window: WebviewWindow, app: AppHandle) -> AppResult<()> {
    sentinel::hide(&app)?;
    window::hide(&window)
}

/// 恢复默认大小和位置：480×680，按设置的贴边方式重新贴边（PN-25）。
#[tauri::command]
pub fn window_reset_layout(app: AppHandle) -> AppResult<window::DockState> {
    window::reset(&app)
}

#[tauri::command]
pub fn window_minimize(window: WebviewWindow) -> AppResult<()> {
    window.minimize()?;
    Ok(())
}

/// 最大化或还原，返回现在是否最大化。
#[tauri::command]
pub fn window_toggle_maximize(window: WebviewWindow) -> AppResult<bool> {
    if window.is_maximized()? {
        window.unmaximize()?;
        Ok(false)
    } else {
        window.maximize()?;
        Ok(true)
    }
}

/// 头像菜单里的“关闭应用”：整个程序退出，退出后不再提醒（PN-03、PN-29）。
#[tauri::command]
pub fn app_quit(app: AppHandle) {
    app.exit(0)
}

// ---------- 日历视图 ----------

/// 打开或收起日历视图，返回现在是否显示（CL-01）。
///
/// 新建窗口不能在主线程上同步做：Tauri 里普通的命令跑在主线程，在那儿建窗口会死锁
/// （窗口只建了一半，之后的调用全卡住）。标成 async 后它在线程池上执行。
#[tauri::command(async)]
pub fn calendar_toggle(app: AppHandle) -> AppResult<bool> {
    calendar::toggle(&app)
}

#[tauri::command]
pub fn calendar_hide(window: WebviewWindow) -> AppResult<()> {
    calendar::hide(&window)
}

// ---------- 设置窗口 ----------

/// 打开（或提到前面）设置窗口。建窗口不能在主线程上同步做，标成 async。
#[tauri::command(async)]
pub fn settings_window_toggle(app: AppHandle) -> AppResult<bool> {
    settings_window::open(&app)?;
    Ok(true)
}

#[tauri::command]
pub fn settings_window_hide(window: WebviewWindow) -> AppResult<()> {
    settings_window::hide(&window)
}

// ---------- 标签管理窗口 ----------

/// 打开（或提到前面）标签管理窗口（K-09）。建窗口不能在主线程上同步做，标成 async。
#[tauri::command(async)]
pub fn tags_window_toggle(app: AppHandle) -> AppResult<bool> {
    tags_window::open(&app)?;
    Ok(true)
}

#[tauri::command]
pub fn tags_window_hide(window: WebviewWindow) -> AppResult<()> {
    tags_window::hide(&window)
}


/// 日历视图自己的透明度，0 到 1，和主面板互不影响。返回存下来的值。
#[tauri::command]
pub fn calendar_set_opacity(value: f64, db: State<'_, Db>) -> AppResult<f64> {
    let next = db.write(|conn| settings::patch(conn, &json!({ "calendar": { "opacity": value } })))?;
    Ok(next.calendar.opacity)
}

#[tauri::command]
pub fn calendar_set_pinned(value: bool, window: WebviewWindow, db: State<'_, Db>) -> AppResult<bool> {
    let next = db.write(|conn| settings::patch(conn, &json!({ "calendar": { "pinned": value } })))?;
    window.set_always_on_top(next.calendar.pinned)?;
    Ok(next.calendar.pinned)
}


// ---- 便签库（N 组）：分组、侧边显示、归档 ----

#[tauri::command]
pub fn note_groups_list(db: State<'_, Db>) -> AppResult<Vec<crate::notes::Group>> {
    db.read(|conn| crate::notes::groups_list(conn))
}

#[tauri::command]
pub fn note_group_create(name: String, db: State<'_, Db>) -> AppResult<crate::notes::Group> {
    db.write(|conn| crate::notes::group_create(conn, &name))
}

#[tauri::command]
pub fn note_group_rename(id: String, name: String, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::notes::group_rename(conn, &id, &name))
}

#[tauri::command]
pub fn note_group_set_pinned(id: String, pinned: bool, db: State<'_, Db>) -> AppResult<()> {
    let conn = db.connection()?;
    crate::notes::group_set_pinned(&conn, &id, pinned)
}

#[tauri::command]
pub fn note_group_delete(id: String, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::notes::group_delete(conn, &id))
}

#[tauri::command]
pub fn notes_set_group(id: String, group_id: Option<String>, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::notes::set_group(conn, &id, group_id.as_deref()))
}

#[tauri::command]
pub fn notes_set_side(id: String, show: bool, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::notes::set_side(conn, &id, show))
}

#[tauri::command]
pub fn notes_set_archived(id: String, archived: bool, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::notes::set_archived(conn, &id, archived))
}

#[tauri::command]
pub fn notes_set_side_all(show: bool, db: State<'_, Db>) -> AppResult<()> {
    db.write(|conn| crate::notes::set_side_all(conn, show))
}


#[tauri::command]
pub fn notes_get(id: String, db: State<'_, Db>) -> AppResult<Option<crate::notes::Note>> {
    db.read(|conn| crate::notes::get(conn, &id))
}

// ---- L-17 附件（文件存 app_data/attachments/<note_id>/，元数据在 notes.attachments）----

use crate::notes::AttachMeta;

const ATTACH_LIMIT: i64 = 30 * 1024 * 1024;

fn attach_dir(app: &AppHandle, note_id: &str) -> AppResult<std::path::PathBuf> {
    let dir = crate::datapath::resolve(&app)
        .join("attachments")
        .join(note_id);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

#[tauri::command]
pub async fn note_attachment_add(app: AppHandle, id: String, paths: Vec<String>, db: State<'_, Db>) -> AppResult<Vec<AttachMeta>> {
    let mut list = db.read(|conn| crate::notes::attachments_of(conn, &id))?;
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
pub async fn note_attachment_remove(app: AppHandle, id: String, name: String, db: State<'_, Db>) -> AppResult<Vec<AttachMeta>> {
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
pub async fn note_window_open(app: AppHandle, id: String, db: State<'_, Db>) -> AppResult<()> {
    let label = format!("note-{}", id);
    if let Some(win) = app.get_webview_window(&label) {
        let _ = win.set_focus();
        return Ok(());
    }
    let title = db
        .read(|conn| crate::notes::get(conn, &id))?
        .map(|n| n.title)
        .unwrap_or_else(|| "便签".into());
    let init = format!(
        "window.__LITEDO_WINDOW = 'note-window'; window.__LITEDO_NOTE_ID = {};",
        serde_json::to_string(&id).unwrap_or_else(|_| "\"\"".into())
    );
    tauri::WebviewWindowBuilder::new(&app, &label, tauri::WebviewUrl::App("index.html".into()))
        .disable_drag_drop_handler()
        .title(format!("{} - LiteDo 便签", title))
        .inner_size(430.0, 560.0)
        .min_inner_size(300.0, 260.0)
        .initialization_script(&init)
        .build()?;
    Ok(())
}


// ---- PDF 走系统打印（WebView2 打印对话框里有“另存为 PDF”）----

#[tauri::command]
pub fn search_print_html(rows: Vec<crate::search_export_data::SearchRow>) -> AppResult<String> {
    let generated = crate::timeutil::now_stamp();
    Ok(crate::search_export_data::render_html(&rows, &generated))
}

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

// ---- 飞书集成（每日日志推草稿）----

/// 授权状态：配没配凭证、授没授权、授权用户、令牌到期、日志文件夹名。
#[tauri::command]
pub fn feishu_status(app: AppHandle) -> AppResult<crate::feishu::FeishuStatus> {
    crate::feishu::status(&app)
}

/// 发起浏览器授权（本地回环回调收授权码）。命令立刻返回，结果走 feishu-auth-changed 事件。
#[tauri::command(async)]
pub fn feishu_authorize(app: AppHandle) -> AppResult<()> {
    crate::feishu::start_authorize(&app)
}

/// 解除授权：删掉本地令牌文件。飞书侧的应用授权要用户自己在开放平台管理。
#[tauri::command]
pub fn feishu_disconnect(app: AppHandle) -> AppResult<()> {
    crate::feishu::disconnect(&app)
}

/// 推送一篇日志：个人云空间的日志文件夹里导入一篇新文档（仅自己可见 = 草稿）。
/// 网络调用是阻塞的，丢到阻塞线程池里跑，别占异步运行时的工作线程。
#[tauri::command(async)]
pub async fn feishu_push_daily_log(
    app: AppHandle,
    day: String,
    title: String,
    markdown: String,
) -> AppResult<crate::feishu::PushOutcome> {
    if !crate::timeutil::is_date(&day) {
        return Err(AppError::Msg("日期格式不对".into()));
    }
    tauri::async_runtime::spawn_blocking(move || crate::feishu::push_daily_log(&app, &day, &title, &markdown))
        .await
        .map_err(|_| AppError::Msg("推送任务没有跑完，请重试".into()))?
}

/// 日志插图：图片拷进数据目录（daily-log-images/<day>/），返回 markdown 占位符。
#[tauri::command]
pub fn daily_log_image_add(day: String, paths: Vec<String>, app: AppHandle) -> AppResult<Vec<String>> {
    if !crate::timeutil::is_date(&day) {
        return Err(AppError::Msg("日期格式不对".into()));
    }
    let dir = crate::datapath::resolve(&app)
        .join("daily-log-images")
        .join(&day);
    std::fs::create_dir_all(&dir)?;
    let mut placeholders = Vec::new();
    for p in &paths {
        let src = std::path::Path::new(p);
        let ext = src
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_else(|| "png".into());
        if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
            return Err(AppError::Msg("只支持 PNG/JPG/WebP 图片".into()));
        }
        let size = src.metadata()?.len();
        if size > 10 * 1024 * 1024 {
            return Err(AppError::Msg("图片不能超过 10MB".into()));
        }
        let name = format!("{}.{}", uuid::Uuid::new_v4().simple(), ext);
        std::fs::copy(src, dir.join(&name))?;
        placeholders.push(format!("litedo-log:{name}"));
    }
    Ok(placeholders)
}

/// 打开一个网页链接（飞书文档链接用）。
#[tauri::command]
pub fn feishu_open_url(url: String) -> AppResult<()> {
    crate::feishu::open_url(&url)
}

// ---- 每日日志 ----

/// 收集某天的工作内容素材（完成 + 计划），拼模板由前端做。
#[tauri::command]
pub fn daily_log_collect(day: String, db: State<'_, Db>) -> AppResult<Vec<crate::daily_log::CollectedRow>> {
    if !crate::timeutil::is_date(&day) {
        return Err(AppError::Msg("日期格式不对".into()));
    }
    db.read(|conn| crate::daily_log::collect(conn, &day))
}

#[tauri::command]
pub fn daily_log_get(day: String, db: State<'_, Db>) -> AppResult<Option<crate::daily_log::DailyLogRecord>> {
    db.read(|conn| crate::daily_log::get(conn, &day))
}

/// 保存正文。feishu_* 传 null 表示保持原值（编辑不该抹掉推送记录）。
#[tauri::command]
pub fn daily_log_save(
    day: String,
    markdown: String,
    feishu_url: Option<String>,
    feishu_token: Option<String>,
    pushed_at: Option<String>,
    db: State<'_, Db>,
) -> AppResult<crate::daily_log::DailyLogRecord> {
    if !crate::timeutil::is_date(&day) {
        return Err(AppError::Msg("日期格式不对".into()));
    }
    db.write(|conn| crate::daily_log::save(conn, &day, &markdown, feishu_url, feishu_token, pushed_at))
}

#[tauri::command]
pub fn daily_log_list(db: State<'_, Db>) -> AppResult<Vec<crate::daily_log::DailyLogRecord>> {
    db.read(|conn| crate::daily_log::list(conn, 60))
}

/// 删除某天的本地日志存档（不影响已推送的飞书文档），当天的插图文件一并清掉。
#[tauri::command]
pub fn daily_log_remove(day: String, app: AppHandle, db: State<'_, Db>) -> AppResult<()> {
    if !crate::timeutil::is_date(&day) {
        return Err(AppError::Msg("日期格式不对".into()));
    }
    db.write(|conn| crate::daily_log::remove(conn, &day))?;
    let image_dir = crate::datapath::resolve(&app).join("daily-log-images").join(&day);
    if image_dir.is_dir() {
        let _ = std::fs::remove_dir_all(&image_dir);
    }
    Ok(())
}

/// 打开或隐藏每日日志窗口。
#[tauri::command(async)]
pub fn daily_log_toggle(app: AppHandle) -> AppResult<bool> {
    crate::daily_log_window::open(&app)?;
    Ok(true)
}

#[tauri::command]
pub fn daily_log_hide(window: WebviewWindow) -> AppResult<()> {
    if window.label() == crate::daily_log_window::LABEL {
        crate::daily_log_window::hide(&window)?;
    }
    Ok(())
}
