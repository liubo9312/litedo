//! 主面板窗口：创建、贴边、收起与展开、位置记忆
//! （A-01 到 A-19）。
//!
//! 贴边方式和原版一样是六种：左、右、顶部 × 保留页签、完全隐藏；另有右上角的“自动收起”开关。
//! “保留页签”收起时窗口缩到只剩页签栏那一条，界面仍按展开时的大小排版，面板只是被窗口裁掉；
//! “完全隐藏”收起时窗口整个藏起来，在屏幕边缘原位置留一条感应条（见 sentinel.rs）。
//! 原版是点击页签展开；这里鼠标移上去也会展开。

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::Serialize;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::settings::{self, DockMode, DockSide, Settings};
use crate::{calendar, sentinel};

pub const MAIN: &str = "main";
pub const DOCK_CHANGED: &str = "dock-changed";

/// A-01：默认 480×680（含页签栏），可以拖边角调整大小。
pub const DEFAULT_WIDTH: f64 = 480.0;
pub const DEFAULT_HEIGHT: f64 = 680.0;
const MIN_WIDTH: f64 = 360.0;
const MIN_HEIGHT: f64 = 420.0;
/// 页签栏的宽度。左右贴边、收起后窗口只留这么宽，所以窗口的最小宽度也是它。
pub const RAIL_WIDTH: f64 = 56.0;
/// 顶部页签栏的高度。顶部贴边、收起后窗口只留这么高。
pub const RAIL_HEIGHT: f64 = 32.0;
/// 顶部贴边收起时，页签栏横着的宽度。正常由界面量好传进来（待办、便签库、＋加间距），这是量不到时的估计值。
const TOP_STRIP_WIDTH: f64 = 160.0;
/// 拖动停下来时，离所选的屏幕边缘不超过这么多像素、或者往边缘推过头了，就吸附贴上；
/// 往回拉开超过这个距离就留在原地。这个距离是估的，原版的吸附距离待核。
const SNAP_DISTANCE: i32 = 24;
/// 窗口的边离屏幕边缘不超过这么多像素，就算贴住了。
const DOCKED_TOLERANCE: i32 = 1;
const MIN_SANE: f64 = 240.0;
const MAX_SANE: f64 = 20_000.0;

/// 窗口至少要有这么大一块落在某块屏幕里，才算“看得见”。
const VISIBLE_MARGIN: i32 = 96;

/// 位置保存的去抖计数器：每次拖动或缩放加一，只有最后一次会被处理。
#[derive(Default)]
pub struct SaveCounter(pub AtomicU64);

/// 主面板现在的贴边状态，界面据此决定怎么排版。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockState {
    pub side: DockSide,
    pub mode: DockMode,
    pub collapsed: bool,
    /// 展开的窗口是不是贴住了所选的屏幕边缘。原版要先把面板贴到边缘才会自动收起。
    pub docked: bool,
    /// 展开时内容区的大小（逻辑像素）。收起后界面仍按它排版，只是被窗口裁掉。
    pub width: f64,
    pub height: f64,
}

pub fn create(app: &tauri::App, settings: &Settings) -> AppResult<WebviewWindow> {
    // 存过的大小不合常理时（旧版本留下的坏数据），回到默认大小
    let width = sane(settings.window.width, DEFAULT_WIDTH).max(MIN_WIDTH);
    let height = sane(settings.window.height, DEFAULT_HEIGHT).max(MIN_HEIGHT);
    let window = WebviewWindowBuilder::new(app, MAIN, tauri::WebviewUrl::App("index.html".into()))
        .disable_drag_drop_handler()
        .title("LiteDo")
        .inner_size(width, height)
        // 最小尺寸要允许“收起后只剩页签栏”的状态：左右贴边是 56 宽，贴顶是 32 高。
        // 最小高度若比 32 大，贴顶收起的缩窗会被系统当成非法尺寸，窗口直接被最小化。
        .min_inner_size(RAIL_WIDTH, RAIL_HEIGHT)
        .decorations(false)
        .resizable(true)
        // 页签栏那一列要透出桌面，所以整扇窗口是透明的；面板的圆角和描边由界面自己画。
        .transparent(true)
        // 系统会给无边框窗口加一圈 1 像素的白边，正好框住页签栏那一条，看着就不透明了。关掉。
        .shadow(false)
        .always_on_top(settings.always_on_top)
        .visible(false)
        // 同一份页面代码服务多个窗口，靠这个标记知道自己在哪个窗口里
        .initialization_script("window.__LITEDO_WINDOW = 'main';")
        .build()?;
    let handle = app.handle();
    place(&window, settings)?;
    if settings.is_collapsed() {
        match settings.dock_mode {
            DockMode::Tab => {
                let full = (width, height);
                // 启动时界面还没加载、量不到内容高度（None 按展开高度占位），前端起来后会调 restrip 校准
                place_at_edge(&window, settings.dock_side, strip_extent(settings.dock_side, full, None, settings.rail_width as f64, None))?
            }
            DockMode::Hidden => {
                hide_as_strip(handle, &window, settings.dock_side)?;
                return Ok(window);
            }
        }
    }
    sync_topmost(&window, settings)?;
    window.show()?;
    Ok(window)
}

fn sane(value: f64, fallback: f64) -> f64 {
    if value.is_finite() && (MIN_SANE..=MAX_SANE).contains(&value) { value } else { fallback }
}

fn main_window(handle: &AppHandle) -> AppResult<WebviewWindow> {
    handle.get_webview_window(MAIN).ok_or_else(|| AppError::Msg("主面板还没有准备好".into()))
}

/// 内容区现在的大小（逻辑像素）。量出来不合常理（最小化、还没画出来）时用存过的。
fn current_size(window: &WebviewWindow, settings: &Settings) -> (f64, f64) {
    match (window.inner_size(), window.scale_factor()) {
        (Ok(size), Ok(scale)) if scale > 0.0 => {
            let (width, height) = (size.width as f64 / scale, size.height as f64 / scale);
            (sane(width, settings.window.width), sane(height, settings.window.height))
        }
        _ => (settings.window.width, settings.window.height),
    }
}

/// 内容区看得见的那一块在屏幕上的位置和大小（物理像素）。
fn visible_rect(window: &WebviewWindow) -> AppResult<(i32, i32, i32, i32)> {
    let position = window.inner_position()?;
    let size = window.inner_size()?;
    Ok((position.x, position.y, size.width as i32, size.height as i32))
}

/// 贴边要用的几个数：窗口所在屏幕的原点和大小、看不见的缩放边有多宽、缩放倍数。
struct Screen {
    origin: (i32, i32),
    size: (i32, i32),
    frame: (i32, i32),
}

fn screen(window: &WebviewWindow) -> AppResult<Option<Screen>> {
    let Some(monitor) = window
        .current_monitor()?
        .or(window.primary_monitor()?)
        .or_else(|| window.available_monitors().ok().and_then(|monitors| monitors.into_iter().next()))
    else {
        return Ok(None);
    };
    let (Ok(outer), Ok(inner)) = (window.outer_position(), window.inner_position()) else {
        return Ok(None);
    };
    Ok(Some(Screen {
        origin: (monitor.position().x, monitor.position().y),
        size: (monitor.size().width as i32, monitor.size().height as i32),
        // 无边框窗口四周有一圈看不见的缩放边，贴边要让看得见的那条边贴住屏幕
        frame: (inner.x - outer.x, inner.y - outer.y),
    }))
}

/// 收起后还露在外面的那一条有多大（逻辑像素）：左右是页签栏的宽、页签内容的高，顶部是页签栏横着的宽和高。
/// `strip_height` 是界面量出来的页签内容高度；量不到就按展开高度整条占位——
/// 但那样页签下面会留一段透明的窗口死区，把后面的窗口挡得点不了，所以量得到的路径都要传。
fn strip_extent(side: DockSide, full: (f64, f64), strip_width: Option<f64>, rail_width: f64, strip_height: Option<f64>) -> (f64, f64) {
    match side {
        // 页签栏宽度跟设置走（A-20 整列调整）
        DockSide::Left | DockSide::Right => {
            (rail_width.max(RAIL_WIDTH), strip_height.map(|h| h.max(RAIL_HEIGHT).min(full.1)).unwrap_or(full.1))
        }
        DockSide::Top => {
            let width = strip_width.map(|value| sane(value, TOP_STRIP_WIDTH)).unwrap_or(TOP_STRIP_WIDTH);
            (width.max(RAIL_WIDTH), RAIL_HEIGHT)
        }
    }
}

/// 按给定的大小（逻辑像素）摆放窗口，让看得见的那一块贴住屏幕边缘；
/// 沿着边的那个位置沿用窗口现在的位置，但不会把窗口推出屏幕外。
pub fn place_at_edge(window: &WebviewWindow, side: DockSide, visible: (f64, f64)) -> AppResult<()> {
    let Some(screen) = screen(window)? else {
        return Ok(());
    };
    let scale = window.scale_factor()?;
    let (visible_w, visible_h) = (
        (visible.0 * scale).round() as i32,
        (visible.1 * scale).round() as i32,
    );
    let now = window.outer_position().map(|position| (position.x, position.y)).unwrap_or(screen.origin);
    let (x, y) = match side {
        DockSide::Right => (screen.origin.0 + screen.size.0 - visible_w - screen.frame.0, now.1),
        DockSide::Left => (screen.origin.0 - screen.frame.0, now.1),
        DockSide::Top => (now.0, screen.origin.1 - screen.frame.1),
    };
    // 贴这条边的同时别把窗口沿着边推出屏幕：上下（或左右）夹在屏幕范围里
    let min_x = screen.origin.0 - screen.frame.0;
    let max_x = (screen.origin.0 + screen.size.0 - visible_w - screen.frame.0).max(min_x);
    let min_y = screen.origin.1 - screen.frame.1;
    let max_y = (screen.origin.1 + screen.size.1 - visible_h - screen.frame.1).max(min_y);
    let (x, y) = (x.clamp(min_x, max_x), y.clamp(min_y, max_y));
    // 值没变就不发命令：settle 在窗口贴住时也会走到这里，空发会引出一串无效的移动事件
    let size = PhysicalSize::new(visible_w.max(1) as u32, visible_h.max(1) as u32);
    if window.inner_size()? != size {
        window.set_size(size)?;
    }
    let position = PhysicalPosition::new(x, y);
    if window.outer_position()? != position {
        window.set_position(position)?;
    }
    // 摆完再量一次实际的贴边差：跨屏/改缩放时系统会在我们摆放之后再按建议矩形调整一次，
    // 窗口会被挪离边缘几十像素（用户看到的“贴边没贴到边上”）。量到差就按差值补正，
    // 两轮内收敛；收敛不了（一直在动的瞬态）就留着，等下一次事件再跑。
    for _ in 0..2 {
        let Some(gap) = edge_gap(window, side)? else { break };
        if gap.abs() <= DOCKED_TOLERANCE {
            break;
        }
        let Ok(actual) = window.outer_position() else { break };
        let corrected = match side {
            DockSide::Top => PhysicalPosition::new(actual.x, actual.y - gap),
            DockSide::Left | DockSide::Right => PhysicalPosition::new(actual.x - gap, actual.y),
        };
        window.set_position(corrected)?;
    }
    Ok(())
}

/// 窗口看得见的那条边离所选的屏幕边缘多远（物理像素）。贴住时是 0。
fn edge_gap(window: &WebviewWindow, side: DockSide) -> AppResult<Option<i32>> {
    let Some(screen) = screen(window)? else {
        return Ok(None);
    };
    let (Ok(position), Ok(size)) = (window.outer_position(), window.inner_size()) else {
        return Ok(None);
    };
    let gap = match side {
        DockSide::Left => position.x - (screen.origin.0 - screen.frame.0),
        DockSide::Right => position.x - (screen.origin.0 + screen.size.0 - size.width as i32 - screen.frame.0),
        DockSide::Top => position.y - (screen.origin.1 - screen.frame.1),
    };
    Ok(Some(gap))
}

/// 展开的窗口是不是贴住了这条屏幕边缘。
pub fn is_docked(window: &WebviewWindow, side: DockSide) -> AppResult<bool> {
    Ok(matches!(edge_gap(window, side)?, Some(gap) if gap.abs() <= DOCKED_TOLERANCE))
}

/// “完全隐藏”的收起：在屏幕边缘原位置放出感应条，再把面板藏起来。
fn hide_as_strip(handle: &AppHandle, window: &WebviewWindow, side: DockSide) -> AppResult<()> {
    let rect = visible_rect(window)?;
    if let Some(screen) = screen(window)? {
        sentinel::show(handle, side, rect, (screen.origin, screen.size))?;
    }
    window.hide()?;
    Ok(())
}

/// 上次存的位置还在某一块屏幕的可见范围里吗。不在的话（拔插了显示器、改了分辨率）要重新贴边。
fn saved_position_is_visible(window: &WebviewWindow, settings: &Settings) -> AppResult<bool> {
    let size = window.inner_size()?;
    let saved = settings.window;
    let (width, height) = (size.width as i32, size.height as i32);
    Ok(saved.placed
        && window.available_monitors()?.iter().any(|monitor| {
            let origin = *monitor.position();
            let (screen_w, screen_h) = (monitor.size().width as i32, monitor.size().height as i32);
            saved.x < origin.x + screen_w - VISIBLE_MARGIN
                && saved.x + width > origin.x + VISIBLE_MARGIN
                && saved.y < origin.y + screen_h - VISIBLE_MARGIN
                && saved.y + height > origin.y + VISIBLE_MARGIN
        }))
}

/// 启动时摆放：上次的位置还在屏幕里就回到那里，否则重新贴边。
fn place(window: &WebviewWindow, settings: &Settings) -> AppResult<()> {
    if saved_position_is_visible(window, settings)? {
        window.set_position(PhysicalPosition::new(settings.window.x, settings.window.y))?;
    } else {
        dock_centered(window, settings.dock_side)?;
    }
    Ok(())
}

/// 贴到窗口所在屏幕的选定边上：左右贴边时上下居中，顶部贴边时左右居中。
pub fn dock_centered(window: &WebviewWindow, side: DockSide) -> AppResult<()> {
    let (Some(screen), Ok(size)) = (screen(window)?, window.inner_size()) else {
        return Ok(());
    };
    let (width, height) = (size.width as i32, size.height as i32);
    let centered_x = screen.origin.0 + (screen.size.0 - width) / 2 - screen.frame.0;
    let centered_y = screen.origin.1 + ((screen.size.1 - height) / 2).max(0) - screen.frame.1;
    let (x, y) = match side {
        DockSide::Right => (screen.origin.0 + screen.size.0 - width - screen.frame.0, centered_y),
        DockSide::Left => (screen.origin.0 - screen.frame.0, centered_y),
        DockSide::Top => (centered_x, screen.origin.1 - screen.frame.1),
    };
    window.set_position(PhysicalPosition::new(x, y))?;
    Ok(())
}

/// 换了贴边的边，而面板原来就贴在边上：把它挪到新的边上。
/// 左右互换时沿着边上的位置不变；和顶部互换时在那个边上居中。
pub fn redock(window: &WebviewWindow, from: DockSide, to: DockSide) -> AppResult<()> {
    let vertical = |side| matches!(side, DockSide::Left | DockSide::Right);
    if vertical(from) && vertical(to) {
        let (Ok(size), Ok(scale)) = (window.inner_size(), window.scale_factor()) else {
            return Ok(());
        };
        place_at_edge(window, to, (size.width as f64 / scale, size.height as f64 / scale))
    } else {
        dock_centered(window, to)
    }
}

pub fn state(handle: &AppHandle) -> AppResult<DockState> {
    let settings = handle.state::<Db>().read(settings::load)?;
    let window = main_window(handle)?;
    let (width, height, docked) = if settings.is_collapsed() {
        // 收起着的窗口必然在屏幕边缘上
        (sane(settings.window.width, DEFAULT_WIDTH), sane(settings.window.height, DEFAULT_HEIGHT), true)
    } else {
        let (width, height) = current_size(&window, &settings);
        (width, height, is_docked(&window, settings.dock_side)?)
    };
    Ok(DockState { side: settings.dock_side, mode: settings.dock_mode, collapsed: settings.is_collapsed(), docked, width, height })
}

fn announce(handle: &AppHandle) -> AppResult<DockState> {
    let next = state(handle)?;
    let _ = handle.emit_to(MAIN, DOCK_CHANGED, &next);
    Ok(next)
}

/// 收起（A-06 到 A-09）。展开时的大小先记下来。
/// `strip_width` 是顶部贴边时页签栏横着的宽度、`strip_height` 是左右贴边时页签内容的高，都由界面量好传进来。
pub fn collapse(handle: &AppHandle, strip_width: Option<f64>, strip_height: Option<f64>) -> AppResult<DockState> {
    let window = main_window(handle)?;
    let mut settings = handle.state::<Db>().read(settings::load)?;
    if settings.is_collapsed() {
        return state(handle);
    }
    let full = current_size(&window, &settings);
    settings.window.width = full.0;
    settings.window.height = full.1;
    settings.window.collapsed = true;
    handle.state::<Db>().write(|conn| settings::save(conn, &settings))?;
    match settings.dock_mode {
        DockMode::Tab => place_at_edge(
            &window,
            settings.dock_side,
            strip_extent(settings.dock_side, full, strip_width, settings.rail_width as f64, strip_height),
        )?,
        DockMode::Hidden => hide_as_strip(handle, &window, settings.dock_side)?,
    }
    sync_topmost(&window, &settings)?;
    announce(handle)
}

/// 收起状态下把贴边条窗口缩回页签内容那么高。窗口仍按展开高度占位的话，页签下面那段
/// 透明窗口是死区，桌面和别的窗口都点不到（用户实锤：贴边条下面挡一片）。界面量好高度
/// 传进来；启动、收起、页签增删、显示器配置变化（replane 广播）之后界面都会来校一遍。
pub fn restrip(handle: &AppHandle, strip_width: Option<f64>, strip_height: Option<f64>) -> AppResult<()> {
    let window = main_window(handle)?;
    let settings = handle.state::<Db>().read(settings::load)?;
    if !settings.is_collapsed() || settings.dock_mode != DockMode::Tab {
        // 完全隐藏的感应条本来就是 3 像素，不用校
        return Ok(());
    }
    let full = (
        sane(settings.window.width, DEFAULT_WIDTH),
        sane(settings.window.height, DEFAULT_HEIGHT),
    );
    place_at_edge(
        &window,
        settings.dock_side,
        strip_extent(settings.dock_side, full, strip_width, settings.rail_width as f64, strip_height),
    )?;
    sync_topmost(&window, &settings)
}

/// 展开：窗口还原成记住的大小，贴在所选的边上。不抢焦点：鼠标碰一下页签就展开时，
/// 不该把正在用的别的窗口挤到后面去。窗口被最小化时先还原（贴顶收起出过被最小化的毛病）。
pub fn expand(handle: &AppHandle) -> AppResult<DockState> {
    let window = main_window(handle)?;
    let mut settings = handle.state::<Db>().read(settings::load)?;
    let full = (
        sane(settings.window.width, DEFAULT_WIDTH).max(MIN_WIDTH),
        sane(settings.window.height, DEFAULT_HEIGHT).max(MIN_HEIGHT),
    );
    if settings.window.collapsed {
        settings.window.collapsed = false;
        handle.state::<Db>().write(|conn| settings::save(conn, &settings))?;
    }
    sentinel::hide(handle)?;
    if window.is_minimized().unwrap_or(false) {
        window.unminimize()?;
    }
    place_at_edge(&window, settings.dock_side, full)?;
    if !window.is_visible().unwrap_or(true) {
        window.show()?;
    }
    sync_topmost(&window, &settings)?;
    announce(handle)
}

/// 恢复默认大小并重新贴边（A-15）：480×680。不改字体和字号。
pub fn reset(handle: &AppHandle) -> AppResult<DockState> {
    let window = main_window(handle)?;
    let mut settings = handle.state::<Db>().read(settings::load)?;
    settings.window = settings::WindowState { collapsed: false, ..settings::WindowState::default() };
    handle.state::<Db>().write(|conn| settings::save(conn, &settings))?;
    sentinel::hide(handle)?;
    window.set_size(LogicalSize::new(DEFAULT_WIDTH, DEFAULT_HEIGHT))?;
    if !window.is_visible().unwrap_or(true) {
        window.show()?;
    }
    dock_centered(&window, settings.dock_side)?;
    sync_topmost(&window, &settings)?;
    announce(handle)
}

/// 拖动和缩放停下来后要做的事（A-05、A-16）：记住位置和大小；离所选的屏幕边缘很近时顺手贴上去。
pub fn settle(handle: &AppHandle) -> AppResult<()> {
    let window = main_window(handle)?;
    let settings = handle.state::<Db>().read(settings::load)?;
    if settings.is_collapsed() {
        return Ok(());
    }
    let (Ok(position), Ok(size), Ok(scale)) =
        (window.outer_position(), window.inner_size(), window.scale_factor())
    else {
        return Ok(());
    };
    let (width, height) = (size.width as f64 / scale, size.height as f64 / scale);
    if !(MIN_WIDTH..=MAX_SANE).contains(&width) || !(MIN_HEIGHT..=MAX_SANE).contains(&height) {
        // 量到比最小尺寸还小/离谱大的尺寸，直接跳过，别动窗口也别记忆。
        // 拖动中的 WebView2 会瞬时回出垃圾尺寸——在这里钳到最小宽，整扇窗口就被
        // 拦腰砍到 360，之后贴边、自动收起全乱套（2026-12 拖动不贴边就是这个）。
        // 真要恢复坏尺寸：expand() 本身就有最小宽保护，界面把手也会钳，轮不到这里。
        return Ok(());
    }
    let saved = settings::WindowState { x: position.x, y: position.y, width, height, placed: true, collapsed: false };
    handle.state::<Db>().write(|conn| settings::save_window(conn, saved))?;
    // 最小化时 Windows 会把窗口挪到屏幕外 (-32000)，量的位置和大小都是假的；直接不管，
    // 否则还会把最小化的窗口当成推到了边上，贴的边跟着改掉。最大化同理（四边 gap 都近 0）。
    if window.is_minimized().unwrap_or(false) || window.is_maximized().unwrap_or(false) {
        return Ok(());
    }
    // 推到哪条屏幕边缘上，就贴哪条边（用户的用法；原版要先在设置里选边）。
    // 三条边都碰到时，现在设置的边优先，其次取推得最狠的那条。
    let mut target: Option<(DockSide, i32)> = None;
    // 可见性判定要用屏幕矩形；拿不到就当整屏可见
    let sc = screen(&window)?.unwrap_or(Screen { origin: (0, 0), size: (1920, 1080), frame: (0, 0) });
    let scr_left = sc.origin.0;
    let scr_right = sc.origin.0 + sc.size.0;
    let scr_top = sc.origin.1;
    let win_left = position.x;
    let win_right = position.x + size.width as i32;
    let win_bottom = position.y + size.height as i32;
    for side in [DockSide::Left, DockSide::Right, DockSide::Top] {
        let Some(gap) = edge_gap(&window, side)? else { continue };
        // 贴边判定（2026-12-09 重写，修“拉到边缘不贴边”）：
        // 用户是把窗口推进屏幕边缘——光标停在屏幕边上，窗口大半截悬出屏外（gap 是几百分），
        // 这也算推到了边。0.2.5 改成 |gap|<=24 后这种最自然的推法反而不吸附了。
        // ①推到位：右=向右推过头或拉进屏不超过吸附距离；左/顶对称。往回拉开超过吸附距离就不算。
        // ②仍可见：窗口至少还有 24px 落在这块屏幕里，纯悬出屏幕外的瞬态（展开改尺寸的瞬间）不算。
        // ③最大化跳过（四边 gap 都近 0，会把贴的边乱切——0.2.5 跳边 bug 的另一个源头，见 is_minimized）。
        let visible = match side {
            DockSide::Right => win_left <= scr_right - 24,
            DockSide::Left => win_right >= scr_left + 24,
            DockSide::Top => win_bottom >= scr_top + 24,
        };
        if !visible {
            continue;
        }
        let pushed_to_edge = match side {
            DockSide::Right => gap >= -SNAP_DISTANCE,
            DockSide::Left | DockSide::Top => gap <= SNAP_DISTANCE,
        };
        if !pushed_to_edge {
            continue;
        }
        if side == settings.dock_side {
            target = Some((side, gap));
            break;
        }
        if target.as_ref().is_none_or(|(_, best)| gap.abs() < best.abs()) {
            target = Some((side, gap));
        }
    }
    if let Some((side, _gap)) = target {
        if side != settings.dock_side {
            let mut next = settings.clone();
            next.dock_side = side;
            handle.state::<Db>().write(|conn| settings::save(conn, &next))?;
            let _ = handle.emit(crate::SETTINGS_CHANGED, ());
        }
        // gap 为 0（已经贴住）也要走一遍：沿着边的位置越出屏幕时，在这里被夹回来
        place_at_edge(&window, side, (width, height))?;
    }
    // 刚才是贴上去还是拖开了，界面要跟着变（贴住了才自动收起）
    announce(handle)?;
    Ok(())
}

/// 让需要立刻生效的设置生效。
pub fn apply(window: &WebviewWindow, settings: &Settings) -> AppResult<()> {
    sync_topmost(window, settings)?;
    Ok(())
}

/// 收起条必须置顶：贴边条的意义就是随时能碰到，普通 z 序在点了别的软件之后
/// 就被按“最近使用”压到下面去了，条等于消失（用户实锤）。展开态跟设置走（alwaysOnTop）。
/// 所有的收起/展开/校准/设置变更时机都要过一遍这里，别让状态错位。
fn sync_topmost(window: &WebviewWindow, settings: &Settings) -> AppResult<()> {
    window.set_always_on_top(settings.is_collapsed() || settings.always_on_top)?;
    Ok(())
}

/// 从托盘或再次启动时找回面板：收着的话先展开，再显示并提到前面。
pub fn show(handle: &AppHandle) {
    let collapsed = handle.state::<Db>().read(settings::load).map(|settings| settings.is_collapsed()).unwrap_or(false);
    if collapsed {
        let _ = expand(handle);
    }
    if let Some(window) = handle.get_webview_window(MAIN) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn hide(window: &WebviewWindow) -> AppResult<()> {
    window.hide()?;
    Ok(())
}

/// 窗口移动或缩放后等半秒再处理：拖动过程中事件很密，只处理停下来之后的最后一下。
/// `label` 说明是哪个窗口。
pub fn schedule_settle(handle: &AppHandle, label: &str) {
    let ticket = handle.state::<SaveCounter>().0.fetch_add(1, Ordering::SeqCst) + 1;
    let handle = handle.clone();
    let label = label.to_string();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        if handle.state::<SaveCounter>().0.load(Ordering::SeqCst) != ticket {
            return;
        }
        let _ = match label.as_str() {
            MAIN => settle(&handle),
            calendar::LABEL => calendar::settle(&handle),
            _ => Ok(()),
        };
    });
}

/// DPI 变化（跨屏拖动、改显示缩放、热插拔显示器）的去抖计数器。跨屏拖动中会连着触发，
/// 只处理停下之后的最后一下。不用 SaveCounter：重贴和记忆是两件事，别互相顶掉。
static REPLANE_TICK: AtomicU64 = AtomicU64::new(0);

/// 缓一拍再重贴：Windows 收到 DPI 变化后自己会先按建议矩形重排窗口，立刻重贴会跟它赛跑。
pub fn schedule_replane(handle: &AppHandle) {
    let ticket = REPLANE_TICK.fetch_add(1, Ordering::SeqCst) + 1;
    let handle = handle.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        if REPLANE_TICK.load(Ordering::SeqCst) != ticket {
            return;
        }
        let _ = replane(&handle);
    });
}

/// 显示器配置变过之后把面板按回所选的边。收起状态是重点：settle 对收起的窗口直接跳过，
/// 系统把贴边条挪离边缘后就再也没人管了（“贴边没贴到边上”）。展开状态只在还贴着（或
/// 就在边附近）时才扶正，别把用户故意拖到中间的面板绑架回边上。
pub fn replane(handle: &AppHandle) -> AppResult<()> {
    let window = main_window(handle)?;
    let settings = handle.state::<Db>().read(settings::load)?;
    if settings.is_collapsed() {
        let full = (
            sane(settings.window.width, DEFAULT_WIDTH),
            sane(settings.window.height, DEFAULT_HEIGHT),
        );
        match settings.dock_mode {
            // 高度测量值只有界面有（strip_height 传 None 先按展开高度占位），广播出去让界面来校
            DockMode::Tab => {
                place_at_edge(
                    &window,
                    settings.dock_side,
                    strip_extent(settings.dock_side, full, None, settings.rail_width as f64, None),
                )?
            }
            DockMode::Hidden => {
                let rect = visible_rect(&window)?;
                if let Some(screen) = screen(&window)? {
                    sentinel::show(handle, settings.dock_side, rect, (screen.origin, screen.size))?;
                }
            }
        }
        let _ = announce(handle)?;
        return Ok(());
    }
    let scale = window.scale_factor()?;
    let near = matches!(
        edge_gap(&window, settings.dock_side)?,
        Some(gap) if gap.abs() <= (SNAP_DISTANCE as f64 * scale) as i32
    );
    if !near && !is_docked(&window, settings.dock_side)? {
        return Ok(());
    }
    let (width, height) = current_size(&window, &settings);
    place_at_edge(&window, settings.dock_side, (width, height))
}
