# LiteDo

贴边的待办与便签，Windows 桌面应用。功能范围和验收标准见 `../docs/checklist/`。

技术栈：Tauri 2（Rust）+ SQLite + Vue 3 + TypeScript。

## 目录

| 位置 | 内容 |
|---|---|
| `src/` | 界面（Vue）。`stores/` 是状态，`components/` 是界面部件，`lib/` 是工具 |
| `src-tauri/src/` | 后端（Rust）。`commands.rs` 是前端能调用的命令，其余按功能分模块 |
| `src-tauri/icons/` | 程序图标，来自 `../brand/` |
| `scripts/` | 开发辅助脚本，见下面两节 |

## 开发环境

| 组件 | 版本 | 位置 |
|---|---|---|
| Rust | 1.100 | `E:\soft\Rust`，由环境变量 `RUSTUP_HOME`、`CARGO_HOME` 指定 |
| Visual Studio 2022 生成工具 | 17.14：C++ 生成工具和 Windows SDK 10.0.22621 | `E:\soft\VS2022BuildTools`；Windows SDK 的位置微软写死在 C 盘 |
| Node.js | 18.20 | nvm。Vite 6 支持 Node 18，Vite 7 以后要 Node 20.19 以上 |
| pnpm | 12 | 依赖存在 `D:\.pnpm-store` |
| Python 3.12 | 带 Pillow、websocket-client | 只在开发和测试脚本里用 |

- 换机器装编译环境：`powershell -ExecutionPolicy Bypass -File scripts\setup-vs-buildtools.ps1`。先下载离线包再安装，装的位置用 `-DownloadDir`、`-InstallDir` 指定。
- cargo 走国内镜像：`%CARGO_HOME%\config.toml`。直连 crates.io 在本机只有十几 KB/s。
- 数据库在 `%APPDATA%\com.litedo.app\litedo.db`。

## 常用命令

```powershell
pnpm install        # 装前端依赖
pnpm tauri dev      # 开发模式：起开发服务器并打开程序，改界面代码后自动刷新，改 Rust 代码后自动重编译并重启
pnpm typecheck      # 前端类型检查
pnpm tauri build    # 打包安装包，产物在 src-tauri\target\release\bundle
```

在没设置过 Rust 环境变量的终端里，先执行：

```powershell
$env:RUSTUP_HOME = 'E:\soft\Rust\rustup'; $env:CARGO_HOME = 'E:\soft\Rust\cargo'; $env:Path = "E:\soft\Rust\cargo\bin;$env:Path"
```

## 测试

开发模式下可以对正在运行的程序做操作测试：模拟键盘输入、点击、右键，再核对结果。

```powershell
# 1. 带着调试端口启动程序
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9222'; pnpm tauri dev

# 2. 另开一个终端
python -I -X utf8 scripts\ui-test.py scripts\cdp.py ..\.scratch       # 回归测试；只增删固定标题的测试数据，不改别的内容
python -I -X utf8 scripts\cdp.py 9222 eval "document.title"           # 在页面里执行一段脚本
python -I -X utf8 scripts\cdp.py 9222 shot shot.png                   # 让页面自己出图，带透明通道
powershell -ExecutionPolicy Bypass -File scripts\window-probe.ps1 state   # 窗口是否可见、是否置顶、位置和大小
```

| 脚本 | 用途 |
|---|---|
| `setup-vs-buildtools.ps1` | 下载并安装 C++ 生成工具和 Windows SDK |
| `cdp.py` | 通过调试端口操作界面：执行脚本、出图、点击、输入、按键 |
| `ui-test.py` | 回归测试，覆盖待办、右键菜单、清单、子任务、回收站、皮肤、置顶等 |
| `window-probe.ps1` | 查看或改变窗口的真实状态：`state`、`move X Y`、`size -W 宽 -H 高` |
| `capture-window.ps1` | 从屏幕上截取程序窗口；程序被别的窗口挡住时截到的是前面的窗口 |
