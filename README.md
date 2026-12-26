# XDM · 多线程下载器

XDM 是一款 Windows 桌面下载管理器：Rust / Tauri 2 桌面端 + 自研 Chrome / Edge 扩展（Manifest V3）。
HTTP(S) 多线程分段下载、视频站视频页嗅探（YouTube / B 站 / 抖音 / X / TikTok / Vimeo 等约 50 站）、yt-dlp 清晰度选择与合并下载。
**不接任何原厂服务器**：无授权、无商店、无登录、无遥测；占位域名 `xdm.9tmk.com` 仅用于可选更新检查（连不上自动忽略）。

## 仓库结构

| 路径 | 内容 |
| --- | --- |
| `xdm/` | 桌面端源码：`src-tauri/`（Rust 后端 12 模块 + 36 个 IPC 命令 / 13 个事件）、`ui/`（前端 19 项资产，去授权 / 去商店 / 去原厂化补丁）、`tools/`、`README.md` |
| `extension/xdm-chrome/` | 「XDM 下载助手」Chrome / Edge 扩展源码 v1.1.0（MV3，10 个文件） |
| `extension/xdm-chrome-1.1.0.zip` | 扩展打包（解压后用「加载已解压的扩展程序」安装） |
| `release/xdm.exe` | 绿色单文件桌面端（5.0.3，内置扩展安装引导与前端资产） |
| `release/SHA256SUMS.txt` | 发布物 SHA-256 校验值 |
| `docs/` | 设计文档与开发日志：`01-backend-contract.md` ~ `05-vendor-removal.md`、`DEVLOG.md`、`README.md` |

## 快速开始（任意一台 Windows 10/11 x64）

1. 运行 `release/xdm.exe`（绿色单文件，无需安装；需系统自带 WebView2 Runtime，Win11 自带）。
2. 加载扩展：`chrome://extensions` → 开启「开发者模式」→「加载已解压的扩展程序」→ 选择解压后的 `xdm-chrome-1.1.0.zip` 文件夹（或运行 exe 后点「帮助 → 安装浏览器插件」释放到 `%APPDATA%\xdm\extension\xdm-chrome` 再加载）。
3. 下载：普通链接直接「添加 URL」；打开视频站的具体视频页，点扩展图标会出现红色「视频页」条目，发送后 XDM 弹出「选择视频质量」窗即可下载。

> 解析内核（`%APPDATA%\xdm\bin`：yt-dlp / ffmpeg / ffprobe / deno）不随 exe 打包：普通 HTTP 下载不需要；视频站首次使用自动从 GitHub 官方源安装，或把已有 `bin` 目录拷到新机器的同一位置。

## 发布物

**下载（Releases）**：https://github.com/xiaosesi/xdm/releases/tag/v5.0.3 —— `xdm.exe`、`xdm-chrome-1.1.0.zip`、`SHA256SUMS.txt`。

| 文件 | 大小 | SHA-256 |
| --- | --- | --- |
| `release/xdm.exe` | 13,266,432 字节 | `1e6c8089600b35b351ba0e00441e0da14e9ad183ec06d435ba16d70f2c2e49fc` |
| `extension/xdm-chrome-1.1.0.zip` | 26,766 字节 | 见 `release/SHA256SUMS.txt` |

## 构建

见 [`xdm/README.md`](xdm/README.md)（工具链 rustc/cargo 1.101.0 + MSVC 14.44；依赖走 rsproxy 稀疏镜像命令行参数）。
扩展为纯静态目录，`xdm/src-tauri/src/extension.rs` 在编译期通过 `include_bytes!` 嵌入 exe。

## 数据与网络

- 数据目录 `%APPDATA%\xdm`：`settings.json`、`tasks.json`、`logs/ytdlp.log`、`bin/`（解析内核）、`extension/xdm-chrome/`（释放的扩展）。
- 扩展只访问本机 `http://127.0.0.1:37651`；未启用自定义代理时自动跟随 Windows 系统代理。
- 除下载目标地址、内核安装/更新（GitHub 官方源）与占位更新检查外，不访问其他网络地址。

## 备注

- 仓库为**公开**仓库；发布物未做代码签名，Chrome 扩展未上架应用商店。
- 占位域名 `xdm.9tmk.com` 替换点见 `xdm/README.md`；开发记录见 [`docs/DEVLOG.md`](docs/DEVLOG.md)。