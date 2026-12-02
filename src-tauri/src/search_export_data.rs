//! 检索和导出（V 组）：按筛选条件查待办，把勾选结果导出成 HTML / Word(.doc) / Excel(.xls) / CSV / 纯文本。
//! 便签还没有，导出和检索目前只覆盖待办；便签就绪后加第二栏。

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use crate::error::{fail, AppResult};
use crate::settings::{DateAttribution, OverdueMode, SortMode};
use crate::todos::{self, Todo, ViewOptions};

/// 检索条件（V-02）：关键字 + 时间段 + 标签 + 完成状态 + 优先级。
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SearchQuery {
    pub search: String,
    pub start: Option<String>,
    pub end: Option<String>,
    pub tag: Option<String>,
    pub status: String,
    pub priority: Option<i64>,
}

impl Default for SearchQuery {
    fn default() -> Self {
        Self {
            search: String::new(),
            start: None,
            end: None,
            tag: None,
            status: String::new(),
            priority: None,
        }
    }
}

/// 检索结果行（给前端勾选；导出时前端把勾选行传回，所以要 Deserialize）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchRow {
    pub id: String,
    pub title: String,
    pub list_name: Option<String>,
    pub due_date: Option<String>,
    pub start_time: Option<String>,
    pub priority: i64,
    pub done: bool,
    pub completed_at: Option<String>,
    pub notes: String,
    pub repeat_rule: Option<String>,
    pub tags: Vec<String>,
    pub step_titles: Vec<String>,
}

fn priority_text(priority: i64) -> &'static str {
    match priority {
        1 => "高",
        2 => "中",
        3 => "低",
        _ => "无",
    }
}

fn repeat_text(rule: &Option<String>) -> String {
    match rule.as_deref() {
        Some("daily") => "每天".into(),
        Some("weekly-workday") => "每周工作日".into(),
        Some("legal-workday") => "法定工作日".into(),
        Some("weekly") => "每周".into(),
        Some("monthly") => "每月".into(),
        Some(r) if r.starts_with('{') => "自定义".into(),
        _ => String::new(),
    }
}

/// 按条件检索待办（V-01/V-02）。时间段按安排日期；关键字扫标题、详情、子任务标题和标签。
pub fn search(conn: &Connection, query: &SearchQuery) -> AppResult<Vec<SearchRow>> {
    let options = ViewOptions {
        overdue: OverdueMode::Show,
        sort: SortMode::AddedDesc,
        attribution: DateAttribution::Work,
        week_start_sunday: false,
    };
    let all = todos::list_by_view(conn, "all", None, &options)?;
    let keyword = query.search.trim().to_lowercase();
    let mut rows = Vec::new();
    for todo in all {
        if todo.deleted_at.is_some() {
            continue;
        }
        if query.status == "undone" && todo.done {
            continue;
        }
        if query.status == "done" && !todo.done {
            continue;
        }
        if let Some(priority) = query.priority {
            if todo.priority.as_i64() != priority {
                continue;
            }
        }
        if let Some(tag) = &query.tag {
            if !tag.is_empty() && !todo.tags.iter().any(|t| &t.name == tag) {
                continue;
            }
        }
        if let Some(start) = &query.start {
            if !start.is_empty() {
                match &todo.due_date {
                    Some(due) if due >= start => {}
                    _ => continue,
                }
            }
        }
        if let Some(end) = &query.end {
            if !end.is_empty() {
                match &todo.due_date {
                    Some(due) if due <= end => {}
                    _ => continue,
                }
            }
        }
        if !keyword.is_empty() {
            let in_self = todo.title.to_lowercase().contains(&keyword)
                || todo.notes.to_lowercase().contains(&keyword)
                || todo.tags.iter().any(|tag| tag.name.to_lowercase().contains(&keyword));
            let in_steps = todo.steps.iter().any(|step| step.title.to_lowercase().contains(&keyword));
            if !in_self && !in_steps {
                continue;
            }
        }
        rows.push(SearchRow {
            id: todo.id.clone(),
            title: todo.title.clone(),
            list_name: todo.list_name.clone(),
            due_date: todo.due_date.clone(),
            start_time: todo.start_time.clone(),
            priority: todo.priority.as_i64(),
            done: todo.done,
            completed_at: todo.completed_at.clone(),
            notes: todo.notes.clone(),
            repeat_rule: todo.repeat_rule.clone(),
            tags: todo.tags.iter().map(|tag| tag.name.clone()).collect(),
            step_titles: todo.steps.iter().map(|step| step.title.clone()).collect(),
        });
    }
    Ok(rows)
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn csv_cell(text: &str) -> String {
    let need_quotes = text.contains(',') || text.contains('"') || text.contains('\n');
    if need_quotes {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

const HTML_HEAD: &str = "<!doctype html>\n<html lang=\"zh-CN\">\n<head>\n<meta charset=\"utf-8\">\n\
    <style>\n\
    body { font-family: \"Segoe UI\", \"Microsoft YaHei\", sans-serif; margin: 24px auto; max-width: 960px; color: #212730; }\n\
    h1 { font-size: 20px; } .meta { color: #78879f; font-size: 13px; }\n\
    table { border-collapse: collapse; width: 100%; font-size: 13px; }\n\
    th, td { border: 1px solid #e3e0da; padding: 6px 10px; text-align: left; vertical-align: top; }\n\
    th { background: #f5f1e8; }\n\
    .done { text-decoration: line-through; color: #78879f; }\n\
    </style>\n</head>\n<body>\n";

pub fn render_html(rows: &[SearchRow], generated: &str) -> String {
    let mut out = format!(
        "{HTML_HEAD}<h1>LiteDo 检索导出</h1>\n<p class=\"meta\">生成时间：{} ｜ 共 {} 条</p>\n\
         <table><thead><tr><th>标题</th><th>清单</th><th>安排</th><th>时间</th><th>优先级</th><th>重复</th><th>标签</th><th>详情 / 子任务</th><th>状态</th></tr></thead><tbody>\n",
        esc(generated),
        rows.len()
    );
    for row in rows {
        out.push_str(&format!(
            "<tr><td class=\"{}\">{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
            if row.done { "done" } else { "" },
            esc(&row.title),
            esc(row.list_name.as_deref().unwrap_or("未归清单")),
            esc(row.due_date.as_deref().unwrap_or("待安排")),
            esc(row.start_time.as_deref().unwrap_or("")),
            priority_text(row.priority),
            esc(&repeat_text(&row.repeat_rule)),
            esc(&row.tags.join("、")),
            esc(&row.notes).replace('\n', "<br>"),
            if row.done {
                format!("已完成{}", row.completed_at.as_ref().map(|at| format!("（{}）", esc(&at[..at.len().min(16)].replace("T", " ")))).unwrap_or_default())
            } else {
                "未完成".into()
            }
        ));
        if !row.step_titles.is_empty() {
            let items: Vec<String> = row.step_titles.iter().map(|s| format!("<li>{}</li>", esc(s))).collect();
            out.push_str(&format!(
                "<tr><td></td><td colspan=\"8\"><ul>{}</ul></td></tr>\n",
                items.join("")
            ));
        }
    }
    out.push_str("</tbody></table>\n</body>\n</html>\n");
    out
}

fn render_rows_text(rows: &[SearchRow]) -> String {
    let mut out = String::new();
    for row in rows {
        out.push_str(&format!(
            "[{}] {}｜清单：{}｜安排：{}｜{}｜优先级：{}｜{}{}\n",
            if row.done { "已完成" } else { "未完成" },
            row.title,
            row.list_name.as_deref().unwrap_or("未归清单"),
            row.due_date.as_deref().unwrap_or("待安排"),
            row.start_time.as_deref().unwrap_or("全天"),
            priority_text(row.priority),
            repeat_text(&row.repeat_rule),
            if row.tags.is_empty() { String::new() } else { format!("｜标签：{}", row.tags.join("、")) }
        ));
        if !row.notes.is_empty() {
            out.push_str(&format!("  详情：{}\n", row.notes.replace('\n', "\n  ")));
        }
        for step in &row.step_titles {
            out.push_str(&format!("  - {step}\n"));
        }
        out.push('\n');
    }
    out
}

fn render_csv(rows: &[SearchRow]) -> String {
    let mut out = String::from("标题,清单,安排日期,开始时间,优先级,重复,标签,状态,完成时间,详情,子任务\n");
    for row in rows {
        let cells = [
            csv_cell(&row.title),
            csv_cell(row.list_name.as_deref().unwrap_or("未归清单")),
            csv_cell(row.due_date.as_deref().unwrap_or("")),
            csv_cell(row.start_time.as_deref().unwrap_or("")),
            priority_text(row.priority).to_string(),
            repeat_text(&row.repeat_rule),
            csv_cell(&row.tags.join("、")),
            (if row.done { "已完成" } else { "未完成" }).to_string(),
            csv_cell(row.completed_at.as_deref().unwrap_or("")),
            csv_cell(&row.notes.replace('\n', " ")),
            csv_cell(&row.step_titles.join(" / ")),
        ];
        out.push_str(&cells.join(","));
        out.push('\n');
    }
    out
}

/// 按格式导出（V-03/V-04/V-05）。返回写给文件的字节数。
/// HTML 图文文档、纯文本清单原生支持；Word/Excel 用 HTML 兼容内容存 .doc/.xls（Word/Excel 都能打开）。
/// PDF 需要额外依赖，前端置灰。
pub fn export(rows: &[SearchRow], format: &str, path: &str, generated: &str) -> AppResult<usize> {
    let content = match format {
        "html" => render_html(rows, generated),
        "doc" => {
            let mut html = render_html(rows, generated);
            html = html.replace(
                "<style>",
                "<style><!--\ntable { border-collapse: collapse; } th, td { border: 1px solid #999; }\n-->",
            );
            html
        }
        "xls" => {
            let mut html = render_html(rows, generated);
            html = html.replace(
                "<style>",
                "<style><!--\ntable { border-collapse: collapse; } th, td { border: 1px solid #999; }\n-->",
            );
            html
        }
        "csv" => render_csv(rows),
        "txt" => {
            let mut text = format!("LiteDo 检索导出（{generated}）\n\n");
            text.push_str(&render_rows_text(rows));
            text
        }
        _ => return fail(format!("不支持的导出格式：{format}")),
    };
    let len = content.len();
    std::fs::write(path, content)?;
    Ok(len)
}
