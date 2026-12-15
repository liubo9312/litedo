//! SQLite 连接与结构迁移。整个应用共用一个连接，用之前先取锁。

use std::{path::Path, sync::Mutex};

use rusqlite::Connection;

use crate::error::{AppError, AppResult};

pub struct Db(pub Mutex<Connection>);

/// 每个版本一段语句，只在库的版本小于它时执行一次。已发布的版本不要改，改动一律追加新版本。
const MIGRATIONS: &[&str] = &[
    // 1：待办、清单、标签、设置
    "
    CREATE TABLE lists (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL UNIQUE COLLATE NOCASE,
        sort_order INTEGER NOT NULL,
        created_at TEXT NOT NULL
    );

    CREATE TABLE tags (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL UNIQUE COLLATE NOCASE,
        color TEXT NOT NULL,
        sort_order INTEGER NOT NULL
    );

    CREATE TABLE todos (
        id TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        notes TEXT NOT NULL DEFAULT '',
        is_done INTEGER NOT NULL DEFAULT 0,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL,
        completed_at TEXT,
        due_date TEXT,
        due_end_date TEXT,
        start_time TEXT,
        end_time TEXT,
        remind_at TEXT,
        priority INTEGER NOT NULL DEFAULT 0,
        list_id TEXT REFERENCES lists(id) ON DELETE SET NULL,
        is_pinned INTEGER NOT NULL DEFAULT 0,
        pin_order INTEGER NOT NULL DEFAULT 0,
        sort_order INTEGER NOT NULL,
        progress INTEGER,
        steps_json TEXT NOT NULL DEFAULT '[]',
        deleted_at TEXT
    );
    CREATE INDEX todos_due ON todos(due_date);
    CREATE INDEX todos_completed ON todos(is_done, completed_at);
    CREATE INDEX todos_list ON todos(list_id);
    CREATE INDEX todos_deleted ON todos(deleted_at);

    CREATE TABLE todo_tags (
        todo_id TEXT NOT NULL REFERENCES todos(id) ON DELETE CASCADE,
        tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
        PRIMARY KEY (todo_id, tag_id)
    );

    CREATE TABLE app_settings (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        json TEXT NOT NULL
    );
    ",
    // 2：清单补上编辑弹窗需要的字段（K-01 到 K-03）
    "
    ALTER TABLE lists ADD COLUMN color TEXT;
    ALTER TABLE lists ADD COLUMN show_in_dates INTEGER NOT NULL DEFAULT 1;
    ALTER TABLE lists ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;
    ",
    // 3：逾期“每天询问”要记住用户明确保留的任务（F-06）
    "
    ALTER TABLE todos ADD COLUMN overdue_kept INTEGER NOT NULL DEFAULT 0;
    ",
    // 4：提醒投递记录（B-05 消息中心）：处理过的提醒不再回到列表里
    "
    CREATE TABLE reminder_log (
        todo_id TEXT NOT NULL REFERENCES todos(id) ON DELETE CASCADE,
        remind_at TEXT NOT NULL,
        handled_at TEXT NOT NULL,
        PRIMARY KEY (todo_id, remind_at)
    );
    ",
    // 5：进度显示状态（本次更新）：NULL 自动、0 关闭、1 开启
    "
    ALTER TABLE todos ADD COLUMN progress_state INTEGER;
    ",
    // 6：重复规则（本次更新）：存规则标识，生成引擎后续版本接入
    "
    ALTER TABLE todos ADD COLUMN repeat_rule TEXT;
    ",
    // 7：重复待办的逐日完成记录（E-05）：重复待办本体不标完成，哪天完成了记哪天
    "
    CREATE TABLE todo_done_dates (
        todo_id TEXT NOT NULL,
        day TEXT NOT NULL,
        done_at TEXT NOT NULL,
        PRIMARY KEY (todo_id, day)
    );
    ",
    // 8：重复待办的单次改期异常（O-11）：这一天不再按规则出现（改期成了一条独立待办）
    "
    CREATE TABLE todo_skip_dates (
        todo_id TEXT NOT NULL,
        day TEXT NOT NULL,
        PRIMARY KEY (todo_id, day)
    );
    ",
    // 9：便签（L 组）：doc 普通便签存 HTML 正文；timeline 时间轴便签的记录单独一张表
    "
    CREATE TABLE notes (
        id TEXT PRIMARY KEY,
        kind TEXT NOT NULL DEFAULT 'doc',
        title TEXT NOT NULL DEFAULT '',
        content TEXT NOT NULL DEFAULT '',
        tag_ids TEXT NOT NULL DEFAULT '[]',
        pinned INTEGER NOT NULL DEFAULT 0,
        pin_order INTEGER NOT NULL DEFAULT 0,
        topmost INTEGER NOT NULL DEFAULT 0,
        deleted_at TEXT,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );
    CREATE TABLE note_records (
        id TEXT PRIMARY KEY,
        note_id TEXT NOT NULL,
        happened_at TEXT NOT NULL,
        content TEXT NOT NULL DEFAULT '',
        remind_at TEXT,
        created_at TEXT NOT NULL
    );
    CREATE INDEX idx_note_records_note ON note_records(note_id, happened_at);
    ",
    // 10：便签标签关联（L-21）。迁移 9 已在开发库应用过，表单独补
    "
    CREATE TABLE IF NOT EXISTS note_tags (
        note_id TEXT NOT NULL,
        tag_id TEXT NOT NULL,
        PRIMARY KEY (note_id, tag_id)
    );
    ",
    // 11：便签库（N 组）——分组、侧边显示开关、归档
    "
    CREATE TABLE IF NOT EXISTS note_groups (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        sort_order INTEGER,
        created_at TEXT NOT NULL
    );
    ALTER TABLE notes ADD COLUMN group_id TEXT;
    ALTER TABLE notes ADD COLUMN show_side INTEGER NOT NULL DEFAULT 1;
    ALTER TABLE notes ADD COLUMN archived INTEGER NOT NULL DEFAULT 0;
    ",
    // 12：L-17 附件（元数据 JSON，文件在 app_data/attachments/<note_id>/）+ L-22 本地历史
    "
    ALTER TABLE notes ADD COLUMN attachments TEXT NOT NULL DEFAULT '[]';
    CREATE TABLE IF NOT EXISTS note_history (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        note_id TEXT NOT NULL,
        content TEXT NOT NULL,
        created_at TEXT NOT NULL
    );
    CREATE INDEX idx_note_history_note ON note_history(note_id, id DESC);
    ",
    // 13：待办模板（E-09），payload 存 {title, dueRule, dueDays, priority, steps, notes, tagNames}
    "
    CREATE TABLE IF NOT EXISTS todo_templates (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        payload TEXT NOT NULL DEFAULT '{}',
        sort_order INTEGER,
        created_at TEXT NOT NULL
    );
    ",
    // 14：便签分组页签（本次更新）：整个分组可“生成到侧边”，pinned = 是否已生成侧边页签
    "
    ALTER TABLE note_groups ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;
    ",
    // 15：提醒投递记录去掉指向 todos 的外键（本次更新）：时间轴记录的提醒也用它记
    //     “已处理”，记录 id 不是待办 id，旧外键会让插入直接报错。SQLite 改不了约束，重建表平移数据。
    "
    CREATE TABLE reminder_log_new (
        todo_id TEXT NOT NULL,
        remind_at TEXT NOT NULL,
        handled_at TEXT NOT NULL,
        PRIMARY KEY (todo_id, remind_at)
    );
    INSERT INTO reminder_log_new (todo_id, remind_at, handled_at)
        SELECT todo_id, remind_at, handled_at FROM reminder_log;
    DROP TABLE reminder_log;
    ALTER TABLE reminder_log_new RENAME TO reminder_log;
    ",
    // 16：时间轴记录归档（本次更新）：archived = 是否已归档（原时间轴下可查看/恢复）
    "
    ALTER TABLE note_records ADD COLUMN archived INTEGER NOT NULL DEFAULT 0;
    ",
    // 17：时间轴自动归档规则（本次更新）：每条时间轴便签一份规则
    "
    CREATE TABLE IF NOT EXISTS timeline_archive_rules (
        note_id TEXT PRIMARY KEY,
        enabled INTEGER NOT NULL DEFAULT 0,
        mode TEXT NOT NULL DEFAULT 'day',
        keep_amount INTEGER NOT NULL DEFAULT 7,
        keep_unit TEXT NOT NULL DEFAULT 'day',
        frequency TEXT NOT NULL DEFAULT 'daily',
        exec_time TEXT NOT NULL DEFAULT '00:10',
        last_run_date TEXT,
        last_run_at TEXT
    );
    ",
    // 18：时间轴记录的关联（本次更新）：记录 ↔ 待办/便签
    "
    CREATE TABLE IF NOT EXISTS note_record_links (
        record_id TEXT NOT NULL,
        target_type TEXT NOT NULL,
        target_id TEXT NOT NULL,
        created_at TEXT NOT NULL,
        PRIMARY KEY (record_id, target_type, target_id)
    );
    ",
    // 19：每日日志本地存档（推飞书前先留底）：按天一行，推送结果随行记
    "
    CREATE TABLE IF NOT EXISTS daily_logs (
        day TEXT PRIMARY KEY,
        markdown TEXT NOT NULL,
        feishu_url TEXT,
        feishu_token TEXT,
        pushed_at TEXT,
        updated_at TEXT NOT NULL
    );
    ",
    // 20：便签隐藏锁（对齐原版 privacy-lock）：锁上的便签内容要输密码才能看
    "
    ALTER TABLE notes ADD COLUMN locked INTEGER NOT NULL DEFAULT 0;
    ",
    // 21：提醒投递记录自愈（本次更新）：迁移 15 的重建漏了最后一步改名——建 new→拷数据→
    //     DROP 旧表，没把 new 改名回 reminder_log，跑过它的库只剩 reminder_log_new、没有
    //     reminder_log，到点提醒每次查询都报「no such table: reminder_log」（2026-12-15
    //     有用户的库实锤，表现=提醒全哑、铃铛永无角标）。已入库的存量库补不到 15 的改动，
    //     在这里把 reminder_log 按最终形态补出来；_new 里的历史处理记录由 open() 里的
    //     heal_reminder_log 搬回来再清掉。
    "
    CREATE TABLE IF NOT EXISTS reminder_log (
        todo_id TEXT NOT NULL,
        remind_at TEXT NOT NULL,
        handled_at TEXT NOT NULL,
        PRIMARY KEY (todo_id, remind_at)
    );
    ",
];

/// 打开（或新建）数据库，并补齐到最新结构。
pub fn open(path: &Path) -> AppResult<Db> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    Ok(Db(Mutex::new(open_connection(path)?)))
}

/// 打开一个库文件并补齐到最新结构（导入备份还原时也用它，旧备份能顺势升级）。
pub fn open_connection(path: &Path) -> AppResult<Connection> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    migrate(&conn)?;
    Ok(conn)
}

fn migrate(conn: &Connection) -> AppResult<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let tx = conn.unchecked_transaction()?;
    for (index, sql) in MIGRATIONS.iter().enumerate() {
        let next = index as i64 + 1;
        if version < next {
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", next)?;
        }
    }
    tx.commit()?;
    heal_reminder_log(conn)?;
    Ok(())
}

/// 自愈（本次更新）：跑过漏了改名的迁移 15 的库，处理记录全留在 reminder_log_new 里。
/// 迁移 21 已把 reminder_log 补建出来，这里把记录搬回来、清掉遗留的 _new 表。
/// 每次启动查一次 sqlite_master，代价可忽略；搬数据失败也不拦启动（自愈尽力而为）。
fn heal_reminder_log(conn: &Connection) -> AppResult<()> {
    let stray: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'reminder_log_new')",
        [],
        |row| row.get(0),
    )?;
    if !stray {
        return Ok(());
    }
    let _ = conn.execute(
        "INSERT OR IGNORE INTO reminder_log (todo_id, remind_at, handled_at)
         SELECT todo_id, remind_at, handled_at FROM reminder_log_new",
        [],
    );
    let _ = conn.execute("DROP TABLE IF EXISTS reminder_log_new", []);
    Ok(())
}

impl Db {
    /// 执行一组读操作。
    pub fn read<T>(&self, f: impl FnOnce(&Connection) -> AppResult<T>) -> AppResult<T> {
        let conn = self.connection()?;
        f(&conn)
    }

    /// 整库快照到目标路径（启动自动备份和手动导出共用）。目标已存在时先删（VACUUM INTO 不覆盖）。
    pub fn backup_to(&self, path: &Path) -> AppResult<()> {
        if path.exists() {
            let _ = std::fs::remove_file(path);
        }
        let conn = self.connection()?;
        conn.execute("VACUUM INTO ?1", [path.to_string_lossy().as_ref()])?;
        Ok(())
    }

    /// 执行一组写操作，中途出错时整体回滚。
    pub fn write<T>(&self, f: impl FnOnce(&Connection) -> AppResult<T>) -> AppResult<T> {
        let conn = self.connection()?;
        let tx = conn.unchecked_transaction()?;
        let out = f(&tx)?;
        tx.commit()?;
        Ok(out)
    }

    /// 直接拿连接（不走事务）。VACUUM 这类不能在事务里跑的语句用它。
    pub fn connection(&self) -> AppResult<std::sync::MutexGuard<'_, Connection>> {
        // 上一次操作中途崩溃会让锁中毒；这种情况下重启应用才能恢复。
        self.0.lock().map_err(|_| AppError::Msg("数据库正忙，请重启 LiteDo 后重试".into()))
    }
}
