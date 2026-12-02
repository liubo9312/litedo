use serde::Serialize;

/// 所有命令共用的错误类型。传到前端时是一句可直接显示的中文说明。
#[derive(Debug)]
pub enum AppError {
    Db(rusqlite::Error),
    Json(serde_json::Error),
    Io(std::io::Error),
    Tauri(tauri::Error),
    Msg(String),
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppError::Db(e) => write!(f, "数据库错误：{e}"),
            AppError::Json(e) => write!(f, "数据格式错误：{e}"),
            AppError::Io(e) => write!(f, "文件错误：{e}"),
            AppError::Tauri(e) => write!(f, "窗口错误：{e}"),
            AppError::Msg(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for AppError {}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        AppError::Db(e)
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::Json(e)
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Io(e)
    }
}

impl From<tauri::Error> for AppError {
    fn from(e: tauri::Error) -> Self {
        AppError::Tauri(e)
    }
}

pub type AppResult<T> = Result<T, AppError>;

/// 带一句业务说明的失败，例如“标题不能为空”。
pub fn fail<T>(msg: impl Into<String>) -> AppResult<T> {
    Err(AppError::Msg(msg.into()))
}
