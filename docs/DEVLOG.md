# 开发日志 · XDM（后端复刻）

> 记录每次推进的内容、决策与验证结果；新的写在最上面。

## 2026-12-26 · 发布 GitHub Release `v5.0.3`

- Release：https://github.com/xiaosesi/xdm/releases/tag/v5.0.3 （id 498088708，tag 指向 `main` `5595ea3`，非 draft / 非 prerelease）。
- 附件 3 个（均由 GitHub 确认 `state=uploaded`）：
  - `xdm.exe` — 13,266,432 字节（id 944720630）：`https://github.com/xiaosesi/xdm/releases/download/v5.0.3/xdm.exe`
  - `xdm-chrome-1.1.0.zip` — 26,766 字节（id 944721168）
  - `SHA256SUMS.txt` — 179 字节（id 944721229）
- 验证：从 Release 匿名下载 `xdm.exe`，大小 13,266,432、SHA-256 `1e6c8089600b35b351ba0e00441e0da14e9ad183ec06d435ba16d70f2c2e49fc` 与本地一致；Release 页 HTTP 200；`git ls-remote` 确认 tag `v5.0.3` 存在。

## 2026-12-26 · 推送 GitHub 仓库 `xiaosesi/xdm`（后改为公开）

- 新建仓库 https://github.com/xiaosesi/xdm （`main` 分支，初始提交 `930892e`），同日按用户要求改为**公开**（`PATCH /repos/xiaosesi/xdm {"private":false}`；匿名访问仓库页与 raw README 均 200）。
- 仓库结构：`xdm/`（Rust 后端 + 前端 + 工具）、`extension/xdm-chrome/`（扩展源码 v1.1.0）、`extension/xdm-chrome-1.1.0.zip`、`release/xdm.exe`（13,266,432 字节 / SHA-256 `1e6c8089…49fc`）+ `release/SHA256SUMS.txt`、`docs/`、根 `README.md`、`.gitignore`；共 72 个文件、约 13.6 MB。
- 不入库：`analysis-5.0.3/`（原版静态分析包）、`TDM_Fast_5.0.3_x64-portable.exe`（原版安装包）、`xdm/src-tauri/target/`（构建产物），已写入 `.gitignore`。
- `F:\nx\tdm` 已初始化为 git 仓库并关联 `origin`；推送经系统代理 `127.0.0.1:10808` 完成（直连 GitHub 会被重置）。

## 2026-12-25 · P1.3 修复：视频嗅探不能用（YouTube Shorts 实测：扩展 0 条 → 识别「视频页」→ 解析清晰度 → 下载成功）

**用户反馈**：「视频嗅控好像不能用」（当时 Chrome 打开的是 YouTube Shorts）。复现确认为三处问题叠加，逐一定位并修复：

**定位（无头 Chrome 159 加载导出目录的扩展复现）**
1. 扩展只在 `media/xmlhttprequest/object/other` 上嗅探，且 `tabId < 0` 直接丢弃；YouTube 的播放请求走 MSE/Service Worker + googlevideo 分片，结果列表 `count: 0`；且视频站**页面 URL 本身从不作为 yt-dlp 条目发送**（未监听 `main_frame`，也没有视频页判定）。
2. 放开后，YouTube 页面UI 提示音（`/s/search/audio/open.mp3` 等 4 条）与 `googlevideo.com/videoplayback` 分片会刷满列表，真正的视频页仍没有。
3. 即便有 ytdlp 条目：本机未装解析内核（`%APPDATA%\xdm\bin` 不存在）；XDM 只在显式勾选代理时用代理，而本机外网必须走系统代理 `127.0.0.1:10808`（系统 WinINET 代理，Chrome 在用）；yt-dlp 下载时 `[Errno 22] Invalid argument`——中文 Windows 下 yt-dlp 以 GBK 写管道，Rust 端 `lines()` 遇到非法 UTF-8 提前结束、关掉 stdout 读端，yt-dlp 下一次写进度即报错（日志可见 `Exception ignored while flushing sys.stdout: OSError: [Errno 22]`）。

**扩展 v1.1.0（`F:\nx\tdm\extension\xdm-chrome\`，仍在 exe 内嵌，10 文件）**
- `lib.js`：新增 `isVideoPage`（与 `ytdlp.rs` 的 VIDEO_DOMAINS 对齐，约 50 站；YouTube 仅认 `/watch` `/shorts` `/live` `/embed`、音乐页 `/watch`；B 站 `/video` `/bangumi/play` 等；X `/status/`；抖音/TikTok/Instagram/Vimeo/Twitch/短链等专用规则，首页/频道页不算）、`cleanPageTitle`（去「 - YouTube」等后缀）、`isStreamChunkUrl`（`googlevideo.com` 一律不当资源）、`kindLabel('ytdlp')='视频页'`。
- `background.js`：监听加 `main_frame`；视频站具体视频页置顶一条 `{kind:'ytdlp', type:'page'}` 条目（`storage.session` 每标签页一条），`popup:init` / `tab:refresh` 时 `ensurePageItem` 兜底（扩展后加载、SW 重启也能看到）；监听 `tabs.onUpdated` 的 url/title 处理 SPA 切视频与标题更新；**视频页标签不再做普通资源嗅探**（去掉 UI 音效噪音）；普通标签继续嗅探，过滤 206+无总长 `Content-Range` 的分片；右键菜单新增「用 XDM 下载本页视频」（非视频页角标闪红提示）；`items:send` 对 ytdlp 条目不带浏览器 Cookie/Referer（交给 yt-dlp 自己处理）；沿用 `POST /sniff` 契约不变。
- `popup.*`：新增 `视频页` 红色徽标、空态/开关文案更新，ytdlp 条目标题显示清洗后的页面标题、副标题「整段视频 · 由 XDM 解析清晰度」，发送提示「已发送到 XDM，稍候弹出清晰度选择」。
- 同步把 v1.1.0 写入 `%APPDATA%\xdm\extension\xdm-chrome`（与源码逐文件哈希一致），并重打包 `F:\nx\tdm\extension\xdm-chrome-1.1.0.zip`（26,766 字节）。

**XDM 端（`F:\nx\tdm\xdm\src-tauri\` + `ui\renderer\settings.html`）**
- `settings.rs`：拆出 `explicit_proxy()`；新增 `parse_system_proxy()` + `system_proxy()`（Windows 用已有的 `winreg` 读 `HKCU\...\Internet Settings` 的 `ProxyEnable` / `ProxyServer`，支持 `host:port` 与 `http=..;https=..;socks=..` 分段，非 Windows 读环境变量）；`effective_proxy()` = 自定义代理优先，未启用时**自动跟随系统代理**（引擎 HTTP、内核下载、yt-dlp 探测/下载都因此可用）。`settings.html` 代理说明同步更新。单测新增 `system_proxy_parsing`。
- `ytdlp.rs`：`apply_kernel_runtime()` 给 yt-dlp 子进程把内核 `bin\` 前置进 `PATH`（deno 供 YouTube JS 挑战）、加 `--ffmpeg-location <bin>`（合并音视频）、设 `PYTHONUTF8/PYTHONIOENCODING`；`pump_lines()` 改为按字节 `read_until(b'\n')` + `decode_output_line()`（UTF-8 优先，失败回退 Windows `MultiByteToWideChar(CP_ACP)` 解 GBK），管道读取永不因编码中断；视频任务成功时用最终文件大小回填 `downloaded/total`（原来只统计最后一个流的 1.11MiB）。
- 解析内核已就位：`%APPDATA%\xdm\bin` = `yt-dlp.exe` 2026.12.12、`ffmpeg.exe`/`ffprobe.exe` N-130744-g271954a4f8-20261224、`deno.exe` 2.9.10、`_internal\`、`kernel.json`（均来自 kernel.rs 同款 GitHub 官方源，经系统代理下载）。

**验证（最终构建）**
- `cargo test` 30 passed（新增 `decode_lines`、`system_proxy_parsing`）；release 构建 0 警告；exe 13,266,432 字节 / SHA-256 `1e6c8089600b35b351ba0e00441e0da14e9ad183ec06d435ba16d70f2c2e49fc`（2026-12-25 13:49:21），PID 1864 运行中，37651 `/ping` 正常。
- `lib.js` Node 单测：14 个 `isVideoPage` 正反例（YouTube Shorts/watch/youtu.be、B 站、X、TikTok、抖音、Vimeo 首页等）+ googlevideo 过滤 + 标题清洗全过；三 JS `node --check` 通过。
- 无头 Chrome 159 加载导出目录（扩展 ID `kefkjicdhdgiaigoamfjeckjdfombbpi`）打开用户当时看的 Shorts（`zykrFaDqlOs`）：`popup:init` 仅 1 条 `{kind:"ytdlp", type:"page", filename:"什麼叫打遊戲看到了自己的家啊 #萬萬沒想到 #GTA6 #離譜 #神操作"}`，无 UI 音效/分片噪音；`items:send` 返回 `{ok:true,count:1}`。
- XDM 收到 `sniff:ytdlp` → 「选择视频质量」窗完整加载（标题/上传者/时长 01:14；最高画质、1280p、1080p、854p、640p、426p、256p、仅音频）；点击「下载」→ 任务 #1 done，产出 `C:\Users\Administrator\Downloads\什麼叫打遊戲看到了自己的家啊 #萬萬沒想到 #GTA6 #離譜 #神操作.webm` 10,460,002 字节；修复大小回填后任务 #2 done 且 `downloaded=total=10460002`（文件已存在走「has already been downloaded」秒完成）。最终 exe 复测 `POST /sniff kind=ytdlp` 再次正确弹出清晰度窗。
- 清理：临时测试文件 `xdm-yt-test.webm`、临时目录 `%TEMP%\xdm-ytdlp-probe`、测试弹窗均已清理。
- 注意：用户 Chrome 里已加载的旧版扩展需在 `chrome://extensions` 点「重新加载」（或重开 Chrome）才切到 v1.1.0；之后在 YouTube 等视频页点扩展图标会出现「视频页」条目。
- 已知外部波动：yt-dlp 实测偶发某个音频分片被 YouTube 返回 403（换客户端/重试可过，与内核读取 bug 无关），后续可加自动重试。

## 2026-12-25 · P1.2 浏览器联动：自研 XDM Chrome 扩展（MV3 完整版）+ XDM 安装引导 / sniff:ytdlp 接入

用户拍板「开工，不要最精减版」——按讨论方案做完整版（含下载接管、XDM 内安装入口、sniff:ytdlp 接入）。

**扩展（新目录 `F:\nx\tdm\extension\xdm-chrome\`，10 个文件）**
- `manifest.json`：MV3「XDM 下载助手」1.0.0；权限 contextMenus / downloads / storage / webRequest / cookies / tabs + host_permissions `<all_urls>`；只访问 `127.0.0.1`，无任何外部地址。
- `lib.js`：纯函数（`classify` 资源分类、`filenameFromDisposition`、`filenameFromUrl`、`baseName`、`kindLabel`），浏览器挂 `XDMUtil`，Node 可 `require` 单测。
- `background.js`（service worker）：
  - 右键菜单：「用 XDM 下载此链接 / 此媒体 / 此图片」→ 带 Referer + Cookie + UA 发 `POST /sniff`；XDM 未启动时图标角标闪红「!」并在 tooltip 提示。
  - 资源嗅探：`webRequest.onHeadersReceived` 只观察（media/xmlhttprequest/object/other，含 responseHeaders+extraHeaders），按 Content-Type + 扩展名分类：m3u8→`hls`、mpd→`dash`、视频/音频/压缩包/安装包/文档；跳过 `.ts/.m4s` 等分片与 html/json 噪音；每标签页按 URL 去重、最多 60 条，存 `chrome.storage.session`（关浏览器即清），badge 显示数量；主框架换页 / 关标签页自动清空。写存储用 promise 串行链，避免并发读改写丢条目。
  - 下载接管（可在弹层关闭）：`downloads.onCreated` → 先 `ping` XDM，可达才 `POST /sniff`（文件名 / 大小 / Referer / Cookie / UA），**送达成功后**再 `downloads.cancel` + `erase`；XDM 没运行就不拦，交给浏览器正常下载；`blob:` / `data:` 不接管。
  - 消息协议：`popup:init` / `tab:refresh` / `tab:clear` / `items:send` / `settings:save`（端口 1–65535 校验）。
  - 设置存 `chrome.storage.local`：`port`（默认 37651，对应 XDM_SNIFF_PORT）、`intercept`、`sniff`。
- `popup.html / popup.css / popup.js`：360px 弹层，顶部状态点（XDM 已运行 · v5.0.3 / 未检测到 XDM）、资源列表（类型徽标 / 文件名 / 域名 / 大小 / 发送）、全部发送、清空、刷新、设置页（端口 + 两个开关）；用户数据一律 `textContent` 写入，防 HTML 注入。
- `icons/icon16/32/48/128.png`：由 XDM 图标（256 母版）缩放生成。

**XDM 端配套**
- `src-tauri/src/extension.rs`（新模块）：10 个扩展文件 `include_bytes!` 嵌进 exe（工程相对路径 `../../../extension/xdm-chrome/`）；`ensure_dir()` 打开安装说明时释放/更新到 `%APPDATA%\xdm\extension\xdm-chrome`（只写缺失或内容变化的文件）；单测 `embedded_files_present`（manifest 引用齐全、图标齐全、全扩展只出现 `http://127.0.0.1:`、无 `https://`、无原厂字样）。
- `commands.rs`：`win_open_dialog` 新增 `kind="extension"` → 导出扩展并返回 `{dir}`（不新增命令，仍是 36 个）。
- `dialog.js`：新增 `renderExtension`（3 步安装说明 + 扩展目录 + 复制目录 / 打开扩展目录 / 关闭）。
- `renderer.js`：帮助菜单新增首项「安装浏览器插件 (Chrome / Edge)...」；`onSniff` 过滤 `kind==='ytdlp'` 项避免重复弹窗；新增 `onSniffYtdlp` 处理：内核未就绪 → `newDownload` 预填窗（自带升级引导，升级完按设置走清晰度）；内核就绪且 `askVideoQuality=false` → 直接以 best 选择器入队（受 `showProgressOnStart` 控制进度窗）；否则 `openQuality` 清晰度窗。
- `tauri-shim.js`：新增 `showExtension`、`onSniffYtdlp`。
- `sniff_server.rs`：只有 `kind == "ytdlp"` 才发 `sniff:ytdlp`（hls/dash 仍走 `sniff:incoming` 的「下载文件信息」预填窗，消除多头路由）。

**验证**
- 扩展静态：`node --check` lib/background/popup 全过；manifest JSON 解析通过；`lib.js` Node 单测（分类 / 分片过滤 / disposition / URL 文件名 / 标签）全过。
- Rust：`cargo test` 28 passed（新增 extension 单测）；release 构建 0 警告。
- 真机 XDM（release exe，PID 6516，嗅探默认 37651；原版 TDM 已不在运行）：
  - 帮助菜单截图确认「安装浏览器插件 (Chrome / Edge)...」；点开「安装浏览器插件」弹窗渲染正常（3 步 + 目录 `C:\Users\Administrator\AppData\Roaming\xdm\extension\xdm-chrome` + 三个按钮），10 个文件已释放。
  - curl `POST /sniff`：单条 http → 「下载文件信息」预填（URL、另存为 `xdm-test.bin`、976.6 KB）；hls(m3u8) → 同窗预填；ytdlp(YouTube) → 只弹一个窗（内核未就绪走 `sniff:ytdlp` 的 newDownload 分支，证明 ytdlp 路由生效）。
- 真机 Chrome 159.0.8154.109 无头（CDP，`Extensions.loadUnpacked` 加载**从 `%APPDATA%\xdm\extension\xdm-chrome` 导出的那份**）：
  - SW 识别为「XDM 下载助手」；本地测试页 fetch 的 movie.mp4 / master.m3u8 / archive.zip 全部被嗅探到（3 条，kind/type/mime/size 正确，badge="3"）；`ping` 返回 XDM 5.0.3；`popup:init` 正常。
  - `items:send` 发 m3u8 → XDM 弹出预填窗；设置保存合法端口成功、99999 被拒（「端口需为 1–65535」）。
  - `popup.html` 与设置视图真实渲染并截图（状态「XDM 已运行 · v5.0.3」、空态文案、端口 37651、两个开关）。
  - 下载接管：无头 Chrome 访问带 `Content-Disposition: attachment` 的 archive-test.zip → 浏览器下载被取消并清除（`chrome.downloads.search` 为空），XDM 弹出预填窗（URL `http://127.0.0.1:8799/dl/archive-test.zip`、分类「压缩包」、2.9 KB、文件名 `archive-test.zip`）。
  - 注：Chrome 137+ 官方版已不支持 `--load-extension`（实测被忽略）；自动化验证改用 `--enable-unsafe-extension-debugging` + CDP `Extensions.loadUnpacked`，手动安装仍走 `chrome://extensions` 开发者模式「加载已解压的扩展程序」。
- 去原厂化 grep（扩展全部文件 + 改动过的 3 个前端文件）：无原厂 / 授权 / 购买字样命中。
- 新 exe：13,194,240 字节，SHA-256 `f4923ef7023232954311391bb217b6e1e92e4b1dd19f5034d4dbbe8ceab89c88`（2026-12-25 12:57:13）；现以默认端口 37651 运行中。测试残留（临时 profile / 测试服务器 / 测试弹窗）已清理。

## 2026-12-25 · P1.1 修复：子窗口白屏且关不掉（同步开窗命令在 Windows 上卡死）

**现象**（用户实测反馈「设置里面没东西 打开还关不了」）
- 点「选项」后窗口壳出现但内部纯白、无任何控件；窗口关不掉；随后主窗点击也全部失效。

**定位过程**
- 复现：主窗渲染正常；截取「选项」窗口，内部像素纯白 `#FFFFFF`（不是 settings.html 的 body 背景 `#f4f5f6`）→ 页面根本没加载。
- 加临时调试日志（`%APPDATA%\xdm\dbg.log`）：`open_settings: enter` → `creating new window` 后无下文，`build()` 返回 Ok 那行日志永远没出现 → 卡死在 `WebviewWindowBuilder::build()` 内部；settings 页的 `settings_get` 一次都没被调用。
- 根因：`win_new_download` / `win_open_dialog` / `win_open_progress` / `win_open_quality` / `win_open_settings` 5 个开窗命令写成了同步命令。Tauri 同步命令在主线程执行；Windows 下从主线程调用 `WebviewWindowBuilder::build()`，wry 等 WebView2 controller 完成时卡在 `wait_with_pump` 不返回——窗口壳已建、webview 没起来（白屏），命令不回（取消/关闭无响应、主窗后续操作失效）。

**修复**
- `commands.rs`：5 个 `win_*` 开窗命令全部改成 `async fn`（在异步运行时线程里调 `build()`，Tauri 再派发回主线程完成创建）；其余开窗调用点（`update.rs` 后台任务）本来就在异步上下文。清理了临时日志代码与调试参数。
- 顺带修掉实测发现的第二个问题：HTTP 任务完成后没落 `tasks.json`（`run_http` 的 `Ok(())` 分支补 `save_tasks`）。此前完成的任务重启后会被恢复成「已暂停 0%」。修复后实测 `tasks.json` = `status:"done" / progress:1.0 / downloaded=total=1000000 / filepath` 正确。

**验证（最终构建）**
- 设置窗正常渲染（分组 / 滑块 / 保存 / 取消），点「取消」窗口正常关闭；「添加URL」窗口正常渲染。
- 端到端：主窗「添加URL」→ 粘贴 `https://speed.cloudflare.com/__down?bytes=1000000` → 「开始下载」→ `Downloads\__down` 落盘 1,000,000 字节，主窗列表「完成 100%」，进度窗自动关闭，`tasks.json` 记录 done。
- `cargo test` 27 passed；release 构建 0 警告；新 exe 13,156,352 字节，SHA-256 `11cab05603c3e28b12d8316b4fb5efb284c7462cf11dca4ce16f09eaee148e58`（2026-12-25 01:03 构建）。
- 已重新启动 XDM 供用户测试（`XDM_SNIFF_PORT=37652`，原版 TDM Fast 仍占着 37651）。

## 2026-12-24 · P1 完成：后端 12 模块 + 前端方案 A 补丁 + 编译 / 单测 / 冒烟全过

**产出**
- 后端（`F:\nx\tdm\xdm\src-tauri\src\`）：`main` `commands` `engine` `ytdlp` `kernel` `sniff_server` `windows` `update` `model` `settings` `stats` 11 个源码文件 + `build.rs`，实现 docs/01 的 36 命令 / 13 事件。`Cargo.toml` 新增 `axum = "0.8"`；`capabilities\default.json` 按 Tauri 2 真实权限名调整为 `core:default` + 窗口 minimize/toggle-maximize/close/destroy/is-maximized/set-focus/show/hide/start-dragging/set-title/center/unmaximize + `core:app:allow-version`（原稿里不存在的 `allow-unminimize` 删掉）。
- 图标：`tools\make-icons.ps1`（System.Drawing 画 256 母版：蓝色渐变圆角方块 + 白色下载箭头）→ `icons\icon.ico`（7 个尺寸条目 16/24/32/48/64/128/256）+ 4 个 png；`ui\renderer\logo.png`、`tray.png`。
- 前端（`ui\`）：复制 **19** 项原版资产（比 03 文档多 `i18n\i18n.js`，被 index/settings/progress.html 引用的桥接脚本，已回填 03 文档）；按方案 A 打补丁：
  - `tauri-shim.js`：`add` 去掉 `NOT_ACTIVATED` 分支；删 license*/openActivation/openPurchase/shop*/openPaygate/closePaygate/statsEvent/openOfflineActivation/showLicenseInfo 等授权与商店 API；`resume` 改用 `download_resume`。
  - `renderer.js`：view 菜单删离线激活；help 只留「更新解析内核 (yt-dlp)」「关于 XDM」；删未激活门禁 `requireActivation`、`offlineZipUrl`/`showOfflineOffer`、`licBanner` IIFE、浏览器插件安装引导 `extModal`；`btnOptions` 直接开设置窗；去 IDM 注释。
  - `newdownload.js`：删 `requireActivation` 早退。`dialog.js`：删 license/offline 渲染与 importLicense/copy；关于页改 XDM；更新窗去掉原厂官网兜底（无 `download_url` 时按钮禁用）；`switch` 删 license/offline 分支；保留强制更新窗关闭即退出。
  - `index.html`：标题 `XDM · （xdm.9tmk.com）`，删 `licBanner`/`optModal`/`extModal` 三块 DOM；`progress/quality/settings.html` 与对应 js 文案去原厂 / 去 IDM / 去涡轮；i18n 三语言整体重写（删全部授权/购买 key）。
- 文档：新增 `F:\nx\tdm\xdm\README.md`（结构 / 构建 / 运行 / 运行期文件 / 已删清单 / 已知限制）；`03-frontend-patch-list.md` 资产数 18→19 并补 `i18n.js` 说明。

**过程中的问题与处理**
- crates.io 直连稀疏索引极慢：30 分钟只落了 130 个索引文件、0 个 crate（连接被限速）。改用 rsproxy 稀疏镜像（`--config source.crates-io.replace-with=...` 只走命令行，未写全局 cargo 配置）后约 1 分钟解析完 620 个索引、下载 323 个 crate 并开始编译。`Cargo.lock` 已生成并指向 rsproxy。
- 首轮 `cargo check`：1 error + 7 warning。error 是 engine.rs 末尾多留的占位 `fn _touch(_: Relaxed)` 把枚举 variant 当类型（删）；warning 为未用导入 ×3 与 dummy 赋值 ×4，全部清零。
- 编译前自查修掉 3 个运行时坑：`ytdlp.rs` 里 `json!` 把 `line` move 后又借用（改 `line.as_str()`）；视频任务若 stderr 缺失 `tx` 不 drop 会永不结束（改 `tx.clone()` + `drop(tx)`）；`stats.rs` 首跑目录不存在导致 `save` 静默失败（先 `create_dir_all`）；`settings.rs` 的 `max_rate_kb = max_rate_kb` 改为夹到上限 1,000,000。

**验证**
- `cargo check`：0 error / 0 warning（1.9s）。
- `cargo test`：**27 passed, 0 failed**（model 7、settings 4、engine 5、ytdlp 5、kernel 3、update 1、commands 1、stats 1）。
- `cargo build --release`：2m23s，0 warning。产物 `src-tauri\target\release\xdm.exe`，**13,058,560 字节**，SHA-256 `d5d18463be0a90bd74be4ba954872f498de84f767d4098c77d47651b893a1a3b`，版本资源 ProductName/FileDescription = XDM、FileVersion 5.0.3；前端资产编译期内嵌，单 exe 可跑。
- 真机冒烟：进程启动存活、主窗标题 `XDM · （xdm.9tmk.com）`；第二个实例 2s 内自退（单实例生效）；`%APPDATA%\xdm` 自动创建。
- 发现本机已有原版 `TDM_Fast_5.0.3_x64-portable.exe` 在跑（21:37 启动，占用 127.0.0.1:37651，tiny-http）：XDM 按其设计只往 stderr 打一行「绑定 127.0.0.1:37651 失败…（可能已有实例在运行）」并继续启动，不抢端口。为此新增环境变量 `XDM_SNIFF_PORT`（缺省仍 37651）便于并存/测试：以 37652 实测 `/ping`→200 `{"name":"XDM","version":"5.0.3"}`、`/sniff`→200 `{"ok":true}` 且带四项 CORS 头、空 items→400 `{"ok":false}`、OPTIONS→204、GET /sniff→405、stdout 打印 `[sniff] 本地服务已启动 127.0.0.1:37652`。

**未做 / 留待**
- NSIS 安装包（需 tauri-cli，本机未装）；原生菜单 `menu` 事件未实现（界面菜单栏由前端 HTML 实现）；子窗口尺寸为逆向推断值，未与原版逐像素核对；更新 JSON 指向占位域名 `xdm.9tmk.com`，部署前不会提示更新。

## 2026-12-24 · P1 启动：品牌定名 + 工具链搭建

**用户拍板**
- 新名：`XDM`；域名：`xdm.9tmk.com`（用户说明：**仅占位**，正式域名以后再换 → 后端集中在 `main.rs` 的 `DOMAIN` / `UPDATE_URL` 两个常量；前端另有 3 处显式文案，换域名时一并改，见 README「占位域名替换点」）
- 其余由我定：Tauri 标识符 `com.9tmk.xdm`；数据目录 `%APPDATA%\xdm`；主程序 `xdm.exe`；UA 用 Chrome 通用 UA + `XDM/5.0.3` 后缀
- 开目标模式开工，执行环境由我选

**环境勘察**
- 本机（Windows）：有 Node/git，无 rustc/cargo、无 MSVC；WebView2 Runtime 已装（159.0.4402.78）；磁盘充足（C 110G / F 53G 可用）
- 云主机（Linux VM）：网络快但无 Rust，且工程与交付目录在 `F:\nx`，不走 VM

**本轮计划**
1. 装 Rust 工具链（rustup stable-x86_64-pc-windows-msvc）+ VS Build Tools（VCTools）
2. 建工程 `F:\nx\tdm\xdm\`：Tauri 2 + Rust，8 个模块（main/engine/ytdlp/kernel/sniff_server/windows/stats/settings）+ update + commands
3. 前端按 03 文档方案 A 打补丁（18 项资产 + 新图标）
4. `cargo build` 验证编译，跑单元测试（分段算法/恢复公式/设置校验/选择器）
5. 去原厂化 grep 自检