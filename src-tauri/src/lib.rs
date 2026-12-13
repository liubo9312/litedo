//! LiteDo 的 Rust 端入口。

mod calendar;
mod settings_window;
mod tags_window;
mod commands;
mod daily_log;
mod daily_log_window;
mod datapath;
mod docx;
mod db;
mod error;
mod feishu;
mod fonts;
mod lists;
mod notes;
mod readable;
mod sentinel;
mod search_export;
mod search_export_data;
mod settings;
mod repeat;
mod shortcuts;
mod tags;
mod templates;
mod timeutil;
mod todos;
mod tray;
mod window;

use tauri::{Emitter, Manager, RunEvent, WindowEvent};

/// 待办、标签或清单有改动。所有窗口听到后重新取数。
pub const TODOS_CHANGED: &str = "todos-changed";
/// 设置有改动。
pub const SETTINGS_CHANGED: &str = "settings-changed";

pub fn run() {
    tauri::Builder::default()
        // 必须排在第一个插件：再次启动时不新开一份，把已有的面板显示出来（PN-27）。
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            // 带上这个参数，开机自启的那次能识别出来（配合“开机启动后隐藏到托盘”）
            Some(vec!["--autostart"]),
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_single_instance::init(|handle, _args, _cwd| window::show(handle)))
        .invoke_handler(tauri::generate_handler![
            commands::todos_list,
            commands::todos_range,
            commands::calendar_counts,
            commands::todo_trash,
            commands::todo_create,
            commands::todo_update,
            commands::todo_set_done,
            commands::todo_set_step_done,
            commands::todo_move_repeat_once,
            commands::todo_set_completed_at,
            commands::overdue_ask_list,
            commands::reminders_due,
            commands::reminder_dismiss,
            commands::reminder_snooze,
            commands::todo_set_overdue_kept,
            commands::todo_set_pinned,
            commands::todo_reorder,
            commands::todo_delete,
            commands::todo_restore,
            commands::todo_purge,
            commands::todo_empty_trash,
            commands::tags_list,
            commands::tag_create,
            commands::tag_update,
            commands::tag_delete,
            commands::tags_reorder,
            commands::tags_usage,
            commands::tags_window_toggle,
            commands::search_export_toggle,
            commands::search_export_hide,
            commands::open_path,
            commands::search_todos,
            commands::export_search_results,
            commands::tags_window_hide,
            commands::lists_list,
            commands::list_create,
            commands::list_update,
            commands::list_set_pinned,
            commands::list_todo_count,
            commands::list_delete,
            commands::lists_reorder,
            commands::fonts_list,
            commands::update_check,
            commands::data_use_default,
            commands::data_dir,
            commands::data_location,
            commands::data_migrate_and_use,
            commands::backup_export,
            commands::backup_check,
            commands::backup_apply,
            commands::notes_list,
            commands::notes_create,
            commands::notes_update,
            commands::notes_trash,
            commands::notes_restore,
            commands::notes_purge,
            commands::notes_records,
            commands::notes_set_record_archived,
            commands::notes_record_links,
            commands::notes_record_links_set,
            commands::timeline_rule_get,
            commands::timeline_rule_save,
            commands::notes_add_record,
            commands::notes_update_record,
            commands::notes_delete_record,
            commands::notes_set_tags,
            commands::note_groups_list,
            commands::note_group_create,
            commands::note_group_rename,
            commands::note_group_delete,
            commands::note_group_set_pinned,
            commands::notes_set_group,
            commands::notes_set_side,
            commands::notes_set_archived,
            commands::notes_set_side_all,
            commands::note_attachment_add,
            commands::note_attachment_remove,
            commands::note_attachment_open,
            commands::note_attachment_save_as,
            commands::note_history_list,
            commands::note_history_restore,
            commands::note_window_open,
            commands::notes_get,
            commands::template_list,
            commands::search_print_html,
            commands::template_create,
            commands::template_update,
            commands::template_delete,
            commands::notes_reorder,
            commands::notes_duplicate,
            commands::notes_set_locked,
            commands::privacy_lock_setup,
            commands::privacy_lock_verify,
            commands::privacy_lock_clear,
            commands::privacy_lock_status,
            commands::export_text_file,
            commands::export_readable,
            commands::consume_recovery_notice,
            commands::open_data_dir,
            commands::settings_get,
            commands::settings_patch,
            commands::dock_state,
            commands::window_collapse,
            commands::window_restrip,
            commands::window_expand,
            commands::window_hide,
            commands::window_reset_layout,
            commands::window_minimize,
            commands::window_toggle_maximize,
            commands::app_quit,
            commands::calendar_toggle,
            commands::settings_window_toggle,
            commands::settings_window_hide,
            commands::calendar_hide,
            commands::calendar_set_opacity,
            commands::calendar_set_pinned,
            commands::feishu_status,
            commands::feishu_authorize,
            commands::feishu_disconnect,
            commands::feishu_push_daily_log,
            commands::feishu_open_url,
            commands::daily_log_collect,
            commands::daily_log_get,
            commands::daily_log_save,
            commands::daily_log_list,
            commands::daily_log_remove,
            commands::daily_log_image_add,
            commands::daily_log_toggle,
            commands::daily_log_hide,
        ])
        .setup(|app| {
            // 数据目录：便携模式（exe 旁有 LiteDo.portable）时用 exe 旁的 data，否则系统 AppData
            let data_dir = datapath::resolve(app.handle());
            let db_path = data_dir.join("litedo.db");
            // 数据库打不开（W-05：多半是损坏）时，隔离原文件，从最近的自动备份恢复；没有就新建一份并提示。
            let mut recovery_notice: Option<String> = None;
            let db = match db::open(&db_path) {
                Ok(db) => db,
                Err(_) => {
                    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
                    let _ = std::fs::rename(&db_path, data_dir.join(format!("litedo.db.corrupt-{stamp}")));
                    let _ = std::fs::remove_file(data_dir.join("litedo.db-wal"));
                    let _ = std::fs::remove_file(data_dir.join("litedo.db-shm"));
                    // 从最新往前找能打开、且带核心表的备份
                    let mut candidates: Vec<std::path::PathBuf> = std::fs::read_dir(data_dir.join("backups"))
                        .map(|entries| {
                            entries
                                .filter_map(|entry| entry.ok())
                                .map(|entry| entry.path())
                                .filter(|path| path.extension().map(|ext| ext == "db").unwrap_or(false))
                                .collect()
                        })
                        .unwrap_or_default();
                    candidates.sort();
                    candidates.reverse();
                    let mut restored: Option<crate::db::Db> = None;
                    for candidate in candidates {
                        let usable = rusqlite::Connection::open_with_flags(&candidate, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                            .and_then(|check| {
                                check.query_row(
                                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('todos','lists','tags','app_settings')",
                                    [],
                                    |row| row.get::<_, i64>(0),
                                )
                            })
                            .map(|count| count >= 4)
                            .unwrap_or(false);
                        if !usable {
                            continue;
                        }
                        let _ = std::fs::copy(&candidate, &db_path);
                        if let Ok(db) = db::open(&db_path) {
                            let name = candidate.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                            recovery_notice =
                                Some(format!("检测到数据库异常，已从备份 {name} 恢复；原文件已隔离保留。"));
                            restored = Some(db);
                            break;
                        }
                    }
                    if let Some(db) = restored {
                        db
                    } else {
                        recovery_notice =
                            Some("检测到数据库异常，原文件已隔离保留；没有可用的备份，已新建一份数据。".into());
                        db::open(&db_path)?
                    }
                }
            };
            // 启动自动备份（W-05 的恢复来源）：每天一份，保留最近 7 份
            let backups_dir = data_dir.join("backups");
            let _ = std::fs::create_dir_all(&backups_dir);
            let today = chrono::Local::now().format("litedo-auto-%Y%m%d.db").to_string();
            if let Err(error) = db.backup_to(&backups_dir.join(&today)) {
                eprintln!("自动备份失败：{error}");
            }
            let mut autos: Vec<std::path::PathBuf> = std::fs::read_dir(&backups_dir)
                .map(|entries| {
                    entries
                        .filter_map(|entry| entry.ok())
                        .map(|entry| entry.path())
                        .filter(|path| {
                            path.file_name()
                                .map(|name| name.to_string_lossy().starts_with("litedo-auto-"))
                                .unwrap_or(false)
                        })
                        .collect()
                })
                .unwrap_or_default();
            if autos.len() > 7 {
                autos.sort();
                for old in autos[..autos.len() - 7].iter() {
                    let _ = std::fs::remove_file(old);
                }
            }
            let settings = db.read(settings::load)?;
            app.manage(db);
            app.manage(window::SaveCounter::default());
            window::create(app, &settings)?;
            tray::build(app)?;
            // 时间轴自动归档（本次更新）：后台线程每分钟巡检一次，到点该跑的规则自动补做
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_secs(60));
                    let db = handle.state::<crate::db::Db>();
                    let tick = db.write(|conn| crate::notes::archive_tick(conn));
                    if let Ok((_, total)) = tick {
                        if total > 0 {
                            let _ = handle.emit(crate::TODOS_CHANGED, ());
                        }
                    }
                });
            }
            // Z-03 托盘闪烁：每 30 秒检查到期提醒，开了开关就闪烁，处理完自动停
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_secs(30));
                    let state = handle.state::<crate::db::Db>();
                    let blink = state
                        .read(|conn| settings::load(conn).map(|s| s.notify_tray_blink))
                        .unwrap_or(false);
                    if !blink {
                        tray::set_blink(&handle, false);
                        continue;
                    }
                    let due = state
                        .read(|conn| todos::due_reminders(conn))
                        .map(|list| !list.is_empty())
                        .unwrap_or(false);
                    tray::set_blink(&handle, due);
                });
            }
            // 全局快捷键（S 组）：按当前设置注册；设置改动后 settings_patch 里会重新 apply
            shortcuts::apply(&app.handle().clone(), &settings);
            // W-05：有过恢复动作就把说明留给前端弹提示
            if let Some(message) = recovery_notice {
                let _ = std::fs::write(data_dir.join("recovery-notice.txt"), message);
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            // PN-13：点 × 只是隐藏，应用继续运行。主面板藏到托盘，日历下次打开还在原处。
            WindowEvent::CloseRequested { api, .. } if window.label() == window::MAIN || window.label() == calendar::LABEL => {
                let _ = window.hide();
                api.prevent_close();
            }
            // PN-26、CL-11：位置和大小改变后记住。
            WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
                window::schedule_settle(window.app_handle(), window.label())
            }
            // 显示器缩放变化（跨屏拖动、改缩放比例、热插拔）：系统重排完再把面板贴回所选的边，
            // 收着的贴边条不重贴的话就停在离边几十像素的地方（“贴边没贴到边上”）。
            WindowEvent::ScaleFactorChanged { .. } if window.label() == window::MAIN => {
                window::schedule_replane(window.app_handle())
            }
            _ => {},
        })
        .build(tauri::generate_context!())
        .expect("LiteDo 启动失败")
        .run(|handle, event| {
            if let RunEvent::Exit = event {
                let _ = window::settle(handle);
                let _ = calendar::settle(handle);
            }
        });
}
