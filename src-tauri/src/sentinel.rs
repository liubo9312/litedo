//! “完全隐藏”贴边方式用的感应条（PN-06、PN-08、PN-10）。
//!
//! 面板藏起来以后，在屏幕边缘、面板原来的位置留一条 3 像素宽的透明小窗口；
//! 鼠标在这条上停留一会儿，面板就展开（判断在页面那头，见 SentinelApp.vue）。

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindowBuilder};

use crate::error::AppResult;
use crate::settings::DockSide;

pub const LABEL: &str = "sentinel";
const THICKNESS: i32 = 3;

/// `panel` 是面板藏起来之前看得见的那一块在屏幕上的位置和大小（物理像素）；
/// `screen` 是它所在屏幕的原点和大小。
pub fn show(
    handle: &AppHandle,
    side: DockSide,
    panel: (i32, i32, i32, i32),
    screen: ((i32, i32), (i32, i32)),
) -> AppResult<()> {
    let ((origin_x, origin_y), (screen_w, _screen_h)) = screen;
    let (panel_x, panel_y, panel_w, panel_h) = panel;
    let (x, y, w, h) = match side {
        DockSide::Left => (origin_x, panel_y, THICKNESS, panel_h),
        DockSide::Right => (origin_x + screen_w - THICKNESS, panel_y, THICKNESS, panel_h),
        DockSide::Top => (panel_x, origin_y, panel_w, THICKNESS),
    };
    // 调用方不能在主线程上同步调用这里：新建窗口要在线程池上做，否则会死锁。
    let window = match handle.get_webview_window(LABEL) {
        Some(window) => window,
        None => WebviewWindowBuilder::new(handle, LABEL, tauri::WebviewUrl::App("index.html".into()))
            .disable_drag_drop_handler()
            .title("LiteDo")
            .decorations(false)
            .resizable(false)
            .transparent(true)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false)
            .visible(false)
            .initialization_script("window.__LITEDO_WINDOW = 'sentinel';")
            .build()?,
    };
    window.set_size(PhysicalSize::new(w.max(1) as u32, h.max(1) as u32))?;
    window.set_position(PhysicalPosition::new(x, y))?;
    window.show()?;
    Ok(())
}

pub fn hide(handle: &AppHandle) -> AppResult<()> {
    if let Some(window) = handle.get_webview_window(LABEL) {
        window.hide()?;
    }
    Ok(())
}
