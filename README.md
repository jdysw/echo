# Echo（个人分支）

基于上游 [Mystic-Stars/echo](https://github.com/Mystic-Stars/echo) 维护的个人定制分支（`personal`）。完整介绍、界面截图与更新日志请见上游仓库。

## 相对上游的增量

- **浏览器网站统计**（仅本分支）：可选本地扩展，支持跨浏览器排行、应用内网站明细、站点排除和独立 CSV 导出。[安装与隐私说明](extensions/echo-web/README.md)

- **多配列键盘热力图**（[PR #25](https://github.com/Mystic-Stars/echo/pull/25)）：支持 104 / 98 / 87 / 75%（84·82·81）/ 65% / 60% 常见 ANSI 配列切换
- **外观自定义**（[PR #26](https://github.com/Mystic-Stars/echo/pull/26)）：支持自定义强调色（HEX / 拾色器）、系统字体检索切换与 4 档文字大小
- **快捷键统计增强**（[PR #28](https://github.com/Mystic-Stars/echo/pull/28)）：支持可选「统计所有组合键」模式、点击直接按键录制与榜单悬停占比提示
- **受保护目录管理员自启**（仅本分支）：可选仅将 `EchoDaemon.exe` 部署至 `%ProgramFiles%\Echo\` 并通过计划任务静默提权自启，主界面保持普通权限，版本变化时提示同步
- **Scoop 原生兼容**（仅本分支）：自动识别 Scoop 安装，自启路径固定指向 `current`，并在 Scoop 环境下禁用内置自动更新

## 安装

如需网站统计，请从同一版 [GitHub Release](https://github.com/jdysw/echo/releases) 单独下载 `Echo-Web-<版本>.zip`，再按[安装说明](extensions/echo-web/README.md)加载对应浏览器扩展。桌面程序包已包含本机通信宿主。

### 通过 Scoop 安装（推荐）

与上游版（`jdysw/echo`）区分，个人定制版包名为 `echo-personal`：

```powershell
scoop bucket add jdysw https://github.com/jdysw/scoop-bucket
scoop install jdysw/echo-personal
```

> 若此前已安装 `jdysw/echo`，请先执行 `scoop uninstall echo`（不带 `--purge` 会保留全部历史数据）再安装 `jdysw/echo-personal`。

### 手动构建

要求 Windows 10 1903+ / Windows 11 与 Rust 1.94+：

```powershell
cargo build --release --workspace
```

产物位于 `target/release/`，包含 `Echo.exe`、`EchoDaemon.exe` 和 `EchoBrowserHost.exe`。手动构建后如需网站统计，用 PowerShell 7 在项目根目录执行下面的命令，再按[扩展说明](extensions/echo-web/README.md)加载扩展。

```powershell
Copy-Item -LiteralPath extensions/echo-web -Destination target/release -Recurse -Force
Copy-Item -LiteralPath target/release/echo-web/chromium/background.js,target/release/echo-web/chromium/LICENSE -Destination target/release/echo-web/firefox
./target/release/echo-web/Register.ps1
```

## 许可

沿用上游 [GPL-3.0](LICENSE) 许可证。
