//! 飞书集成（每日日志推草稿）：
//! 浏览器 OAuth 授权（本地回环回调）→ user_access_token（带刷新令牌）
//! → Markdown 上传 → 导入任务转成飞书文档 → 落在个人云空间「仅自己可见」，即草稿。
//! 接口细节核对过的字段名都照官方文档写，见各命令上方注释。

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::error::{fail, AppError, AppResult};
use crate::settings::Settings;

/// 回环回调端口：用户要在飞书应用的「安全设置 → 重定向 URL」里登记这个地址。
const REDIRECT_URI: &str = "http://127.0.0.1:47826/callback";
const REDIRECT_PORT: u16 = 47826;
/// OAuth 2.0 令牌端点（v3，与 v2 参数一致）。
const TOKEN_URL: &str = "https://accounts.feishu.cn/oauth/v3/token";
const AUTHORIZE_URL: &str = "https://accounts.feishu.cn/open-apis/authen/v1/authorize";
const OPEN_API: &str = "https://open.feishu.cn/open-apis";
/// 授权时申请的权限：云空间读写（覆盖上传素材/导入任务/文件夹清单/新建文件夹）+ 离线访问（拿刷新令牌）。
const SCOPES: &str = "drive:drive offline_access";
/// 授权页等待回调的最长时间。
const AUTH_TIMEOUT_SECS: u64 = 300;

// ---- 授权令牌的本地存取（数据目录下的 feishu-auth.json）----

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Tokens {
    access_token: String,
    #[serde(default)]
    refresh_token: String,
    /// 访问令牌到期时刻（Unix 秒），提前刷新
    expires_at: i64,
    #[serde(default)]
    scope: String,
    /// 授权用户的名字（展示用）
    #[serde(default)]
    name: String,
}

fn token_path(app: &AppHandle) -> AppResult<std::path::PathBuf> {
    let dir = crate::datapath::resolve(app);
    Ok(dir.join("feishu-auth.json"))
}

fn load_tokens(app: &AppHandle) -> AppResult<Option<Tokens>> {
    let path = token_path(app)?;
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => return Ok(None),
    };
    match serde_json::from_str::<Tokens>(&text) {
        Ok(tokens) => Ok(Some(tokens)),
        Err(_) => Ok(None),
    }
}

fn save_tokens(app: &AppHandle, tokens: &Tokens) -> AppResult<()> {
    let path = token_path(app)?;
    std::fs::write(&path, serde_json::to_string_pretty(tokens)?)?;
    Ok(())
}

fn unix_now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn credentials(settings: &Settings) -> AppResult<(String, String)> {
    let app_id = settings.feishu_app_id.trim();
    let secret = settings.feishu_app_secret.trim();
    if app_id.is_empty() || secret.is_empty() {
        return fail("请先在「设置 → 飞书」里填写 App ID 和 App Secret");
    }
    Ok((app_id.to_string(), secret.to_string()))
}

// ---- HTTP 小工具（ureq 阻塞调用，统一按飞书信封校验 code）----

/// 把 ureq 的错误翻成一句能看懂的话：飞书的 4xx/5xx 响应体里通常带 code 和说明。
fn explain(error: ureq::Error) -> AppError {
    match error {
        ureq::Error::Status(status, response) => {
            let text = response.into_string().unwrap_or_default();
            if let Ok(value) = serde_json::from_str::<Value>(&text) {
                let code = value["code"].as_i64().unwrap_or(0);
                let msg = value["msg"].as_str().unwrap_or_default();
                if code != 0 {
                    return AppError::Msg(format!("飞书接口返回错误 {code}：{msg}"));
                }
            }
            let mut short = text;
            short.truncate(300);
            if !short.is_empty() {
                return AppError::Msg(format!("飞书接口返回异常（HTTP {status}）：{short}"));
            }
            AppError::Msg(format!("飞书接口返回异常：HTTP {status}"))
        }
        other => AppError::Msg(format!("网络请求失败：{other}")),
    }
}

fn http_text(response: Result<ureq::Response, ureq::Error>) -> AppResult<String> {
    let response = response.map_err(explain)?;
    Ok(response.into_string().map_err(|error| AppError::Msg(format!("读取飞书响应失败：{error}")))?)
}

fn check_envelope(text: &str) -> AppResult<Value> {
    let value: Value = serde_json::from_str(text).map_err(|_| AppError::Msg("飞书返回了无法解析的内容".into()))?;
    let code = value["code"].as_i64().unwrap_or(0);
    if code != 0 {
        let msg = value["msg"].as_str().unwrap_or("未知错误");
        return Err(AppError::Msg(format!("飞书接口返回错误 {code}：{msg}")));
    }
    Ok(value)
}

fn api_json(method: &str, path: &str, access_token: &str, body: Option<&Value>) -> AppResult<Value> {
    let url = format!("{OPEN_API}{path}");
    let request = ureq::request(method, &url)
        .set("Authorization", &format!("Bearer {access_token}"))
        .set("Content-Type", "application/json; charset=utf-8")
        .timeout(std::time::Duration::from_secs(30));
    let text = match body {
        Some(body) => http_text(request.send_json(body))?,
        None => http_text(request.call())?,
    };
    check_envelope(&text)
}

// ---- 令牌：未过期直接用，快过期就用刷新令牌换新的 ----

/// 令牌换取/刷新的响应体。refresh_token 只在带 offline_access 授权时返回。
#[derive(Debug, Deserialize)]
struct TokenResponse {
    #[serde(default)]
    code: i64,
    #[serde(default)]
    msg: Option<String>,
    #[serde(default)]
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: i64,
    #[serde(default)]
    scope: Option<String>,
}

/// 换取/刷新令牌。client_id/client_secret 已由调用方拼进 payload 里。
fn exchange_token(payload: &Value) -> AppResult<TokenResponse> {
    let text = http_text(ureq::post(TOKEN_URL)
        .set("Content-Type", "application/json; charset=utf-8")
        .timeout(std::time::Duration::from_secs(30))
        .send_json(payload))?;
    let parsed: TokenResponse = serde_json::from_str(&text).map_err(|_| AppError::Msg("飞书令牌接口返回了无法解析的内容".into()))?;
    if parsed.code != 0 || parsed.access_token.is_empty() {
        return fail(format!("换取飞书令牌失败：{}（{}）", parsed.msg.unwrap_or_default(), parsed.code));
    }
    Ok(parsed)
}

fn store_tokens(app: &AppHandle, response: &TokenResponse, fallback_refresh: Option<&str>, name: &str) -> AppResult<Tokens> {
    let refresh = response
        .refresh_token
        .clone()
        .or_else(|| fallback_refresh.map(|value| value.to_string()))
        .unwrap_or_default();
    let tokens = Tokens {
        access_token: response.access_token.clone(),
        refresh_token: refresh,
        expires_at: unix_now() + response.expires_in.max(60) - 180,
        scope: response.scope.clone().unwrap_or_default(),
        name: name.to_string(),
    };
    save_tokens(app, &tokens)?;
    Ok(tokens)
}

/// 拿一个可用的 user_access_token：文件里没有就提示去授权；快过期就用刷新令牌换新。
fn ensure_access_token(app: &AppHandle) -> AppResult<String> {
    let tokens = load_tokens(app)?.ok_or_else(|| {
        AppError::Msg("飞书还没有授权：请到「设置 → 飞书」完成授权".into())
    })?;
    if unix_now() < tokens.expires_at {
        return Ok(tokens.access_token);
    }
    if tokens.refresh_token.is_empty() {
        return fail("飞书授权已过期，请到「设置 → 飞书」重新授权");
    }
    let settings = read_settings(app)?;
    let (app_id, secret) = credentials(&settings)?;
    let refreshed = exchange_token(&json!({
        "grant_type": "refresh_token",
        "client_id": app_id,
        "client_secret": secret,
        "refresh_token": tokens.refresh_token,
    }))
    .map_err(|_| AppError::Msg("飞书授权已过期，请到「设置 → 飞书」重新授权".into()))?;
    let saved = store_tokens(app, &refreshed, Some(&tokens.refresh_token), &tokens.name)?;
    Ok(saved.access_token)
}

fn read_settings(app: &AppHandle) -> AppResult<Settings> {
    let db = app.state::<crate::db::Db>();
    db.read(crate::settings::load)
}

// ---- 授权状态与用户信息 ----

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeishuStatus {
    /// App ID/Secret 是否已配置
    pub configured: bool,
    pub authorized: bool,
    pub name: String,
    /// 访问令牌到期时刻（本机时间，展示用）
    pub expires_at: Option<String>,
    pub scope: String,
    pub folder: String,
}

pub fn status(app: &AppHandle) -> AppResult<FeishuStatus> {
    let settings = read_settings(app)?;
    let configured = !settings.feishu_app_id.trim().is_empty() && !settings.feishu_app_secret.trim().is_empty();
    // 只要本地存过授权（access_token 非空）就算已授权：访问令牌过期会在推送前自动刷新，
    // 刷新失败时推送那一步会明确提示重新授权，状态栏不必提前把用户挡在门外。
    let tokens = load_tokens(app)?;
    let (authorized, name, expires_at, scope) = match tokens {
        Some(tokens) if !tokens.access_token.is_empty() => (
            true,
            tokens.name.clone(),
            Some(local_time(tokens.expires_at)),
            tokens.scope.clone(),
        ),
        _ => (false, String::new(), None, String::new()),
    };
    Ok(FeishuStatus {
        configured,
        authorized,
        name,
        expires_at,
        scope,
        folder: settings.feishu_folder.clone(),
    })
}

fn local_time(unix_secs: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(unix_secs, 0)
        .single()
        .map(|time| time.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}

/// 拉授权用户的名字（失败就留空，不阻断授权流程）。
fn fetch_user_name(access_token: &str) -> String {
    let text = match http_text(ureq::get(&format!("{OPEN_API}/authen/v1/user_info"))
        .set("Authorization", &format!("Bearer {access_token}"))
        .timeout(std::time::Duration::from_secs(15))
        .call())
    {
        Ok(text) => text,
        Err(_) => return String::new(),
    };
    serde_json::from_str::<Value>(&text)
        .ok()
        .and_then(|value| value["data"]["name"].as_str().map(|name| name.to_string()))
        .unwrap_or_default()
}

// ---- 浏览器授权流程（本地回环回调）----

static AUTH_CANCEL: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

/// 授权结果事件：授权成功/失败后发给所有窗口，前端刷新状态。
pub const AUTH_CHANGED: &str = "feishu-auth-changed";

fn url_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

fn open_browser(url: &str) -> AppResult<()> {
    // rundll32 的 FileProtocolHandler 会把 URL 原样交给默认浏览器。
    // 不能用 explorer：它把 URL 里的 %xx%（如 %20/%3A）当环境变量展开，展开失败
    // 就整串当路径，最后只开出个“文档”文件夹（2026-12-09 实测踩坑）。
    std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn()
        .map_err(|_| AppError::Msg("无法打开浏览器，请手动访问授权链接".into()))?;
    Ok(())
}

/// 发起浏览器授权：起本地回环监听，打开系统浏览器，等回调换令牌。命令立刻返回，结果走事件。
pub fn start_authorize(app: &AppHandle) -> AppResult<()> {
    let settings = read_settings(app)?;
    let (app_id, secret) = credentials(&settings)?;
    // 上一次还没完成的授权作废
    if let Some(old) = AUTH_CANCEL.lock().ok().and_then(|mut slot| slot.take()) {
        old.store(true, Ordering::SeqCst);
    }
    let cancel = Arc::new(AtomicBool::new(false));
    if let Ok(mut slot) = AUTH_CANCEL.lock() {
        *slot = Some(cancel.clone());
    }
    let state = uuid::Uuid::new_v4().to_string();
    let authorize_url = format!(
        "{AUTHORIZE_URL}?client_id={}&redirect_uri={}&scope={}&state={}",
        url_encode(&app_id),
        url_encode(REDIRECT_URI),
        url_encode(SCOPES),
        state,
    );
    open_browser(&authorize_url)?;

    let handle = app.clone();
    std::thread::spawn(move || {
        let result = run_authorize_listener(&handle, &app_id, &secret, &state, &cancel);
        match result {
            Ok(name) => {
                let _ = handle.emit(AUTH_CHANGED, json!({ "ok": true, "message": format!("飞书授权成功：{name}") }));
            }
            Err(error) => {
                let _ = handle.emit(AUTH_CHANGED, json!({ "ok": false, "message": error.to_string() }));
            }
        }
        if let Ok(mut slot) = AUTH_CANCEL.lock() {
            if slot.as_ref().map(|flag| Arc::ptr_eq(flag, &cancel)).unwrap_or(false) {
                slot.take();
            }
        }
    });
    Ok(())
}

fn run_authorize_listener(
    app: &AppHandle,
    app_id: &str,
    secret: &str,
    state: &str,
    cancel: &AtomicBool,
) -> AppResult<String> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", REDIRECT_PORT))
        .map_err(|_| AppError::Msg(format!("本地端口 {REDIRECT_PORT} 被占用，无法等待飞书回调；请稍后重试")))?;
    listener.set_nonblocking(true).ok();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(AUTH_TIMEOUT_SECS);
    let code = loop {
        if cancel.load(Ordering::SeqCst) {
            return fail("授权已取消");
        }
        if std::time::Instant::now() > deadline {
            return fail("等待飞书授权超时，请重试");
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                if let Some(value) = serve_callback(&mut stream, state) {
                    break value;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => {}
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    };
    let response = exchange_token(&json!({
        "grant_type": "authorization_code",
        "client_id": app_id,
        "client_secret": secret,
        "code": code,
        "redirect_uri": REDIRECT_URI,
    }))?;
    let name = fetch_user_name(&response.access_token);
    store_tokens(app, &response, None, &name)?;
    Ok(if name.is_empty() { "已完成".to_string() } else { name })
}

/// 回一条简单的结果页并从请求行里取 code/state；返回 Some(code) 表示回调已拿到。
fn serve_callback(stream: &mut std::net::TcpStream, expected_state: &str) -> Option<String> {
    let mut buffer = [0u8; 4096];
    let read = stream.read(&mut buffer).ok()?;
    let request = String::from_utf8_lossy(&buffer[..read]);
    let request_line = request.lines().next().unwrap_or_default().to_string();
    // GET /callback?code=xxx&state=yyy HTTP/1.1
    let target = request_line.split_whitespace().nth(1)?.to_string();
    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path, query),
        None => (target.as_str(), ""),
    };
    let respond = |stream: &mut std::net::TcpStream, status: &str, html: &str| {
        let body = format!(
            "<html><head><meta charset=\"utf-8\"><title>LiteDo 飞书授权</title></head><body style=\"font-family:system-ui;display:grid;place-items:center;height:90vh;color:#333\">{html}</body></html>"
        );
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body,
        );
        let _ = stream.write_all(response.as_bytes());
        let _ = stream.flush();
    };
    if path != "/callback" {
        respond(stream, "404 Not Found", "<p>LiteDo 授权回调只接受 /callback。</p>");
        return None;
    }
    let mut code: Option<String> = None;
    let mut state_ok = false;
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        match key {
            "code" => code = Some(value.to_string()),
            "state" => state_ok = value == expected_state,
            _ => {},
        }
    }
    match (code, state_ok) {
        (Some(code), true) => {
            respond(
                stream,
                "200 OK",
                "<h2>授权成功</h2><p>回到 LiteDo 即可使用「每日日志推送飞书」。本页面稍后可关闭。</p>",
            );
            Some(code)
        }
        (Some(_), false) => {
            respond(stream, "400 Bad Request", "<h2>授权失败</h2><p>state 校验不通过，请回到 LiteDo 重新发起授权。</p>");
            None
        }
        _ => {
            respond(
                stream,
                "400 Bad Request",
                "<h2>授权失败</h2><p>没有拿到授权码（可能你在飞书页面上拒绝了授权），请回到 LiteDo 重试。</p>",
            );
            None
        }
    }
}

pub fn disconnect(app: &AppHandle) -> AppResult<()> {
    let path = token_path(app)?;
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(AppError::Io(error)),
    }
}

// ---- 推送：找文件夹 → 上传 Markdown → 导入任务 → 轮询结果 ----

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PushOutcome {
    pub url: String,
    pub token: String,
}

/// 在个人云空间根目录找到同名文件夹，没有就建一个。
fn ensure_folder(access_token: &str, folder_name: &str) -> AppResult<String> {
    let listed = api_json("GET", &format!("/drive/v1/files?folder_token="), access_token, None)?;
    let files = listed["data"]["files"].as_array().cloned().unwrap_or_default();
    for file in files {
        if file["type"].as_str() == Some("folder") && file["name"].as_str() == Some(folder_name) {
            return Ok(file["token"].as_str().unwrap_or_default().to_string());
        }
    }
    let created = api_json(
        "POST",
        "/drive/v1/files/create_folder",
        access_token,
        Some(&json!({ "name": folder_name, "folder_token": "" })),
    )?;
    let token = created["data"]["token"].as_str().unwrap_or_default().to_string();
    if token.is_empty() {
        return fail("在飞书云空间创建日志文件夹失败");
    }
    Ok(token)
}

/// multipart 手工拼装：上传素材接口（parent_type=ccm_import_open）拿源文件 token。
/// 纯文字日志上传 md，含图日志上传 docx；ext 必须和实际后缀严格一致（导入任务会校验）。
fn upload_source(access_token: &str, file_name: &str, content: &[u8], ext: &str) -> AppResult<String> {
    let boundary = "litedo-feishu-upload-2026";
    let extra = json!({ "obj_type": "docx", "file_extension": ext }).to_string();
    let mut body: Vec<u8> = Vec::new();
    let mut field = |name: &str, value: &str| {
        body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes());
    };
    field("file_name", file_name);
    field("parent_type", "ccm_import_open");
    field("parent_node", "");
    field("size", &content.len().to_string());
    field("extra", &extra);
    body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes());
    body.extend_from_slice(content);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let text = http_text(ureq::post(&format!("{OPEN_API}/drive/v1/medias/upload_all"))
        .set("Authorization", &format!("Bearer {access_token}"))
        .set("Content-Type", &format!("multipart/form-data; boundary={boundary}"))
        .timeout(std::time::Duration::from_secs(60))
        .send(body.as_slice()))?;
    let value = check_envelope(&text)?;
    let token = value["data"]["file_token"].as_str().unwrap_or_default().to_string();
    if token.is_empty() {
        return fail("上传日志文件到飞书失败（没有返回文件 token）");
    }
    Ok(token)
}

/// 推送一篇日志：导入为新版文档（docx），落草稿（仅自己可见）。导入是异步任务，要轮询。
/// 纯文字日志走 Markdown 导入；含 litedo-log: 图片占位的走 docx 导入（图片嵌进正文）。
pub fn push_daily_log(app: &AppHandle, day: &str, title: &str, markdown: &str) -> AppResult<PushOutcome> {
    if markdown.trim().is_empty() {
        return fail("日志内容是空的，先写点什么再推");
    }
    let uses_local_images = markdown.contains("](litedo-log:");
    let ext = if uses_local_images { "docx" } else { "md" };
    let source: Vec<u8> = if uses_local_images {
        crate::docx::build_log_docx(app, day, markdown)?
    } else {
        markdown.as_bytes().to_vec()
    };
    let access_token = ensure_access_token(app)?;
    let settings = read_settings(app)?;
    let folder_name = if settings.feishu_folder.trim().is_empty() {
        "工作日志".to_string()
    } else {
        settings.feishu_folder.trim().to_string()
    };
    let folder_token = ensure_folder(&access_token, &folder_name)?;
    // 上传的源文件 5 分钟过期，导入要紧跟着传
    let file_token = upload_source(&access_token, &format!("{title}.{ext}"), &source, ext)?;
    let created = api_json(
        "POST",
        "/drive/v1/import_tasks",
        &access_token,
        Some(&json!({
            "file_extension": ext,
            "file_token": file_token,
            "type": "docx",
            "file_name": title,
            "point": { "mount_type": 1, "mount_key": folder_token },
        })),
    )?;
    let ticket = created["data"]["ticket"].as_str().unwrap_or_default().to_string();
    if ticket.is_empty() {
        return fail("创建飞书导入任务失败（没有返回任务号）");
    }
    // 轮询导入结果：0 成功，1/2 进行中，其余都是失败
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        let polled = api_json("GET", &format!("/drive/v1/import_tasks/{ticket}"), &access_token, None)?;
        let result = &polled["data"]["result"];
        let status = result["job_status"].as_i64().unwrap_or(1);
        if status == 0 {
            let url = result["url"].as_str().unwrap_or_default();
            let token = result["token"].as_str().unwrap_or_default();
            return Ok(PushOutcome {
                url: if url.is_empty() {
                    format!("https://feishu.cn/docx/{token}")
                } else {
                    url.to_string()
                },
                token: token.to_string(),
            });
        }
        if status != 1 && status != 2 {
            let reason = result["job_error_msg"].as_str().unwrap_or("未知原因");
            return fail(format!("飞书导入失败（{status}）：{reason}"));
        }
        if std::time::Instant::now() > deadline {
            return fail("飞书导入超时：文档可能还在生成，请稍后在飞书云空间查看");
        }
        std::thread::sleep(std::time::Duration::from_millis(900));
    }
}

/// 打开一个 https 链接（只放行网页链接，防止被当成命令入口）。
pub fn open_url(url: &str) -> AppResult<()> {
    let ok = url.starts_with("https://") || url.starts_with("http://");
    if !ok {
        return fail("只能打开 http/https 链接");
    }
    open_browser(url)
}
