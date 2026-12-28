# Echo 网站统计

需要同一版本的 Echo、EchoDaemon 和 EchoBrowserHost。已有旧版管理员后台时，请先在设置中同步并重启后台。首次使用默认关闭。

## 安装

请在同一次 Release 中下载桌面程序和可选的 `Echo-Web-<版本>.zip`。桌面程序提供本机通信宿主。将扩展 ZIP 解压到长期保留的位置，下面第 1 步使用桌面程序目录，第 2、3 步使用扩展解压目录。浏览器加载后不要删除扩展目录。

1. 安装版会为当前 Windows 用户注册宿主。ZIP 版解压后，在包含三个 exe 的目录打开 PowerShell 7，运行 `./echo-web/Register.ps1`。Scoop 安装请在 `$(scoop prefix echo-personal)` 目录执行，确保注册路径指向 `current`。
2. Chrome 打开 `chrome://extensions`，Edge 打开 `edge://extensions`，Ego Lite 打开 `ego://extensions`。启用开发者模式，选择「加载已解压的扩展程序」或「加载未打包的扩展程序」，选中 `echo-web/chromium`。每个要统计的浏览器配置文件都需要加载。
3. Firefox 使用 `about:debugging#/runtime/this-firefox`，选择「临时载入附加组件」，选中 `echo-web/firefox/manifest.json`。当前没有签名，普通正式版重启后需重新加载。源码目录中的 Firefox 脚本由打包步骤从 chromium 复制。
4. 在 Echo 的「设置 → 隐私与数据 → 网站统计」开启「记录前台网站」。打开一个普通网页，约 15 秒后刷新连接状态。若显示未连接，请检查注册路径和后台版本，重新加载扩展。
5. 在「屏幕使用」查看合并排行，点击对应浏览器的应用行查看域名占比。没有已采集网站时隐藏列表。报告页显示使用最久的网站，分享图片不带域名。

移动 ZIP 目录前先执行 `./echo-web/Register.ps1 -Unregister`，移动后重新注册并重新加载扩展。更新前退出浏览器，以免宿主进程占用文件。卸载 ZIP 版请先注销宿主，再移除扩展。注册脚本只改当前用户的 Native Messaging Host 项。

## 记录范围与隐私

Ego Lite 共用 Chrome 的宿主注册项。宿主通过启动进程识别 Ego，连接状态显示 `ego.exe`。Ego 的后台任务空间不代表用户正在查看该页面，统计以实际前台的空间和活动标签为准。

- 扩展使用 tabs 权限读取活动标签的地址，在浏览器内提取 HTTP(S) 主机名。只发送浏览器名称与主机名或空状态，不发送路径、参数、标题、内容或图标。没有本地 HTTP 服务、账号或云同步。
- 扩展跳过隐私窗口、非普通窗口、本地文件、IP 地址和单标签主机。心跳间隔 15 秒，超过 35 秒没有续期就停止计时。锁屏、暂停、离开和应用排除沿用 Echo 的规则。恢复后首个事件或心跳之前的时长可能归为未归类。
- 后台先匹配排除规则，再按内置 Public Suffix List 合并主域名。勾选「区分子域名」会保留完整主机名。切换只影响新记录。输入 example.org 同时排除其所有子域名，国际化域名请填 Punycode。
- 排除只阻止未来的采集。清除单站按保存的域名精确匹配，已合并的子域名无法拆分。历史仍保留浏览器总时长。删除所有 Echo 数据会同时清除网站明细。
- 网站 CSV 按时间段导出未被应用过滤隐藏的已落盘记录，时间为 Unix 秒。常规 JSON / CSV 导出不包含网站表。原始数据库、整库备份和独立网站 CSV 可能包含敏感域名，请谨慎分享。

## 实现与许可

参考 [Patina Web Sync](https://github.com/Ceceliaee/patina/tree/3fdf12b0d137f9720111eae2bf7479f3e2d7bc68/extensions/web-sync) 的焦点与标签页事件处理。扩展保留 MIT 声明，见 chromium/LICENSE。Echo 主程序沿用 GPL-3.0-only。

开发验证可在项目根目录运行 `node --test scripts/test-web.mjs` 和 `cargo test --workspace --locked`。
