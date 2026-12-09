//! 每日日志窗口：独立窗口，按需创建；点关闭只是隐藏（同检索和导出窗口）。

use tauri::{AppHandle, Manager, WebviewWindow, WebviewWindowBuilder};

use crate::error::AppResult;

pub const LABEL: &str = "daily-log";

/// 打开每日日志窗口；已经开着就显示出来并提到前面。
/// 不能在主线程上同步建窗口，调用方要标成 async 命令。
pub fn open(handle: &AppHandle) -> AppResult<()> {
    if let Some(window) = handle.get_webview_window(LABEL) {
        return show(&window);
    }
    let window = WebviewWindowBuilder::new(handle, LABEL, tauri::WebviewUrl::App("index.html".into()))
        .disable_drag_drop_handler()
        .title("每日日志")
        .inner_size(680.0, 620.0)
        .min_inner_size(520.0, 460.0)
        .decorations(false)
        .resizable(true)
        .shadow(false)
        .visible(false)
        .initialization_script("window.__LITEDO_WINDOW = 'daily-log';")
        .build()?;
    window.center()?;
    show(&window)
}

fn show(window: &WebviewWindow) -> AppResult<()> {
    window.unminimize()?;
    window.show()?;
    window.set_focus()?;
    Ok(())
}

pub fn hide(window: &WebviewWindow) -> AppResult<()> {
    window.hide()?;
    Ok(())
}
