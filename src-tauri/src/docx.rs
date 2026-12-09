//! 极简 OOXML（docx）生成：只覆盖每日日志要用的标题/段落/图片。
//! 飞书的 Markdown 导入带不了图片，所以含图日志改走 docx 导入（图片嵌进正文）。

use std::io::Write as _;

use crate::error::{AppError, AppResult};

pub enum Block {
    Heading(String),
    Paragraph(String),
    /// 图片字节 + 扩展名（png/jpg/jpeg/webp）
    Image(Vec<u8>, String),
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// 从图片字节里读像素尺寸（PNG / JPEG / WebP），读不出就按 4:3 处理。
fn image_size(bytes: &[u8]) -> (u32, u32) {
    if bytes.len() > 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap_or([0; 4]));
        let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap_or([0; 4]));
        if w > 0 && h > 0 {
            return (w, h);
        }
    }
    if bytes.len() > 4 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        let mut i = 2;
        while i + 9 < bytes.len() {
            if bytes[i] != 0xFF {
                i += 1;
                continue;
            }
            let marker = bytes[i + 1];
            if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
                let h = u16::from_be_bytes(bytes[i + 5..i + 7].try_into().unwrap_or([0; 2])) as u32;
                let w = u16::from_be_bytes(bytes[i + 7..i + 9].try_into().unwrap_or([0; 2])) as u32;
                if w > 0 && h > 0 {
                    return (w, h);
                }
            }
            let len = u16::from_be_bytes(bytes[i + 2..i + 4].try_into().unwrap_or([0; 2])) as usize;
            if len < 2 {
                break;
            }
            i += 2 + len;
        }
    }
    if bytes.len() > 30 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        match &bytes[12..16] {
            b"VP8X" if bytes.len() > 30 => {
                let w = (bytes[24] as u32) | ((bytes[25] as u32) << 8) | ((bytes[26] as u32) << 16);
                let h = (bytes[27] as u32) | ((bytes[28] as u32) << 8) | ((bytes[29] as u32) << 16);
                if w > 0 && h > 0 {
                    return (w + 1, h + 1);
                }
            }
            b"VP8 " => {
                let w = (u16::from_le_bytes(bytes[26..28].try_into().unwrap_or([0; 2])) & 0x3fff) as u32;
                let h = (u16::from_le_bytes(bytes[28..30].try_into().unwrap_or([0; 2])) & 0x3fff) as u32;
                if w > 0 && h > 0 {
                    return (w, h);
                }
            }
            b"VP8L" if bytes.len() > 25 => {
                let n = u32::from_le_bytes(bytes[21..25].try_into().unwrap_or([0; 4]));
                let w = (n & 0x3fff) + 1;
                let h = ((n >> 14) & 0x3fff) + 1;
                return (w, h);
            }
            _ => {},
        }
    }
    (600, 450)
}

fn image_paragraph(bytes: &[u8], rel_index: usize, ext: &str) -> AppResult<String> {
    let (w, h) = image_size(bytes);
    // 正文宽约 450pt，图片太宽就缩到 450px，保持宽高比
    let max_w = 450.0_f64;
    let scale = (max_w / w as f64).min(1.0);
    let cx = (w as f64 * scale) as u64 * 9525;
    let cy = (h as f64 * scale) as u64 * 9525;
    let n = rel_index + 1;
    Ok(format!(
        r#"<w:p><w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{cx}" cy="{cy}"/><wp:docPr id="{n}" name="Picture {n}"/><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="{n}" name="image{n}.{ext}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rId{n}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#
    ))
}

fn text_paragraph(text: &str, heading: bool) -> String {
    let run_props = if heading {
        r#"<w:rPr><w:b/><w:sz w:val="30"/></w:rPr>"#
    } else {
        ""
    };
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="{}" w:after="{}"/></w:pPr><w:r>{run_props}<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        if heading { "160" } else { "40" },
        if heading { "80" } else { "40" },
        xml_escape(text)
    )
}

/// 打包成 .docx 字节流。
pub fn build(blocks: &[Block]) -> AppResult<Vec<u8>> {
    let mut body = String::new();
    let mut rels = String::new();
    let mut content_types_exts: Vec<String> = Vec::new();
    let mut media: Vec<(String, Vec<u8>)> = Vec::new(); // (media 文件名, 字节)
    let mut image_index = 0usize;
    for block in blocks {
        match block {
            Block::Heading(text) => body.push_str(&text_paragraph(text, true)),
            Block::Paragraph(text) => body.push_str(&text_paragraph(text, false)),
            Block::Image(bytes, ext) => {
                let media_name = format!("image{}.{}", image_index + 1, ext);
                let content_type = match ext.as_str() {
                    "jpg" | "jpeg" => "image/jpeg",
                    "webp" => "image/webp",
                    _ => "image/png",
                };
                let decl = format!(
                    r#"<Default Extension="{ext}" ContentType="{content_type}"/>"#
                );
                if !content_types_exts.contains(&decl) {
                    content_types_exts.push(decl);
                }
                rels.push_str(&format!(
                    r#"<Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/{media_name}"/>"#,
                    image_index + 1
                ));
                body.push_str(&image_paragraph(bytes, image_index, ext)?);
                media.push((media_name, bytes.clone()));
                image_index += 1;
            }
        }
    }
    if body.is_empty() {
        return Err(AppError::Msg("日志内容是空的".into()));
    }

    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr></w:body></w:document>"#
    );
    let content_types = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{}</Types>"#,
        content_types_exts.join("")
    );
    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
    let document_rels = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{}</Relationships>"#,
        rels
    );

    let mut cursor = std::io::Cursor::new(Vec::new());
    let packed = (|| -> Result<Vec<u8>, String> {
        let mut zip = zip::ZipWriter::new(&mut cursor);
        let options = zip::write::SimpleFileOptions::default();
        macro_rules! put {
            ($name:expr, $data:expr) => {
                zip.start_file($name, options).map_err(|e| e.to_string())?;
                zip.write_all($data).map_err(|e| e.to_string())?;
            };
        }
        put!("[Content_Types].xml", content_types.as_bytes());
        put!("_rels/.rels", root_rels.as_bytes());
        put!("word/document.xml", document.as_bytes());
        put!("word/_rels/document.xml.rels", document_rels.as_bytes());
        for (name, bytes) in &media {
            put!(format!("word/media/{name}"), bytes);
        }
        zip.finish().map_err(|e| e.to_string())?;
        Ok(cursor.into_inner())
    })()
    .map_err(|error| AppError::Msg(format!("docx 打包失败：{error}")))?;
    Ok(packed)
}

/// 日志占位符里的文件名：`![图片](litedo-log:xxxx.png)` → `xxxx.png`，只收文件名防路径穿越。
fn parse_local_image(line: &str) -> Option<String> {
    let start = line.find("](litedo-log:")? + "](litedo-log:".len();
    let rest = &line[start..];
    let end = rest.find(')')?;
    let name = &rest[..end];
    if name.is_empty() || name.contains('/') || name.contains('\\') || name.contains("..") {
        return None;
    }
    Some(name.to_string())
}

/// 把当天日志的 Markdown 变成 docx：文字照排，litedo-log: 占位符换成真实图片。
pub fn build_log_docx(app: &tauri::AppHandle, day: &str, markdown: &str) -> AppResult<Vec<u8>> {
    let dir = crate::datapath::resolve(app)
        .join("daily-log-images")
        .join(day);
    let mut blocks: Vec<Block> = Vec::new();
    for line in markdown.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('#') {
            blocks.push(Block::Heading(rest.trim().to_string()));
            continue;
        }
        if trimmed.starts_with("![") {
            if let Some(name) = parse_local_image(trimmed) {
                let bytes = std::fs::read(dir.join(&name))
                    .map_err(|_| AppError::Msg(format!("日志图片丢失：{name}，重新插入后再推")))?;
                let ext = name.rsplit('.').next().unwrap_or("png").to_lowercase();
                blocks.push(Block::Image(bytes, ext));
                continue;
            }
        }
        blocks.push(Block::Paragraph(trimmed.to_string()));
    }
    build(&blocks)
}
