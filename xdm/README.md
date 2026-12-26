# XDM · 多线程下载器（复刻工程）

以 `F:\nx\tdm\analysis-5.0.3`（Tauri 2 + Rust 逆向分析包）为基线复刻的 Windows 下载管理器。
基准 = **原版「已激活」状态下的行为**；授权与商店整体摘除（前端方案 A），全面去原厂化，不接任何原厂服务器。

| 项 | 值 |
| --- | --- |
| 产品名 | XDM |
| 版本 | 5.0.3 |
| Tauri 标识符 | `com.9tmk.xdm` |
| 占位域名 | `xdm.9tmk.com`（**仅占位**，更新 JSON 地址 = `https://xdm.9tmk.com/update.json`） |
| 技术栈 | Tauri 2.13 + Rust（tokio / reqwest / axum）+ 原版前端（最小补丁） |
| 数据目录 | `%APPDATA%\xdm` |

## 目录结构

```text
F:\nx\tdm\xdm\
├─ src-tauri\                 后端（Rust）
│  ├─ Cargo.toml / Cargo.lock
│  ├─ build.rs
│  ├─ tauri.conf.json         主窗 1010×650、无边框、单实例前端资产内嵌
│  ├─ capabilities\default.json
│  ├─ icons\                  icon.ico / icon.png / 32x32 / 128x128 / 128x128@2x（自绘）
│  └─ src\
│     ├─ main.rs              入口：Inner 状态、托盘、开机自启、setup、36 命令注册
│     ├─ commands.rs          36 个 IPC 命令
│     ├─ engine.rs            HTTP 多线程分段引擎 + 视频任务 + 调度 + tasks.json
│     ├─ ytdlp.rs             yt-dlp 站点判定 / 格式选择器 / 探测 / 子进程运行与进度解析
│     ├─ kernel.rs            解析内核安装与更新（yt-dlp / FFmpeg / FFprobe / Deno，GitHub 官方源 + SHA256 校验）
│     ├─ sniff_server.rs      本地嗅探接收服务 127.0.0.1:37651（POST /sniff、GET /ping、CORS *）
│     ├─ extension.rs         内置 Chrome 扩展（include_bytes! 嵌入 exe，按需释放到数据目录）
│     ├─ windows.rs           子窗口（newdownload / quality / progress / dialog / settings）
│     ├─ update.rs            更新检查（自建 JSON，失败静默，must / soft 两级）
│     ├─ model.rs             状态码、分段算法、任务快照结构
│     ├─ settings.rs          settings.json 18 字段 + 校验
│     └─ stats.rs             stats.json 本地计数（默认关闭，无上报）
├─ ui\                        前端（原版 19 项资产，方案 A 补丁）
│  ├─ renderer\               index / newdownload / quality / progress / settings / dialog
│  │                          + *.js / tauri-shim.js / style.css / logo.png / tray.png（新图标）
│  └─ i18n\                   zh-CN.js / zh-TW.js / en.js / i18n.js
├─ extension\xdm-chrome\      XDM 下载助手（Chrome / Edge，Manifest V3 扩展，10 个文件）
│  ├─ manifest.json / lib.js / background.js
│  ├─ popup.html / popup.css / popup.js
│  └─ icons\icon16/32/48/128.png
└─ tools\
   ├─ make-icons.ps1          图标生成脚本（System.Drawing 画 256 母版）
   ├─ cargo-test.log          单元测试记录（30 passed）
   └─ cargo-build.log         release 构建记录（0 warnings）
```

设计文档（契约 / 数据模型 / 补丁清单 / 外部依赖 / 去原厂化清单 / 开发日志）在 `F:\nx\tdm\docs\`。

## 构建产物与运行

```text
F:\nx\tdm\xdm\src-tauri\target\release\xdm.exe
大小   13,266,432 字节（12.65 MB）
SHA-256 1e6c8089600b35b351ba0e00441e0da14e9ad183ec06d435ba16d70f2c2e49fc
```

> 2026-12-25 P1.3 重新构建：修复视频嗅探——扩展 v1.1.0（视频站视频页识别为「视频页」/ `kind=ytdlp` 条目、视频页跳过普通嗅探与 googlevideo 分片、右键「用 XDM 下载本页视频」、SPA 导航与标题同步）；XDM 端未启用自定义代理时自动跟随 Windows 系统代理、yt-dlp 子进程注入内核 `bin\` 到 PATH + `--ffmpeg-location`、按字节读取 yt-dlp 输出并用 CP_ACP 解 GBK（修掉中文标题下 `[Errno 22]`）、完成后按最终文件大小回填进度。P1.2（内置扩展导出/安装引导/`sniff:ytdlp`）与 P1.1 修复均已含。详见 `docs\DEVLOG.md`。

- 前端资产在编译期内嵌进 exe，**单文件即可运行**（需系统已装 WebView2 Runtime，Win10/11 一般自带）。
- 首次运行自动创建 `%APPDATA%\xdm`；主窗关闭仅隐藏到托盘，托盘菜单「显示主窗口 / 退出 XDM」或设置里退出才真正退出。
- 未制作 NSIS 安装包（需 `tauri-cli` / `@tauri-apps/cli`，本机未装）；当前交付形态是绿色单 exe。

## 重新构建

工具链：rustc/cargo 1.101.0（`%USERPROFILE%\.cargo\bin\cargo.exe`）+ MSVC 14.44（VS 2022 Build Tools）+ Windows SDK 10.0.22621。

```powershell
# 依赖拉取走 rsproxy 稀疏镜像（仅本次命令行生效，不改全局 cargo 配置）
# 直连 crates.io 首次解析稀疏索引极慢 / 易断，实测镜像 1 分钟内解析完并开始编译
$cfg = @('--config','source.crates-io.replace-with="rsproxy-sparse"',
         '--config','source.rsproxy-sparse.registry="sparse+https://rsproxy.cn/index/"')
& "$env:USERPROFILE\.cargo\bin\cargo.exe" check --manifest-path F:\nx\tdm\xdm\src-tauri\Cargo.toml --message-format short @cfg
& "$env:USERPROFILE\.cargo\bin\cargo.exe" test  --manifest-path F:\nx\tdm\xdm\src-tauri\Cargo.toml @cfg
& "$env:USERPROFILE\.cargo\bin\cargo.exe" build --release --manifest-path F:\nx\tdm\xdm\src-tauri\Cargo.toml @cfg
```

`Cargo.lock` 已锁定并指向 rsproxy 源；如需换回官方源，删除 `Cargo.lock` 后用默认源重解析即可。

## 运行时文件（`%APPDATA%\xdm\`）

| 文件 | 说明 |
| --- | --- |
| `settings.json` | 18 个设置字段（camelCase）；`usageStats` 默认 **false** |
| `tasks.json` | 未完成任务快照（重启后恢复，运行中任务回到排队） |
| `stats.json` | 仅本地计数（启动/新增/完成/字节数），`usageStats=false` 时不读写 |
| `update_skip.txt` | 用户选择「跳过此版本」的版本号，每行一个 |
| `yt-cookies.txt` | 视频 Cookies（Netscape 格式，导入时清洗） |
| `logs\ytdlp.log` | yt-dlp 任务输出日志 |
| `bin\` | 解析内核：`yt-dlp.exe` / `ffmpeg.exe` / `ffprobe.exe` / `deno.exe` + `kernel.json` |
| `extension\xdm-chrome\` | 内置 Chrome 扩展释放目录（首次点「安装浏览器插件」时生成/更新；扩展源码在工程 `extension\xdm-chrome\`） |

## 功能与行为要点

- **HTTP(S) 下载**：多线程分段（默认 8，1–64）、Range 探测、`.tdmpart` 断点续传、全局并发上限（默认 3，1–20）、每任务限速、暂停/恢复/删除（可选删文件）、文件名清洗（含 Content-Disposition / MIME 推断后缀）、代理（http/https/socks5/socks4；**未启用自定义代理时自动跟随 Windows 系统代理**，与浏览器一致）、自定义请求头。
- **视频站点下载**：域名表判定 → yt-dlp 探测（`-J`，120s 超时）→ 清晰度选择窗 → yt-dlp 子进程下载（进度/速度/合并/日志解析）→ 结束兜底扫描目录定稿并按最终文件大小回填进度；子进程自动注入内核 `bin\` 到 `PATH`（deno）、`--ffmpeg-location <bin>`（合并音视频），输出按字节读取并支持 GBK（中文 Windows）回退解码，中文标题不再触发 `[Errno 22]`；支持浏览器 Cookies 导入（`yt_cookies_*`）与 Firefox 直读。
- **解析内核**：缺什么装什么；yt-dlp 取 `yt-dlp/yt-dlp` Release 的 `yt-dlp_win.zip` 并用 `SHA2-256SUMS` 校验；FFmpeg/FFprobe 取 `yt-dlp/FFmpeg-Builds` 的 `ffmpeg-master-latest-win64-gpl.zip`；Deno 取 `denoland/deno` Release（可失败，仅 YouTube 部分格式需要）。全部来自 GitHub 官方仓库，无原厂镜像。
- **嗅探接收**：`POST http://127.0.0.1:37651/sniff`，`{"items":[{url,filename?,kind?,headers?,size?}]}`；`GET /ping` 返回 `{"name":"XDM","version":"5.0.3"}`。`kind=ytdlp` 发 `sniff:ytdlp` → 清晰度选择（内核未就绪先走升级引导；关闭「嗅探到视频时弹出清晰度选择」则直接按最高画质入队）；`hls/dash/http` 走 `sniff:incoming` → 单项预填「下载文件信息」窗、多项批量确认。**端口被占用时只记日志不中断启动**；可用环境变量 `XDM_SNIFF_PORT` 临时改口（例如与原版并存时）。
- **浏览器插件（Chrome 扩展 v1.1.0，源码 `F:\nx\tdm\extension\xdm-chrome\`）**：菜单「帮助 → 安装浏览器插件 (Chrome / Edge)...」把内置扩展释放到 `%APPDATA%\xdm\extension\xdm-chrome` 并给出安装步骤（`chrome://extensions` → 开发者模式 → 加载已解压的扩展程序）；同一扩展在 Edge（`edge://extensions`）可原样加载。扩展能力：**识别 YouTube / B 站 / 抖音 / X / TikTok / Vimeo 等约 50 个视频站的具体视频页为「视频页」条目（`kind=ytdlp`，置顶），发送后由 XDM 用解析内核选清晰度下载整段视频**（首页/频道页不误报；视频页内不再嗅探 UI 音效与 googlevideo 分片；SPA 切视频自动更新；弹层打开时兜底补条目）；右键「用 XDM 下载本页视频」/ 链接 / 视频 / 图片；普通网页继续嗅探 m3u8→HLS、mpd→DASH、视频/音频/压缩包/安装包/文档（过滤 206 分片），badge 显示数量，弹层可单个/全部发送；默认接管浏览器自带下载（先送达 XDM 再取消并清除浏览器下载，XDM 未运行则不拦）；弹层设置端口（默认 37651）与两个开关。扩展只访问 `127.0.0.1`，无任何外部请求。更新扩展后需在 `chrome://extensions` 点一次「重新加载」。
- **更新检查**：启动 3s 后一次 + 每 24h 一次，GET `https://xdm.9tmk.com/update.json?t=...`（占位地址，部署前必然失败并静默；schema 见 `docs/04-external-deps.md`）。强制更新→`dialog` 窗（关闭即退出），可选更新→`update-soft`（支持跳过该版本）。
- **托盘 / 单实例 / 开机自启**（HKCU Run 值 `XDM`，默认关）/ 剪贴板 / 外部浏览器打开 / 目录选择器。

## 已删除（相对原版）

- 授权体系：激活/离线激活/授权查询/试用倒计时/`licBanner`/门禁函数 `requireActivation`、相关命令与事件、i18n 里的授权/购买 key。
- 商店与支付：`purchase.html/js`、`paygate.html`、`qrcode.min.js`、`payicons/*`、`activate.html`、根目录测试页。
- 原厂服务器与域名：`tdmfast.com` / `actcb.com` 全部子域、`tdmfast://` 协议、原厂更新检查、原厂 FFmpeg 镜像、原厂插件引导 / 扩展商店弹层（已替换为自研 XDM 扩展 + 本地安装引导）。
- 原厂品牌：名称、图标、UA、数据目录、标识符、文案（去原厂化 grep 自检见 `docs/05-vendor-removal.md`）。

## 占位域名替换点（`xdm.9tmk.com` 正式上线前替换）

| 位置 | 内容 |
| --- | --- |
| `src-tauri\src\main.rs` | `DOMAIN`、`UPDATE_URL`（`https://xdm.9tmk.com/update.json`）两个常量 |
| `ui\renderer\index.html` | `<title>XDM · （xdm.9tmk.com）</title>`、`.tb-site` 文案 |
| `ui\renderer\progress.js` | 进度窗 `document.title` 里的域名 |
| `docs\04-external-deps.md` | 更新 JSON 地址与 schema 说明 |

## 已知限制 / 后续可做

1. **未实现原生菜单的 `menu` 事件**（原版后端会推 `menu` 事件；当前界面菜单栏为前端 HTML 实现，功能等价）。
2. 子窗口尺寸为逆向推断值（newdownload 640×600、quality 900×700、progress 860×640、dialog 520×440、settings 780×660），未与原版逐像素核对。
3. 嗅探服务默认端口 37651 若被其它程序（例如仍在运行的原版 TDM Fast）占用，XDM 不会抢端口，只会在 stderr 打一行日志；用 `XDM_SNIFF_PORT` 换口。
4. 更新 JSON 地址是占位域名，需要后续部署 `update.json` 后才会真正提示更新。
5. 未做安装包（NSIS）与代码签名；未做自动化 GUI 端到端测试（已完成：`cargo check` 零警告、30 个单元测试全过、release 构建零警告、真机冒烟——进程启动、主窗标题正确、单实例生效、数据目录创建、嗅探接口 5 个用例全过、Chrome 159 无头 CDP 加载扩展实测嗅探/发送/设置/弹层/下载接管；P1.3 真机链路：YouTube Shorts 视频页 →「选择视频质量」窗（1280p/1080p/…/仅音频）→ 下载 10,460,002 字节 `.webm` 成功）。
6. Chrome 官方版（137+）已不支持 `--load-extension` 命令行加载未打包扩展（扩展本身没问题）：本机使用请在 `chrome://extensions` 里「加载已解压的扩展程序」手选目录；自动化测试用 CDP `Extensions.loadUnpacked`（需 `--enable-unsafe-extension-debugging`）完成。未上架 Chrome 应用商店。更新内置扩展后，已加载的旧版需在 `chrome://extensions` 点「重新加载」。
7. YouTube 下载经 yt-dlp 走代理时，偶发某个音频分片被返回 `HTTP 403`（节点风控；重新下载/换节点可过，非软件故障）；可在后续版本加自动换客户端重试。部分需要登录的视频仍需在设置里配置「视频 Cookies」。