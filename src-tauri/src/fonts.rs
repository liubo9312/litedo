//! 本机字体枚举（Q-05）：读注册表 Fonts 键，给设置里的"字体"下拉用。

use std::collections::BTreeSet;

use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::RegKey;

/// 本机已安装字体的显示名，按名称排序去重。
pub fn list() -> Vec<String> {
    let mut names = BTreeSet::new();
    // 系统级字体在 HKLM，当前用户装的在 HKCU，两处都收
    for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let path = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts";
        let Ok(key) = RegKey::predef(hive).open_subkey_with_flags(path, KEY_READ) else {
            continue;
        };
        for value in key.enum_values().flatten() {
            if let Some(clean) = clean_font_name(&value.0) {
                names.insert(clean);
            }
        }
    }
    // 注册表把"Arial Bold"这类样式也记成一条；同族的正体（"Arial"）也在时，样式条目不是独立字族，去掉
    let mut list: Vec<String> = names
        .iter()
        .filter(|name| !is_style_variant(name, &names))
        .cloned()
        .collect();
    // 注册表只记英文名；把常见中文字体换成用户熟悉的本地化名（CSS 两个名字都认）
    for (english, localized) in LOCALIZED_NAMES {
        if let Some(found) = list.iter().position(|name| name == english) {
            list[found] = localized.to_string();
        }
    }
    list.sort();
    list
}

/// 常见中文字体的本地化显示名（英文注册表名 → 中文名）
const LOCALIZED_NAMES: &[(&str, &str)] = &[
    ("DengXian", "等线"),
    ("FangSong", "仿宋"),
    ("KaiTi", "楷体"),
    ("Microsoft JhengHei", "微軟正黑體"),
    ("Microsoft YaHei", "微软雅黑"),
    ("NSimSun", "新宋体"),
    ("SimHei", "黑体"),
    ("SimSun", "宋体"),
];

/// "X Bold" / "X Italic" / "X Bold Italic" 在 X 也在列表里时只是样式，不算字族
fn is_style_variant(name: &str, families: &BTreeSet<String>) -> bool {
    for suffix in [" Bold", " Italic", " Bold Italic"] {
        if let Some(base) = name.strip_suffix(suffix) {
            if families.contains(base) {
                return true;
            }
        }
    }
    false
}

/// 注册表的值名带类型后缀，还有一族共用的合并写法：
/// "Microsoft YaHei & Microsoft YaHei UI (TrueType)" → "Microsoft YaHei"。
fn clean_font_name(raw: &str) -> Option<String> {
    let mut base = raw.split(" & ").next()?.trim();
    for suffix in ["(TrueType)", "(OpenType)", "(Raster)", "(Vector)", "(All res)"] {
        if let Some(stripped) = base.strip_suffix(suffix) {
            base = stripped.trim_end();
        }
    }
    if base.is_empty() {
        None
    } else {
        Some(base.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::{clean_font_name, is_style_variant};
    use std::collections::BTreeSet;

    #[test]
    fn strips_suffixes_and_families() {
        assert_eq!(clean_font_name("Microsoft YaHei & Microsoft YaHei UI (TrueType)").as_deref(), Some("Microsoft YaHei"));
        assert_eq!(clean_font_name("Arial (TrueType)").as_deref(), Some("Arial"));
        assert_eq!(clean_font_name("微软雅黑 (OpenType)").as_deref(), Some("微软雅黑"));
        assert_eq!(clean_font_name("(TrueType)"), None);
    }

    #[test]
    fn drops_style_variants_but_keeps_real_families() {
        let mut set = BTreeSet::new();
        for name in ["Arial", "Arial Bold", "Arial Bold Italic", "Arial Black", "Arial Narrow"] {
            set.insert(name.to_string());
        }
        assert!(is_style_variant("Arial Bold", &set));
        assert!(is_style_variant("Arial Bold Italic", &set));
        // "Arial Black" 没有对应的正体 "Arial Black" 被剔的情况，它是独立字族
        assert!(!is_style_variant("Arial Black", &set));
        assert!(!is_style_variant("Arial Narrow", &set));
    }
}
