//! 可阅读副本（W-03）：把全部待办渲染成一个静态 HTML，只用于查看，不能导回应用恢复。

use rusqlite::Connection;

use crate::error::AppResult;
use crate::settings::{DateAttribution, OverdueMode, SortMode};
use crate::todos::{self, Todo};

/// HTML 转义
fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn priority_label(priority: crate::todos::Priority) -> &'static str {
    match priority {
        crate::todos::Priority::High => "高",
        crate::todos::Priority::Medium => "中",
        crate::todos::Priority::Low => "低",
        crate::todos::Priority::None => "",
    }
}

fn repeat_label(rule: &Option<String>) -> String {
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

fn render_steps(steps: &[crate::todos::Step], depth: usize) -> String {
    if steps.is_empty() {
        return String::new();
    }
    let mut out = String::from("<ul class=\"steps\">");
    for step in steps {
        out.push_str(&format!(
            "<li class=\"{}\">{}{}</li>",
            if step.done { "done" } else { "" },
            esc(&step.title),
            render_steps(&step.children, depth + 1)
        ));
    }
    out.push_str("</ul>");
    out
}

fn render_todo(todo: &Todo) -> String {
    let mut out = String::from("<tr>");
    out.push_str(&format!(
        "<td class=\"{}\">{}</td>",
        if todo.done { "title done" } else { "title" },
        esc(&todo.title)
    ));
    out.push_str(&format!(
        "<td>{}</td>",
        esc(&todo.due_date.clone().unwrap_or_else(|| "待安排".into()))
    ));
    let mut extras = Vec::new();
    let priority = priority_label(todo.priority);
    if !priority.is_empty() {
        extras.push(format!("优先级 {}", priority));
    }
    let repeat = repeat_label(&todo.repeat_rule);
    if !repeat.is_empty() {
        extras.push(format!("重复 {}", repeat));
    }
    for tag in &todo.tags {
        extras.push(format!("标签 {}", esc(&tag.name)));
    }
    if todo.pinned {
        extras.push("置顶".into());
    }
    out.push_str(&format!("<td>{}</td>", extras.join("、")));
    let mut detail = String::new();
    if !todo.notes.is_empty() {
        detail.push_str(&format!("<div class=\"notes\">{}</div>", esc(&todo.notes).replace('\n', "<br>")));
    }
    detail.push_str(&render_steps(&todo.steps, 0));
    out.push_str(&format!("<td>{}</td>", detail));
    if todo.done {
        out.push_str(&format!(
            "<td class=\"done-cell\">已完成{}</td>",
            todo.completed_at
                .as_ref()
                .map(|at| format!("（{}）", esc(&at[..at.len().min(16)].replace("T", " "))))
                .unwrap_or_default()
        ));
    } else {
        out.push_str("<td></td>");
    }
    out.push_str("</tr>");
    out
}

/// 生成整份 HTML
pub fn render(conn: &Connection, generated: &str) -> AppResult<String> {
    let options = todos::ViewOptions {
        overdue: OverdueMode::Show,
        sort: SortMode::AddedDesc,
        attribution: DateAttribution::Work,
        week_start_sunday: false,
    };
    let todos = todos::list_by_view(conn, "all", None, &options)?;
    let mut body = String::new();

    // 按清单分组；没归清单的放最后
    let mut groups: Vec<(String, Vec<&Todo>)> = Vec::new();
    for todo in &todos {
        let key = todo.list_name.clone().unwrap_or_else(|| "未归清单".into());
        match groups.iter_mut().find(|(name, _)| *name == key) {
            Some((_, bucket)) => bucket.push(todo),
            None => groups.push((key, vec![todo])),
        }
    }
    for (name, bucket) in &groups {
        body.push_str(&format!("<h2>{}</h2>", esc(name)));
        body.push_str(
            "<table><thead><tr><th>标题</th><th>安排</th><th>属性</th><th>详情 / 子任务</th><th>状态</th></tr></thead><tbody>",
        );
        for todo in bucket {
            body.push_str(&render_todo(todo));
        }
        body.push_str("</tbody></table>");
    }
    if groups.is_empty() {
        body.push_str("<p class=\"empty\">还没有待办。</p>");
    }

    Ok(format!(
        "<!doctype html>\n<html lang=\"zh-CN\">\n<head>\n<meta charset=\"utf-8\">\n<title>LiteDo 可阅读副本</title>\n\
         <style>\n\
         body {{ font-family: \"Segoe UI\", \"Microsoft YaHei\", sans-serif; margin: 24px auto; max-width: 960px; color: #212730; }}\n\
         h1 {{ font-size: 22px; }} h2 {{ font-size: 16px; margin-top: 28px; border-bottom: 1px solid #e3e0da; padding-bottom: 6px; }}\n\
         .meta {{ color: #78879f; font-size: 13px; }}\n\
         .note {{ background: #faf6ef; border: 1px solid #e3e0da; border-radius: 8px; padding: 10px 14px; color: #5c6a80; font-size: 13px; }}\n\
         table {{ border-collapse: collapse; width: 100%; font-size: 13px; }}\n\
         th, td {{ border: 1px solid #e3e0da; padding: 6px 10px; text-align: left; vertical-align: top; }}\n\
         th {{ background: #f5f1e8; }}\n\
         .title.done {{ text-decoration: line-through; color: #78879f; }}\n\
         .done-cell {{ color: #5b8c5a; white-space: nowrap; }}\n\
         .notes {{ color: #5c6a80; margin-top: 4px; }}\n\
         .steps {{ margin: 4px 0 0; padding-left: 18px; }}\n\
         .steps li.done {{ text-decoration: line-through; color: #78879f; }}\n\
         .empty {{ color: #78879f; }}\n\
         </style>\n</head>\n<body>\n<h1>LiteDo 可阅读副本</h1>\n\
         <p class=\"meta\">生成时间：{generated}</p>\n\
         <p class=\"note\">本副本仅用于查看，不能导回应用恢复。换电脑或恢复数据请使用「数据」页的备份。</p>\n\
         {body}\n</body>\n</html>\n",
        generated = esc(generated),
        body = body
    ))
}
