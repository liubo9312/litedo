//! 全局快捷键（S 组）：按设置注册系统级组合键，触发时执行对应动作。
//! 组合键只认 Ctrl、Alt 系或 F1–F12（S-03），设置改动后整体重注册。

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::{settings::Settings, window};

/// 重新按当前设置注册全部全局快捷键。注册失败的组合键跳过（多半是被其他软件占用）。
pub fn apply(app: &AppHandle, settings: &Settings) {
    let shortcuts = &settings.shortcuts;
    let pairs = [
        (shortcuts.show_panel.as_str(), "show-panel"),
        (shortcuts.quick_add.as_str(), "quick-add"),
        (shortcuts.hide_panel.as_str(), "hide-panel"),
    ];
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    for (combo, action) in pairs {
        if combo.trim().is_empty() {
            continue;
        }
        if let Err(error) = gs.on_shortcut(combo, move |app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                run(app, action);
            }
        }) {
            eprintln!("全局快捷键 {combo} 注册失败（可能被其他软件占用）：{error}");
        }
    }
}

/// 执行快捷键动作。动作名和 settings 里 keys 的对应关系在这里对上。
fn run(app: &AppHandle, action: &str) {
    match action {
        "show-panel" => window::show(app),
        "hide-panel" => {
            if let Some(main) = app.get_webview_window(window::MAIN) {
                let _ = main.hide();
            }
        }
        "quick-add" => {
            window::show(app);
            if let Some(main) = app.get_webview_window(window::MAIN) {
                let _ = main.emit("focus-quick-add", ());
            }
        }
        _ => {}
    }
}
