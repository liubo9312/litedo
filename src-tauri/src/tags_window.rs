//! 标签管理窗口（K-09）：独立窗口，统一管理待办、便签和清单使用的标签。
//! 新建（1–20 字、不重名、可选颜色）、重命名、改色、删除、拖动排序、使用计数。

use tauri::{AppHandle, Manager, WebviewWindow, WebviewWindowBuilder};

use crate::error::AppResult;

pub const LABEL: &str = "tag-manager";

/// 打开标签管理窗口；已经开着就显示出来并提到前面。
/// 和其他窗口一样，建窗口不能在主线程上同步做，调用方要标成 async 命令。
pub fn open(handle: &AppHandle) -> AppResult<()> {
    if let Some(window) = handle.get_webview_window(LABEL) {
        return show(&window);
    }
    let window = WebviewWindowBuilder::new(handle, LABEL, tauri::WebviewUrl::App("index.html".into()))
        .disable_drag_drop_handler()
        .title("标签管理")
        .inner_size(560.0, 520.0)
        .min_inner_size(440.0, 360.0)
        .decorations(false)
        .resizable(true)
        .shadow(false)
        .visible(false)
        // 同一份页面代码服务多个窗口，靠这个标记知道自己在哪个窗口里
        .initialization_script("window.__LITEDO_WINDOW = 'tag-manager';")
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

/// 点关闭：只是隐藏，下次打开重新居中。
pub fn hide(window: &WebviewWindow) -> AppResult<()> {
    window.hide()?;
    Ok(())
}
