//! 托盘图标（PN-13）：面板隐藏后从这里找回，右键可以退出。
//! Z-03 托盘闪烁：有到期提醒且开了开关时，托盘图标以隐藏/显示交替闪烁，处理完自动停。

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    App, AppHandle,
};

use crate::window;

pub fn build(app: &App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示主面板", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出 LiteDo", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;
    // 托盘图标按系统缩放取尺寸：16 逻辑像素乘以缩放倍数，取最接近的一档，保证清晰
    let scale = app.primary_monitor()?.map(|monitor| monitor.scale_factor()).unwrap_or(1.0);
    let icon = tauri::image::Image::from_app_icon_resource(tray_size(scale))?;

    TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .tooltip("LiteDo")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|handle, event| match event.id().as_ref() {
            "show" => window::show(handle),
            "quit" => handle.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event
            {
                window::show(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// 图标文件里有这几档，取最接近“16 像素乘以缩放倍数”的一档。
const TRAY_SIZES: &[u32] = &[16, 20, 24, 32, 48, 64];

fn tray_size(scale: f64) -> u32 {
    let wanted = 16.0 * scale;
    TRAY_SIZES
        .iter()
        .copied()
        .min_by(|a, b| (*a as f64 - wanted).abs().total_cmp(&(*b as f64 - wanted).abs()))
        .unwrap_or(32)
}


static BLINKING: AtomicBool = AtomicBool::new(false);

/// 打开/关闭托盘闪烁（Z-03）。状态没变化时不做任何事。
pub fn set_blink(app: &AppHandle, on: bool) {
    if BLINKING.swap(on, Ordering::SeqCst) == on {
        return;
    }
    eprintln!("[tray] blink {}", if on { "on" } else { "off" });
    if !on {
        if let Some(tray) = app.tray_by_id("main-tray") {
            let _ = tray.set_visible(true);
        }
        return;
    }
    let handle = app.clone();
    std::thread::spawn(move || {
        let mut visible = true;
        while BLINKING.load(Ordering::SeqCst) {
            if let Some(tray) = handle.tray_by_id("main-tray") {
                let _ = tray.set_visible(visible);
            }
            visible = !visible;
            std::thread::sleep(std::time::Duration::from_millis(600));
        }
        if let Some(tray) = handle.tray_by_id("main-tray") {
            let _ = tray.set_visible(true);
        }
    });
}
