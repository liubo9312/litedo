//! 数据目录解析（优先级从高到低）：
//! 1. 便携模式：exe 同目录存在 `LiteDo.portable` → 数据用 exe 旁的 data 文件夹；
//! 2. 用户自选：AppData 下存在 `datapath.txt`（内容=用户选的目录）→ 数据用那个目录；
//! 3. 默认：系统 AppData（com.litedo.app）。
//! 用户在设置里更改位置时，数据会先迁移到新目录，再写入指针文件，重启后生效。

use std::path::PathBuf;
use tauri::{Manager, AppHandle};

pub fn app_data_pub(app: &AppHandle) -> PathBuf {
    app_data(app)
}

fn app_data(app: &AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
}

/// 用户自选目录（datapath.txt），没有则 None
pub fn custom_dir(app: &AppHandle) -> Option<PathBuf> {
    let file = app_data(app).join("datapath.txt");
    let content = std::fs::read_to_string(file).ok()?;
    let trimmed = content.trim().to_string();
    if trimmed.is_empty() {
        return None;
    }
    Some(PathBuf::from(trimmed))
}

/// 写入/清除用户自选目录。传 None 清除（回到默认 AppData）。
pub fn set_custom_dir(app: &AppHandle, dir: Option<&PathBuf>) -> AppResult<()> {
    let file = app_data(app).join("datapath.txt");
    match dir {
        Some(d) => std::fs::write(&file, d.to_string_lossy().as_bytes())?,
        None => {
            let _ = std::fs::remove_file(&file);
        }
    }
    Ok(())
}

use crate::error::AppResult;

/// 解析数据根目录
pub fn resolve(app: &AppHandle) -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("LiteDo.portable").exists() {
                return dir.join("data");
            }
        }
    }
    if let Some(custom) = custom_dir(app) {
        return custom;
    }
    app_data(app)
}

/// 命令用包装
pub fn resolve_str(app: &AppHandle) -> String {
    resolve(app).to_string_lossy().into_owned()
}
