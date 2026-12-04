//! 日历视图（清单 04 的 CL）：独立的窗口，按需创建；点关闭只是隐藏。

use tauri::{AppHandle, Manager, PhysicalPosition, WebviewWindow, WebviewWindowBuilder};

use crate::db::Db;
use crate::error::AppResult;
use crate::settings::{self, Settings, WindowState};

pub const LABEL: &str = "calendar";

/// 打开日历视图；已经开着就显示出来并提到前面。
/// 调用方不能在主线程上同步调用它：新建窗口要在线程池上做，否则会死锁。
pub fn open(handle: &AppHandle) -> AppResult<()> {
    if let Some(window) = handle.get_webview_window(LABEL) {
        return show(&window);
    }
    let settings = handle.state::<Db>().read(settings::load)?;
    let window = build(handle, &settings)?;
    show(&window)
}

/// 开关日历视图。返回现在是否显示。
pub fn toggle(handle: &AppHandle) -> AppResult<bool> {
    match handle.get_webview_window(LABEL) {
        Some(window) if window.is_visible().unwrap_or(false) => {
            window.hide()?;
            Ok(false)
        }
        Some(window) => {
            show(&window)?;
            Ok(true)
        }
        None => {
            open(handle)?;
            Ok(true)
        }
    }
}

fn build(handle: &AppHandle, settings: &Settings) -> AppResult<WebviewWindow> {
    let (width, height) = settings::calendar_window(settings);
    let window = WebviewWindowBuilder::new(handle, LABEL, tauri::WebviewUrl::App("index.html".into()))
        .disable_drag_drop_handler()
        .title("日历视图")
        .inner_size(width, height)
        .min_inner_size(720.0, 480.0)
        .decorations(false)
        .resizable(true)
        // 透明度是界面用半透明的底色画出来的，所以窗口本身要透明
        .transparent(true)
        // 系统给无边框窗口加的 1 像素白边不要
        .shadow(false)
        .always_on_top(settings.calendar.pinned)
        .visible(false)
        // 同一份页面代码服务多个窗口，靠这个标记知道自己在哪个窗口里
        .initialization_script("window.__LITEDO_WINDOW = 'calendar';")
        .build()?;
    // CL-11：记住位置。上次的位置跑到屏幕外时（换了显示器）就居中
    let saved = settings.calendar.window;
    if saved.placed && on_some_screen(&window, saved.x + 60, saved.y + 20)? {
        window.set_position(PhysicalPosition::new(saved.x, saved.y))?;
    } else {
        window.center()?;
    }
    Ok(window)
}

fn show(window: &WebviewWindow) -> AppResult<()> {
    window.unminimize()?;
    window.show()?;
    window.set_focus()?;
    Ok(())
}

/// 某个点是否落在某一块屏幕里。
fn on_some_screen(window: &WebviewWindow, x: i32, y: i32) -> AppResult<bool> {
    Ok(window.available_monitors()?.iter().any(|monitor| {
        let origin = monitor.position();
        let (width, height) = (monitor.size().width as i32, monitor.size().height as i32);
        x >= origin.x && x <= origin.x + width && y >= origin.y && y <= origin.y + height
    }))
}

/// 日历窗口移动或缩放停下来后，记住它的位置和大小（CL-11）。最大化时的位置不算。
pub fn settle(handle: &AppHandle) -> AppResult<()> {
    let Some(window) = handle.get_webview_window(LABEL) else {
        return Ok(());
    };
    if window.is_maximized().unwrap_or(false) {
        return Ok(());
    }
    let (Ok(position), Ok(size), Ok(scale)) =
        (window.outer_position(), window.inner_size(), window.scale_factor())
    else {
        return Ok(());
    };
    let saved = WindowState {
        x: position.x,
        y: position.y,
        width: size.width as f64 / scale,
        height: size.height as f64 / scale,
        placed: true,
        collapsed: false,
    };
    handle.state::<Db>().write(|conn| settings::save_calendar_window(conn, saved))
}

/// 点日历视图的关闭按钮：只是隐藏，下次打开还在原来的位置。
pub fn hide(window: &WebviewWindow) -> AppResult<()> {
    window.hide()?;
    Ok(())
}
