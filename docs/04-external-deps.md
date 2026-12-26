# 04 · 保留的外部依赖（不接原服）

原则：**不向任何原厂域名发请求**。唯一保留的外部网络依赖是第三方开源发布源（GitHub）。

## 1. 已删除的原厂域名 / 接口（一律不实现、不请求）

| 域名 / 路径 | 原用途 |
| --- | --- |
| `www.tdmfast.com`、`activate.tdmfast.com`、`get.tdmfast.com`（及其它 `*.tdmfast.com` 子域） | 官网、激活 / 商店接口、离线安装包 |
| `activatetdm.actcb.com`、`ffmpeg.actcb.com`（及 `*.actcb.com`） | 备用激活 / 购买域名、FFmpeg 清单镜像 |
| `ffmpeg.tdmfast.com/manifest.json`、`ffmpeg.actcb.com/manifest.json` | 内核清单镜像 |
| `/api/activate.php`、`/api/verify.php`、`/api/release.php` | 授权 |
| `/api/packages.php`、`/api/pay_methods.php`、`/api/create_order.php`、`/api/app_create_order.php`、`/api/order_status.php` | 商店 |
| `/api/stats.php` | 统计上报 |
| 原版更新检查接口（URL 未在证据中出现） | 更新检查 → 改为自建 JSON |
| Chrome / Edge 商店的原厂浏览器插件链接 | 嗅探插件 → 不再引导安装 |

## 2. 解析内核组件（GitHub 官方源）

| 组件 | 下载地址 | 压缩包内取 | 安装位置 |
| --- | --- | --- | --- |
| yt-dlp | `https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_win.zip` | `yt-dlp.exe` | `%APPDATA%\xdm\bin\yt-dlp.exe` |
| FFmpeg + FFprobe | `https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip` | `ffmpeg.exe`、`ffprobe.exe` | `…\bin\` |
| Deno | `https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip` | `deno.exe` | `…\bin\` |

- 校验：下载后做 SHA-256 校验（yt-dlp 发布页有 `SHA2-256SUMS` 可直接对照；FFmpeg-Builds / Deno 如无校验文件，记录首次安装哈希存入 `kernel.json` ◐）。原版“TDM 加速节点”切换逻辑**不做**。
- `kernel_ready`：`bin\` 下 `yt-dlp.exe`、`ffmpeg.exe` 存在即 true（`ffprobe.exe`、`deno.exe` 可选 ◐）。
- `kernel_install`：缺什么装什么，发 `kernel:progress {pct, message}`。
- `kernel_update`：只更新 yt-dlp，返回新版本号（`yt-dlp --version` 的输出 ◐）。
- `kernel.json`：记录各组件已装版本 / 来源 URL / 校验值 / 安装时间（结构自定 ⬜）。
- 原版“离线包”（`get.tdmfast.com/TDM_Fast_<版本>_x64-offline.zip`）随去原厂化删除，`离线包清单格式不对：` 这条串也删。
- 网络与运行环境（2026-12-25 P1.3 增补）：下载内核与解析/下载视频时，未在设置里显式启用自定义代理则自动跟随 Windows 系统代理（`HKCU\...\Internet Settings` 的 `ProxyEnable` / `ProxyServer`，与浏览器一致）；yt-dlp 子进程启动时把 `bin\` 前置到 `PATH`（让 YouTube 的 JS 挑战找到 `deno.exe`）、传 `--ffmpeg-location <bin>`（合并音视频），输出按字节读取（GBK 回退解码），中文标题不会中断管道。

## 3. 更新检查（⬜ 自建）

`check_update` 返回、以及后端启动自动检查时拉取的 JSON（放在你可控的静态地址，例如 `https://<your-host>/tdm-update.json`，地址做成编译期常量或本地配置文件项）：

```json
{
  "must_update": false,
  "has_update": true,
  "latest": "5.0.4",
  "current": "5.0.3",
  "notes": "更新说明（多行）",
  "download_url": "https://<your-host>/TDMX-5.0.4-x64.exe"
}
```

| 字段 | 用途 |
| --- | --- |
| `must_update` | true → 打开 `win_open_dialog {kind:'update', data:{notes, download_url}}`（只能更新或退出，关窗也退出） |
| `has_update` | true 且 `latest` 不在 `update_skip.txt` → 打开 `{kind:'update-soft', data:{latest, current, notes, download_url}}`（跳过此版本 / 稍后 / 立即下载） |
| `latest` / `current` | 显示用；“跳过此版本”把 `latest` 写入 `update_skip.txt` |
| `notes` / `download_url` | 对话框正文与“前往下载”链接；`download_url` 为空时按钮置灰（前端已无原厂兜底 URL） |

- 检查时机：启动后检查一次 + 每 24 小时（原版“软件每天也会自动检查更新” ◐）。
- 请求失败 / 404 / 超时 → 静默忽略，不弹窗。
- 无遥测、无设备指纹上报。

## 4. 统计（⬜ 默认关闭）

- `settings.usageStats` 默认 **false**；仅当用户勾选时把计数写本地 `%APPDATA%\xdm\stats.json`（口径自定，例如 `{launches, tasks_added, tasks_done, bytes_downloaded}`）。
- **不发起任何网络上报**（原 `/api/stats.php` 不存在）。`stats.json` 格式不影响前端，前端不读它。

## 5. 嗅探服务（⬜ 自定义报文）

原版在 `127.0.0.1:37651` 监听（✅ 字符串证据），报文格式未知；原厂插件也不再使用。保留端点与事件，报文自定，**只要求前端 `sniff:incoming` 载荷兼容**：

```http
POST http://127.0.0.1:37651/sniff
Content-Type: application/json

{
  "items": [
    {
      "url": "https://example.com/video.m3u8",
      "filename": "示例视频",
      "kind": "hls",
      "headers": { "Referer": "https://example.com/" },
      "size": 1048576
    }
  ]
}
```

- `items[]` 字段同 `sniff:incoming`：`url` 必填；`filename` / `kind`（`null` \| `'hls'` \| `'dash'` \| `'ytdlp'`）/ `headers`（object \| null）/ `size`（bytes，可缺）可选。
- 响应：`200 {"ok": true}`；非法 JSON → `400 {"ok": false}`。
- 健康检查：`GET http://127.0.0.1:37651/ping` → `200 {"name": "XDM", "version": "5.0.3"}`。
- 允许跨域（`Access-Control-Allow-Origin: *`、`OPTIONS` 预检）供自研扩展调用。
- 收到后路由：`kind='ytdlp'` → 发 `sniff:ytdlp`（主窗进清晰度选择 / 内核升级引导）；其余 → 发 `sniff:incoming`（单项传单项对象或 `{items:[…]}` 均可，前端兼容两者；ytdlp 项在前端被过滤避免重复弹窗）。`kind` 缺省时后端按 `is_video_url` 自动判定 `ytdlp` / `http`。
- 端口占用：记录 `[sniff] 绑定 127.0.0.1:37651 失败：…（可能已有实例在运行）` 并继续启动（单实例机制会先拦掉重复实例）。
- 发出去的 HTTP 请求一律用通用 User-Agent，不再带 `TDMFast/5.0.3`。
- 发送端（2026-12-25 增补，同日 v1.1.0 视频页修复）：自研 Chrome / Edge 扩展「XDM 下载助手」Manifest V3，源码在 `F:\nx\tdm\extension\xdm-chrome\`，打包时嵌入 exe；主窗「帮助 → 安装浏览器插件 (Chrome / Edge)…」释放到 `%APPDATA%\xdm\extension\xdm-chrome` 并给出加载步骤。扩展只访问 `127.0.0.1:<端口>`（默认 37651，可在弹层设置里改，对应 `XDM_SNIFF_PORT`）。
  - v1.1.0：监听 `main_frame`，命中视频站具体视频页（约 50 站，规则与 `ytdlp.rs` 的 `VIDEO_DOMAINS` 对齐）即置顶一条 `{"url":"<页面URL>","filename":"<清洗后的标题>","kind":"ytdlp","type":"page","headers":null,"size":null}`；视频页标签跳过普通资源嗅探（不收集 UI 音效与 `googlevideo.com` 分片）；普通标签继续嗅探媒体/文件并过滤 206 分片；扩展新增右键「用 XDM 下载本页视频」；`popup:init` / `tab:refresh` 兜底补视频页条目，`tabs.onUpdated` 跟踪 SPA 路由与标题。

## 6. 保留的第三方（非原厂，正常使用）

- Tauri 2 / wry / WebView2、tokio、reqwest 等开源依赖。
- yt-dlp、FFmpeg、Deno（开源），GitHub 下载；关于对话框保留 yt-dlp（Unlicense）与 FFmpeg（GPL）声明文字。