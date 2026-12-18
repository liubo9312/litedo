//! 设置项。整份设置以一段 JSON 存在 `app_settings` 里，缺的字段取默认值。

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{fail, AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DockSide {
    Left,
    /// 默认。早期版本存过“不贴边”（none），读到时按这一种算：原版只有六种贴边方式，没有不贴边这一项。
    #[serde(alias = "none")]
    Right,
    Top,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DockMode {
    /// 收起后保留页签（PN-05）
    Tab,
    /// 收起后完全隐藏（PN-06）
    Hidden,
}

/// 逾期待办怎么处理（TD-13）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OverdueMode {
    /// 在今天列表里显示
    Show,
    /// 不显示
    Hide,
    /// 每天询问是否延续
    Ask,
}

fn default_tab_size() -> i64 {
    13
}

/// 四象限的归类和筛选（P-03、P-04）。存成一个 JSON 小节，窗口里改完整体保存。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QuadrantSettings {
    /// 归类模式：默认（优先级直接映射）或高级（重要性+紧急性组合）
    pub mode: QuadrantMode,
    /// 高级模式：哪些优先级算「重要」（1 高 2 中 3 低；0 无）
    pub important_priorities: Vec<i64>,
    /// 高级模式：哪些时间安排算「紧急」：today / week / month / unscheduled
    pub urgent_arrangements: Vec<String>,
    /// 高级模式：截止日在几天内也算紧急（0 不启用，1/3/7）
    pub deadline_days: i64,
    /// 显示范围：清单（None 是所有）
    pub list_filter: Option<String>,
    /// 显示范围：优先级（None 是所有）
    pub priority_filter: Option<i64>,
    /// 显示内容：all / pending / done
    pub show_mode: QuadrantShow,
    /// 已完成范围：today / week / month / all
    pub done_range: QuadrantDoneRange,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuadrantMode {
    #[default]
    Default,
    Advanced,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuadrantShow {
    #[default]
    All,
    Pending,
    Done,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuadrantDoneRange {
    #[default]
    Today,
    Week,
    Month,
    All,
}

impl Default for QuadrantSettings {
    fn default() -> Self {
        Self {
            mode: QuadrantMode::Default,
            important_priorities: vec![1, 2],
            urgent_arrangements: vec![String::from("today"), String::from("week")],
            deadline_days: 0,
            list_filter: None,
            priority_filter: None,
            show_mode: QuadrantShow::All,
            done_range: QuadrantDoneRange::Today,
        }
    }
}

fn default_tab_count() -> i64 {
    10
}

fn default_body_font() -> i64 {
    13
}

fn default_ui_font() -> i64 {
    13
}

fn default_tab_width_mode() -> TabWidthMode {
    TabWidthMode::Whole
}

fn default_rail_width() -> i64 {
    56
}

fn default_true() -> bool {
    true
}

fn default_detail_lines() -> i64 {
    3
}

fn default_dnd_start() -> String {
    String::from("22:00")
}

fn default_dnd_end() -> String {
    String::from("08:00")
}

/// 四象限排序（本次更新）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuadrantSort {
    /// 按时间：未完成按截止时间，已完成按完成时间
    #[default]
    Time,
    /// 按添加时间
    Added,
    /// 按优先级
    Priority,
    /// 手动（当前列表顺序）
    Manual,
}

/// 进度显示（本次更新）：指定待办（进度被设置过的）或全部待办显示进度。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProgressMode {
    #[default]
    Selected,
    All,
}

/// 进度展示方式（Y-07）：胶囊（默认）、进度条、细环、水位。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProgressStyle {
    #[default]
    Capsule,
    Bar,
    Ring,
    Water,
}

/// 一周开始日（R-05）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WeekStart {
    #[default]
    Mon,
    Sun,
}

/// 页签宽度模式（A-20）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TabWidthMode {
    /// 整列调整（默认）
    #[default]
    Whole,
    /// 按内容调整
    Auto,
}

/// 列表排序方式（F-04）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SortMode {
    /// 按添加顺序倒排（默认）：新待办在最前面，可手动拖动
    #[default]
    AddedDesc,
    /// 按添加顺序正排：组内按添加时间从早到晚
    AddedAsc,
    /// 按优先级：组内高、中、低、无
    Priority,
    /// 按安排时间：逾期先看，再到跨日进行中、当天定时，全天在后
    Due,
    /// 按截止时间（本次更新）：先按安排日期，时间段按结束时间算，只有开始时间的按开始时间
    Deadline,
}

/// 待办日期归属（F-08）：逾期完成后显示在哪一天。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DateAttribution {
    /// 工作记录（默认）：显示在实际完成日期
    #[default]
    Work,
    /// 计划执行：保留在原安排日期
    Plan,
}

/// 窗口位置和大小。位置是物理像素，大小是逻辑像素。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WindowState {
    pub x: i32,
    pub y: i32,
    pub width: f64,
    pub height: f64,
    /// 位置是否有效。第一次启动时还没有存过位置，要先贴到屏幕边缘。
    pub placed: bool,
    /// 是否收起到只剩页签栏（PN-05、PN-07）。收起时上面的宽高仍然是展开后的大小。
    pub collapsed: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        // PN-01：默认 480×680
        Self { x: 0, y: 0, width: 480.0, height: 680.0, placed: false, collapsed: false }
    }
}

/// 全局快捷键（S 组）。原版的默认组合键未收录（S-06 待核），这里用自拟的 Ctrl+Alt 系默认。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ShortcutsSettings {
    /// 显示或聚焦主面板
    pub show_panel: String,
    /// 打开快速添加（显示面板并把光标放进输入框）
    pub quick_add: String,
    /// 隐藏主面板
    pub hide_panel: String,
}

impl Default for ShortcutsSettings {
    fn default() -> Self {
        Self {
            show_panel: "Ctrl+Alt+L".into(),
            quick_add: "Ctrl+Alt+A".into(),
            hide_panel: "Ctrl+Alt+H".into(),
        }
    }
}

impl ShortcutsSettings {
    fn check(&self) -> AppResult<()> {
        for combo in [&self.show_panel, &self.quick_add, &self.hide_panel] {
            let upper = combo.to_uppercase();
            let ok = upper.is_empty()
                || upper.contains("CTRL")
                || upper.contains("ALT")
                || (upper.starts_with('F') && upper[1..].parse::<u8>().map(|n| (1..=12).contains(&n)).unwrap_or(false));
            if !ok {
                return fail("快捷键只能用 Ctrl、Alt 组合键或 F1 到 F12");
            }
        }
        // 两个动作不能共用同一组合键
        let values = [&self.show_panel.to_uppercase(), &self.quick_add.to_uppercase(), &self.hide_panel.to_uppercase()];
        for (i, a) in values.iter().enumerate() {
            if a.is_empty() {
                continue;
            }
            for b in values.iter().skip(i + 1) {
                if a == b && !b.is_empty() {
                    return fail("同一个快捷键不能绑定两个动作");
                }
            }
        }
        Ok(())
    }
}

/// 十类文字的自定义颜色（Q-06）：每类 None 跟随皮肤；便签两类先占位，便签功能建好后生效
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FontColors {
    pub tab: Option<String>,
    pub nav: Option<String>,
    pub todo_title: Option<String>,
    pub todo_detail: Option<String>,
    pub date_remind: Option<String>,
    pub note_title: Option<String>,
    pub note_detail: Option<String>,
    pub done_todo: Option<String>,
    pub ui_title: Option<String>,
    pub hint: Option<String>,
}

impl FontColors {
    fn check(&self) -> AppResult<()> {
        for color in [&self.tab, &self.nav, &self.todo_title, &self.todo_detail, &self.date_remind, &self.note_title, &self.note_detail, &self.done_todo, &self.ui_title, &self.hint] {
            if let Some(value) = color {
                let ok = value.len() == 7 && value.starts_with('#') && value[1..].chars().all(|c| c.is_ascii_hexdigit());
                if !ok {
                    return fail("字体颜色要用 #RRGGBB 的写法");
                }
            }
        }
        Ok(())
    }
}

/// 日历视图窗口自己的设置：透明度单独算，位置和大小也单独记（CL-01、CL-11）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CalendarSettings {
    /// 不透明度，0 到 1，可以为 0
    pub opacity: f64,
    /// 窗口置顶
    pub pinned: bool,
    /// 日历文字颜色（用户自选；None 是跟随透明度自适应）
    #[serde(default)]
    pub font_color: Option<String>,
    /// 显示日筛选（2026-11 更新）：全部日期 / 工作日 / 休息日 / 自定义星期
    #[serde(default = "default_day_mode")]
    pub day_mode: String,
    /// 自定义星期勾选的日子（1=周一 … 7=周日），day_mode 为 custom 时生效
    #[serde(default)]
    pub custom_days: Vec<u8>,
    /// 保留有安排的日期：隐藏日期有待办时仍显示
    #[serde(default = "default_true")]
    pub keep_scheduled: bool,
    /// 待办条背景色（预留）：None 用主题默认
    #[serde(default)]
    pub todo_bg: Option<String>,
    /// 日历待办配色模式（本次更新）：list 按清单颜色（默认）/ priority 按优先级 / status 按状态
    #[serde(default = "default_todo_color_mode")]
    pub todo_color_mode: String,
    /// 日历里当天待办的排序方式（本次更新）：manual / deadline / time / priority / added
    /// 注意要给函数默认值：字段级 #[serde(default)] 对 String 是空串，会让 check 报“排序方式不对”
    #[serde(default = "default_cal_sort")]
    pub sort: String,
    /// 月视图显示模式（本次更新）：default 常规 / compact 紧凑（原版风格，色块铺满格子）
    #[serde(default = "default_display_mode")]
    pub display_mode: String,
    pub window: WindowState,
}

fn default_day_mode() -> String {
    "all".into()
}

fn default_cal_sort() -> String {
    "manual".into()
}

fn default_todo_color_mode() -> String {
    "list".into()
}

fn default_display_mode() -> String {
    "default".into()
}

fn default_expand_mode() -> String {
    "hover".into()
}

fn default_feishu_folder() -> String {
    String::from("工作日志")
}

fn default_log_remind_time() -> String {
    String::from("18:00")
}

impl Default for CalendarSettings {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            pinned: false,
            font_color: None,
            day_mode: default_day_mode(),
            custom_days: Vec::new(),
            keep_scheduled: true,
            todo_bg: None,
            todo_color_mode: default_todo_color_mode(),
            sort: default_cal_sort(),
            display_mode: default_display_mode(),
            window: WindowState { width: 960.0, height: 640.0, ..WindowState::default() },
        }
    }
}

pub const DEFAULT_SKIN: &str = "warm-order";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub skin: String,
    /// 界面字号缩放，1 为 13 号正文
    pub font_scale: f64,
    /// 面板不透明度，0.1 到 1（PN-24）
    pub opacity: f64,
    /// 鼠标离开后自动收起（PN-11）
    pub auto_collapse: bool,
    /// 置顶（PN-12）
    pub always_on_top: bool,
    pub dock_side: DockSide,
    pub dock_mode: DockMode,
    /// 标题前显示序号（TD-10）
    pub numbering: bool,
    pub overdue_mode: OverdueMode,
    /// 列表排序方式（F-04）
    pub sort_mode: SortMode,
    /// 最近一次弹出“逾期任务”询问的日期（F-06）。关闭弹窗后当天不再问，重开软件也一样
    #[serde(default)]
    pub overdue_asked_on: Option<String>,
    /// 页签字号，13 到 20（A-21）。和界面字号比取大的那个，不叠加
    #[serde(default = "default_tab_size")]
    pub tab_size: i64,
    /// 页签展示数量，3 到 20（A-22）。包含待办、便签库和＋
    #[serde(default = "default_tab_count")]
    pub tab_count: i64,
    /// 页签宽度模式（A-20）：整列调整（默认）或按内容调整。按内容的独立宽度后续接入
    #[serde(default = "default_tab_width_mode")]
    pub tab_width_mode: TabWidthMode,
    /// 页签栏宽度（A-20 整列调整），44 到 120，默认 56。左右贴边收起后的窗口宽也用它
    #[serde(default = "default_rail_width")]
    pub rail_width: i64,
    /// 正文字号，10 到 20，默认 13（Q-03）。管待办/便签正文和安排日期、提醒、标签
    #[serde(default = "default_body_font")]
    pub body_font_size: i64,
    /// 一周开始日（R-05）：周一（默认）或周日
    #[serde(default)]
    pub week_start: WeekStart,
    /// 已完成的子任务排到同级末尾（显示顺序；不改存储顺序）
    #[serde(default = "default_true")]
    pub done_steps_end: bool,
    /// 列表显示详情（F-09）：标题下预览备注
    #[serde(default)]
    pub show_details: bool,
    /// 详情预览行数，1 到 8（F-09）
    #[serde(default = "default_detail_lines")]
    pub detail_lines: i64,
    /// 系统通知（R-03）：到点提醒发 Windows 通知
    #[serde(default)]
    pub notify_system: bool,
    /// 页签消息角标（R-03）：收起时待办页签显示待处理提醒数
    #[serde(default = "default_true")]
    pub notify_badge: bool,
    /// 托盘图标闪烁（R-03）：有新提醒时闪（托盘就绪后生效）
    #[serde(default)]
    pub notify_tray_blink: bool,
    /// 勿扰开始/结束，HH:mm；期间不弹系统通知（R-03）
    #[serde(default = "default_dnd_start")]
    pub dnd_start: String,
    #[serde(default = "default_dnd_end")]
    pub dnd_end: String,
    /// 开机自动启动（R-02）
    #[serde(default)]
    pub autostart: bool,
    /// 开机启动后隐藏到托盘（R-02）：仅自动启动那一次生效
    #[serde(default)]
    pub autostart_hide: bool,
    /// 四象限排序（本次更新）：时间（默认）/添加时间/优先级/手动
    #[serde(default)]
    pub quadrant_sort: QuadrantSort,
    /// 待办进度显示（本次更新）：指定待办显示（默认，进度被设置过的才显示）或全部显示
    #[serde(default)]
    pub progress_mode: ProgressMode,
    /// 进度展示方式：capsule 胶囊（默认）/ bar 进度条 / ring 细环 / water 水位
    #[serde(default)]
    pub progress_style: ProgressStyle,
    /// 完成动画（F-12）：cat 可爱猫咪（默认）/ check 简洁勾选 / off 关闭
    #[serde(default)]
    pub completion_anim: String,
    /// 提醒提示音（E-08）：ring-default（默认）等 / off 关闭
    #[serde(default)]
    pub remind_sound: String,
    /// 快速录音（E-11）：开启后输入框出现麦克风入口
    #[serde(default)]
    pub quick_record: bool,
    /// 首次启动引导看过没有（看过 = true，不再弹出）
    #[serde(default)]
    pub onboarded: bool,
    /// 首次启动已询问过数据存放位置
    #[serde(default)]
    pub data_loc_asked: bool,
    /// 界面字号，12 到 17，默认 13（Q-04）。管页签、导航、菜单和工具栏
    #[serde(default = "default_ui_font")]
    pub ui_font_size: i64,
    /// 本机字体（Q-05）：待办和便签正文用的字体名；空串是系统默认
    #[serde(default)]
    pub font_family: String,
    /// 十类文字的自定义颜色（Q-06）；None 是整组跟随皮肤，单项 None 是该项跟随皮肤
    #[serde(default)]
    pub font_colors: Option<FontColors>,
    /// 面板文字颜色（低透明度可读性）：None 跟随深浅切换，选了就整窗固定用
    #[serde(default)]
    pub font_color: Option<String>,
    /// 发现新版本时自动提醒（R-10/X-01）
    #[serde(default)]
    pub update_auto_remind: bool,
    /// 上次检查更新的时间（R-10/X-01）
    #[serde(default)]
    pub update_last_check: Option<String>,
    /// 全局快捷键（S 组）：动作 → 组合键，空串表示未设置
    #[serde(default)]
    pub shortcuts: ShortcutsSettings,
    /// 被隐藏的导航项 id（D-08）：空数组是默认导航
    #[serde(default)]
    pub nav_hidden: Vec<String>,
    /// 便签库页签是否已隐藏（本次更新）：右键便签库隐藏，其他页签的右键菜单恢复
    #[serde(default)]
    pub library_hidden: bool,
    /// 收起后的展开方式（本次更新）：hover 鼠标移入展开（默认）/ click 点击页签展开
    #[serde(default = "default_expand_mode")]
    pub expand_mode: String,
    /// 四象限的归类和筛选（P-03、P-04）
    #[serde(default)]
    pub quadrant: QuadrantSettings,
    /// 待办日期归属（F-08）
    pub date_attribution: DateAttribution,
    /// 飞书自建应用的 App ID/Secret（每日日志推草稿用）
    #[serde(default)]
    pub feishu_app_id: String,
    #[serde(default)]
    pub feishu_app_secret: String,
    /// 日志在飞书云空间落的文件夹名（根目录下，没有会自动建）
    #[serde(default = "default_feishu_folder")]
    pub feishu_folder: String,
    /// 日终提醒写日志：到点弹一次（当天只提醒一次）
    #[serde(default)]
    pub daily_log_remind: bool,
    #[serde(default = "default_log_remind_time")]
    pub daily_log_remind_time: String,
    /// 最近一次弹出日志提醒的日期（当天不重复提醒）
    #[serde(default)]
    pub daily_log_reminded_on: Option<String>,
    /// 隐藏锁（privacy-lock）：存 salt 和 SHA256 校验值，不存明文密码；两个都空 = 没启用
    #[serde(default)]
    pub privacy_salt: String,
    #[serde(default)]
    pub privacy_verifier: String,
    pub window: WindowState,
    pub calendar: CalendarSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            skin: DEFAULT_SKIN.to_string(),
            font_scale: 1.0,
            opacity: 1.0,
            auto_collapse: false,
            always_on_top: false,
            // 和原版一样，默认是“右侧保留页签”：面板贴屏幕右边缘，收起后留着页签栏。
            // 原版没有“不贴边”这一项；不想让它收起，就把右上角的自动收起关掉。
            dock_side: DockSide::Right,
            dock_mode: DockMode::Tab,
            numbering: true,
            overdue_mode: OverdueMode::Show,
            sort_mode: SortMode::AddedDesc,
            date_attribution: DateAttribution::Work,
            overdue_asked_on: None,
            tab_size: 13,
            tab_count: 10,
            tab_width_mode: TabWidthMode::Whole,
            rail_width: 56,
            body_font_size: 13,
            ui_font_size: 13,
            font_family: String::new(),
            font_colors: None,
            font_color: None,
            update_auto_remind: false,
            update_last_check: None,
            shortcuts: ShortcutsSettings::default(),
            nav_hidden: Vec::new(),
            library_hidden: false,
            expand_mode: default_expand_mode(),
            week_start: WeekStart::Mon,
            done_steps_end: true,
            show_details: false,
            detail_lines: 3,
            notify_system: true,
            notify_badge: true,
            notify_tray_blink: false,
            dnd_start: String::from("22:00"),
            dnd_end: String::from("08:00"),
            autostart: false,
            autostart_hide: false,
            quadrant_sort: QuadrantSort::Time,
            progress_mode: ProgressMode::Selected,
            progress_style: ProgressStyle::Capsule,
            completion_anim: String::new(),
            remind_sound: String::new(),
            quick_record: false,
            onboarded: false,
            data_loc_asked: false,
            quadrant: QuadrantSettings::default(),
            feishu_app_id: String::new(),
            feishu_app_secret: String::new(),
            feishu_folder: default_feishu_folder(),
            daily_log_remind: false,
            daily_log_remind_time: default_log_remind_time(),
            daily_log_reminded_on: None,
            privacy_salt: String::new(),
            privacy_verifier: String::new(),
            window: WindowState::default(),
            calendar: CalendarSettings::default(),
        }
    }
}

impl Settings {
    fn check(&self) -> AppResult<()> {
        if !(0.1..=1.0).contains(&self.opacity) {
            return fail("透明度要在 10% 到 100% 之间");
        }
        if !(0.85..=1.6).contains(&self.font_scale) {
            return fail("字号缩放超出范围");
        }
        if !(13..=20).contains(&self.tab_size) {
            return fail("页签大小要在 13 到 20 之间");
        }
        if !(10..=20).contains(&self.body_font_size) {
            return fail("正文字号要在 10 到 20 之间");
        }
        if !(12..=17).contains(&self.ui_font_size) {
            return fail("界面字号要在 12 到 17 之间");
        }
        if !(1..=8).contains(&self.detail_lines) {
            return fail("详情预览行数要在 1 到 8 之间");
        }
        if !(44..=120).contains(&self.rail_width) {
            return fail("页签栏宽度要在 44 到 120 之间");
        }
        if !(3..=20).contains(&self.tab_count) {
            return fail("页签数量要在 3 到 20 之间");
        }
        if self.window.width < 240.0 || self.window.height < 240.0 {
            return fail("窗口大小超出范围");
        }
        if !(0.0..=1.0).contains(&self.calendar.opacity) {
            return fail("透明度要在 0% 到 100% 之间");
        }
        if self.calendar.window.width < 240.0 || self.calendar.window.height < 240.0 {
            return fail("窗口大小超出范围");
        }
        if !matches!(self.calendar.sort.as_str(), "manual" | "deadline" | "time" | "priority" | "added") {
            return fail("日历排序方式不对");
        }
        if !matches!(self.calendar.display_mode.as_str(), "default" | "compact") {
            return fail("日历显示模式不对");
        }
        if !matches!(self.calendar.todo_color_mode.as_str(), "list" | "priority" | "status") {
            return fail("日历待办配色方式不对");
        }
        if !matches!(self.expand_mode.as_str(), "hover" | "click") {
            return fail("展开方式不对");
        }
        if !matches!(self.calendar.day_mode.as_str(), "all" | "workday" | "restday" | "custom") {
            return fail("显示日筛选的方式不对");
        }
        if self.calendar.custom_days.iter().any(|d| !(1..=7).contains(d)) {
            return fail("自定义星期的勾选超出一周范围");
        }
        if self.font_family.chars().count() > 100 {
            return fail("字体名太长");
        }
        if let Some(colors) = &self.font_colors {
            colors.check()?;
        }
        self.shortcuts.check()?;
        if self.feishu_app_id.chars().count() > 100 || self.feishu_app_secret.chars().count() > 200 {
            return fail("飞书应用凭证太长");
        }
        if self.feishu_folder.trim().is_empty() || self.feishu_folder.chars().count() > 50 {
            return fail("飞书日志文件夹名要在 1 到 50 个字之间");
        }
        if !crate::timeutil::is_time(&self.daily_log_remind_time) {
            return fail("日志提醒时间的格式不对");
        }
        if self.privacy_salt.chars().count() > 128 || self.privacy_verifier.chars().count() > 128 {
            return fail("隐藏锁的校验数据不合法");
        }
        if let Some(color) = &self.font_color {
            let ok = color.len() == 7 && color.starts_with('#') && color[1..].chars().all(|c| c.is_ascii_hexdigit());
            if !ok {
                return fail("面板文字颜色要用 #RRGGBB 的写法");
            }
        }
        Ok(())
    }

    /// 现在是不是收起状态。
    pub fn is_collapsed(&self) -> bool {
        self.window.collapsed
    }
}

// ---- 隐藏锁（privacy-lock，对齐原版 privacy-lock-v1）----

fn sha256_hex(text: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    let out = hasher.finalize();
    out.iter().map(|b| format!("{b:02x}")).collect()
}

/// 隐私锁是否已设置密码。
pub fn privacy_configured(settings: &Settings) -> bool {
    !settings.privacy_salt.is_empty() && !settings.privacy_verifier.is_empty()
}

/// 首次设置密码（已设置过会拒绝，改密要先解除）。
pub fn privacy_setup(conn: &Connection, password: &str) -> AppResult<()> {
    let trimmed = password.trim();
    if trimmed.chars().count() < 4 {
        return fail("隐私锁密码至少 4 位");
    }
    if trimmed.chars().count() > 50 {
        return fail("隐私锁密码最长 50 位");
    }
    let mut current = load(conn)?;
    if privacy_configured(&current) {
        return fail("已设置过隐藏锁密码，要改动请先解除隐藏锁");
    }
    current.privacy_salt = crate::timeutil::new_id();
    current.privacy_verifier = sha256_hex(&format!("{}:{trimmed}", current.privacy_salt));
    save(conn, &current)
}

/// 校验密码。
pub fn privacy_verify(conn: &Connection, password: &str) -> bool {
    let ok = load(conn).map(|s| {
        privacy_configured(&s) && s.privacy_verifier == sha256_hex(&format!("{}:{}", s.privacy_salt, password.trim()))
    });
    ok.unwrap_or(false)
}

/// 解除隐私锁：清掉密码和所有便签的锁定标记。
pub fn privacy_clear(conn: &Connection, password: &str) -> AppResult<()> {
    if !privacy_verify(conn, password) {
        return fail("密码不对");
    }
    let mut current = load(conn)?;
    current.privacy_salt = String::new();
    current.privacy_verifier = String::new();
    save(conn, &current)?;
    conn.execute("UPDATE notes SET locked = 0", [])?;
    Ok(())
}

pub fn load(conn: &Connection) -> AppResult<Settings> {
    let json: Option<String> = conn
        .query_row("SELECT json FROM app_settings WHERE id = 1", [], |row| row.get(0))
        .optional()?;
    match json {
        Some(text) => {
            let mut settings: Settings = serde_json::from_str(&text).unwrap_or_default();
            normalize(&mut settings);
            Ok(settings)
        }
        None => Ok(Settings::default()),
    }
}

pub fn save(conn: &Connection, settings: &Settings) -> AppResult<()> {
    conn.execute(
        "INSERT INTO app_settings (id, json) VALUES (1, ?1)
         ON CONFLICT(id) DO UPDATE SET json = excluded.json",
        params![serde_json::to_string(settings)?],
    )?;
    Ok(())
}

/// 把前端发来的改动合并进当前设置。值为 null 表示恢复默认。
pub fn patch(conn: &Connection, changes: &Value) -> AppResult<Settings> {
    let current = load(conn)?;
    let mut merged = serde_json::to_value(&current)?;
    merge(&mut merged, changes);
    let mut next: Settings = serde_json::from_value(merged).map_err(|_| AppError::Msg("设置项的格式不对".into()))?;
    normalize(&mut next);
    next.check()?;
    save(conn, &next)?;
    Ok(next)
}

/// 窗口大小只在“合理”的范围内才值得记住。最小化、还没画出来或者被外部工具设坏时量到的大小，
/// 不拿来当下次启动的尺寸。
fn is_sane_size(value: f64) -> bool {
    value.is_finite() && (200.0..=20_000.0).contains(&value)
}

fn sane_size(value: f64, fallback: f64) -> f64 {
    if is_sane_size(value) { value } else { fallback }
}

/// 记下主面板的位置和大小。传进来的 `collapsed` 说明这次量到的是展开还是收起状态。
pub fn save_window(conn: &Connection, window: WindowState) -> AppResult<Settings> {
    let mut settings = load(conn)?;
    if is_sane_size(window.width) && is_sane_size(window.height) {
        settings.window = window;
    }
    save(conn, &settings)?;
    Ok(settings)
}

pub fn calendar_window(settings: &Settings) -> (f64, f64) {
    (
        sane_size(settings.calendar.window.width, 960.0).max(320.0),
        sane_size(settings.calendar.window.height, 640.0).max(240.0),
    )
}

/// 记下日历窗口的位置和大小。
pub fn save_calendar_window(conn: &Connection, window: WindowState) -> AppResult<()> {
    let mut settings = load(conn)?;
    if is_sane_size(window.width) && is_sane_size(window.height) {
        settings.calendar.window = window;
    }
    save(conn, &settings)
}

/// 存量设置里的坏值归位（本次更新的 sort 曾因 serde 字段默认值写成空串）
fn normalize(settings: &mut Settings) {
    if !matches!(settings.calendar.sort.as_str(), "manual" | "deadline" | "time" | "priority" | "added") {
        settings.calendar.sort = default_cal_sort();
    }
    if !matches!(settings.calendar.todo_color_mode.as_str(), "list" | "priority" | "status") {
        settings.calendar.todo_color_mode = default_todo_color_mode();
    }
}

/// 按 JSON 合并的规则叠加：对象逐键合并，null 表示删掉这一项（随后取默认值）。
fn merge(base: &mut Value, changes: &Value) {
    match (base, changes) {
        (Value::Object(b), Value::Object(c)) => {
            for (key, value) in c {
                match value {
                    Value::Null => {
                        b.remove(key);
                    }
                    _ => merge(b.entry(key.clone()).or_insert(Value::Null), value),
                }
            }
        }
        (b, c) => *b = c.clone(),
    }
}
