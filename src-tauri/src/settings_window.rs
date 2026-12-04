//! 设置窗口（B-02 的“设置”项）：独立的窗口，按需创建；点关闭只是隐藏。
//! 结构照原版：左侧是设置分类，右边是对应的设置项。

use tauri::{AppHandle, Manager, WebviewWindow, WebviewWindowBuilder};

use crate::error::AppResult;

pub const LABEL: &str = "settings-window";

/// 打开设置窗口；已经开着就显示出来并提到前面。
/// 和日历视图一样，不能在主线程上同步建窗口，调用方要标成 async 命令。
pub fn open(handle: &AppHandle) -> AppResult<()> {
    if let Some(window) = handle.get_webview_window(LABEL) {
        return show(&window);
    }
    let window = WebviewWindowBuilder::new(handle, LABEL, tauri::WebviewUrl::App("index.html".into()))
        .disable_drag_drop_handler()
        .transparent(true)
        .title("设置")
        .inner_size(720.0, 560.0)
        .min_inner_size(560.0, 420.0)
        .decorations(false)
        .resizable(true)
        .shadow(false)
        .visible(false)
        // 同一份页面代码服务多个窗口，靠这个标记知道自己在哪个窗口里
        .initialization_script("window.__LITEDO_WINDOW = 'settings-window';")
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

/// 点设置窗口的关闭按钮：只是隐藏，下次打开重新居中。
pub fn hide(window: &WebviewWindow) -> AppResult<()> {
    window.hide()?;
    Ok(())
}
