# 05 · 去原厂化总清单（Vendor Removal）

> 目标：产物（源码、前端资产、打包结果、运行时网络行为）中**不再出现任何原厂标识、链接、域名、协议、图标、文案、构建痕迹**。
> 新名字用占位：`XDM`（产品名）、`xdm.9tmk.com`（若有官网）、`com.9tmk.xdm`（Tauri identifier，如 `com.example.xxx`）、`xdm`（AppData 目录名，取中性的新名字，不含 tdm / tdmfast 字样）。
> 参考：`analysis-5.0.3/` 与原 exe 是证据，保持原样，**不得进入发布包**。

## A. 网络层：域名 / URL / 接口（0 请求）

| 原值 | 出现位置（证据） | 处理 |
| --- | --- | --- |
| `https://www.tdmfast.com` | `renderer.js:316`（访问官网）、`dialog.js:67,71`（关于）、`dialog.js:118,138`（更新窗兜底 URL） | 删菜单项；重写关于；更新只信自建 JSON 的 `download_url` |
| `https://activate.tdmfast.com`（含 `/`） | `renderer.js:315`、`purchase.js:159`、`activate.html:82,96` | 随授权 / 商店页整页删除 |
| `https://activatetdm.actcb.com` | license / shop 备用域名（strings） | 不实现 |
| `https://get.tdmfast.com/TDM_Fast_<ver>_x64-offline.zip` | `renderer.js:511–531`（`offlineZipUrl` / `showOfflineOffer`） | 整块删除（含“离线免安装版 / TDM Fast.exe”文案） |
| `https://ffmpeg.tdmfast.com/manifest.json`、`https://ffmpeg.actcb.com/manifest.json` | kernel 组件清单镜像（strings） | 不实现；只用 GitHub 官方源 |
| Chrome 商店插件 `…/lkandpndemdmmhgmeindakihiadaggph` | `renderer.js:310,625` | 删菜单项与引导 |
| Edge 商店插件 `…/fbhfbpinjmjhleidkgfjokfkcjgkjjkh` | `renderer.js:311,626` | 删菜单项与引导 |
| `/api/activate.php` `/api/verify.php` `/api/release.php` `/api/packages.php` `/api/pay_methods.php` `/api/create_order.php` `/api/app_create_order.php` `/api/order_status.php` `/api/stats.php` | license.rs / shop.rs / stats.rs（strings） | 全部不实现 |
| 原版更新检查接口（URL 未知） | `check_update` | 改为自建 JSON（04 §3） |

## B. 协议 / 标识 / 系统集成

| 项 | 原值 | 新值 |
| --- | --- | --- |
| 自定义 URL 协议 | `tdmfast://` | 不注册、不处理 |
| Tauri identifier | `com.freedidi.tdmfast` | `com.9tmk.xdm` |
| `productName` / 显示名 | `TDM Fast` | `XDM` |
| AppData 根目录 | `%APPDATA%\tdm` | `%APPDATA%\xdm`（内部文件名 `tasks.json` / `settings.json` / `stats.json` / `bin\` / `logs\ytdlp.log` / `yt-cookies.txt` / `update_skip.txt` 保持中性，不必改名） |
| WebView2 数据目录 | `tdmfast-cookies`（strings） | `com.9tmk.xdm` 对应目录 |
| 开机自启 Run 项名 | 未知 ◐ | `XDM` |
| AppUserModelID / 通知标识 | 原 identifier | `com.9tmk.xdm` |
| 窗口标题（运行时设置） | `TDM Fast · （tdmfast.com）` | `XDM · （xdm.9tmk.com）` 或 `XDM` |
| 托盘 / 图标 / exe 元数据 | 原厂图标、名称、描述 `TDM Fast 多线程下载器` | 新图标与新名称 |
| 代码签名 | 原厂证书 `LINGDU PTY LTD`（文件尾 PKCS#7） | 不沿用；自用可不签名或自签 |
| 编译路径痕迹 | `C:\Users\LINGDU\.cargo\...`（strings + panic Location） | 我们重编自然消失；可选 `--remap-path-prefix` 去掉本机用户名 |
| 日志 / 报错标题 | `运行 TDM Fast 失败` | `运行 XDM 失败` |

## C. 前端文案 / 标题 / 资产（逐处，行号=原文件）

| 位置 | 原值 | 改为 |
| --- | --- | --- |
| `renderer/index.html:5` | `TDM Fast  ·  （tdmfast.com）` | `XDM · （xdm.9tmk.com）` |
| `renderer/index.html:13` | `TDM Fast`（.tb-name） | `XDM` |
| `renderer/index.html:15` | `tdmfast.com`（.tb-site） | `xdm.9tmk.com` 或删除 |
| `renderer/index.html:71` | “…用 TDM Fast 高速下载。请选择你的浏览器：” | 随插件引导弹层一起删 / 重写 |
| `renderer/index.html:34–38` | `licBanner` 激活提示条 | 删 |
| `renderer/index.html:53` | `title="选项：设置、嗅探、浏览器插件"` | `选项：设置` |
| `renderer/dialog.html:4` | `<title>TDM Fast</title>` | `XDM` |
| `renderer/dialog.js:64` | `TDM Fast Download Manager` / `高速多线程下载器` | `XDM` + 副标题（可与原一致） |
| `renderer/dialog.js:67,71` | 官网行 + `www.tdmfast.com` | 删 |
| `renderer/dialog.js:118,138` | `'https://www.tdmfast.com'` 兜底 | 删（无 `download_url` 则不给链接） |
| `renderer/dialog.js:149` | “…自动切换到 TDM 加速节点…” | 删该句：`将从 GitHub 官方源下载最新版 yt-dlp，并做 SHA256 校验。` |
| `renderer/dialog.js:48,173` | `TDM Fast 已激活` / `请先激活 TDM Fast 会员…` | 随授权分支删除 |
| `renderer/progress.html:5` | `TDM Fast  ·  （tdmfast.com）  下载进度` | `XDM · 下载进度` |
| `renderer/progress.js:78` | `` `TDM Fast  ·  （tdmfast.com）  ${pct}% …` `` | `` `XDM  ·  （xdm.9tmk.com）  ${pct}% …` `` |
| `renderer/progress.js:43,77,140` | 注释里的 `IDM` | 顺手改写（非必须） |
| `renderer/quality.html:50` | `正在通过 TDM Fast 解析可用清晰度…` | `正在通过 XDM 解析可用清晰度…` |
| `renderer/quality.js:17–23` | “点 **TDM 浏览器插件**下载一次…” | 删插件句，只留 “设置 → 视频 Cookies 导入 cookies.txt / 选 Firefox” |
| `renderer/quality.js:21,65` | `TDM 浏览器插件` / `TDM Fast「设置 → 视频 Cookies」` | 中性文案 / `XDM「设置 → 视频 Cookies」` |
| `renderer/settings.html:132` | `帮助改进 TDM Fast：发送匿名使用统计…` | `记录匿名使用统计（只统计次数，不含任何个人信息、文件或网址；默认关闭，仅保存在本机）` |
| `renderer/settings.html:198,208` | `推荐用 TDM 浏览器插件下载…` / `用 TDM 浏览器插件下载一次…` | 删插件推荐；改为 Firefox 读取 / 导入 cookies.txt |
| `renderer/settings.html:210` | `%APPDATA%\tdm\yt-cookies.txt` | `%APPDATA%\xdm\yt-cookies.txt` |
| `renderer/settings.html:54` | `IDM 通常用 8–16` | `一般 8–16`（第三方品牌，顺手） |
| `renderer/renderer.js:307–318` | `激活 / 授权…`、`我的激活信息`、`安装浏览器插件 (Chrome/Edge)`、`购买激活码`、`访问官网`、`关于 TDM Fast` | 前五项删；最后一项 → `关于 XDM` |
| `renderer/renderer.js:508–531` | 离线包兜底（`离线免安装版`、`TDM Fast.exe`） | 整块删 |
| `renderer/renderer.js:655` | `请在浏览器安装 TDM 嗅探插件…` | 随插件弹层删 / 改中性 |
| `renderer/renderer.js:672,686` | `localStorage` 键 `tdm_ext_prompt_done_v2` | `ext_prompt_done_v2`（若保留弹层） |
| `renderer/purchase.js:95,185,284,313` | `tdm_pay_methods`、`tdm_pending_order` | 随文件删除 |
| `renderer/activate.html:4,27,35,102,104` | `激活 TDM Fast`、`TDM-XXXX-…` 格式 | 随文件删除 |
| `renderer/purchase.html:4,87`、`paygate.html:4` | `开通 TDM Fast 会员`、`扫码付款 · TDM Fast` | 随文件删除 |
| `i18n/zh-CN.js:5,40,60,83`（zh-TW、en 同） | `app_name: 'TDM Fast'`、`need_activate_msg`、`about_title`、`help_about` | `app_name` / `about_title` / `help_about` → `XDM`；`need_activate_msg` 及任何 `lic_*` / 激活 / 购买类 key 删除 |
| `renderer/logo.png`、`renderer/tray.png` | 原厂品牌图 | 换新图（保持文件名） |
| `index.html`（根） | 原厂“授权模块测试”页 | 不移植 |

## D. 后端行为与字符串

| 项 | 处理 |
| --- | --- |
| User-Agent `Mozilla/5.0 (Windows NT 10.0; Win64; x64) TDMFast/5.0.3` | 换通用 UA（如 Chrome 130 UA）或 `XDM/<version>`；全项目（HTTP 引擎、内核下载、探测请求）统一 |
| 授权 / 支付 / 镜像相关错误串（`NOT_ACTIVATED`、`视频解析为付费功能，请先激活 TDM Fast。`、`请先激活 TDM Fast 会员后再更新解析内核。`、`离线授权已过期…`、`授权已失效`、`请输入激活码`、`不支持的支付方式`、`无法连接购买服务器…`、`购买服务器响应异常`、`离线包清单格式不对：`） | 全部不出现 |
| `运行 TDM Fast 失败` / `TDM Fast 多线程下载器` | `XDM` 版 |
| 日志里带原厂域名的 URL（如有） | 不会产生（无原厂请求） |
| `license.dat`、`tdmfast://`、`%APPDATA%\tdm` | 不存在 / 不注册 / 不使用 |

## E. 保留即可（非原厂）

- 第三方开源：Tauri / wry / WebView2 / tokio / reqwest、yt-dlp、FFmpeg、Deno 及其 GitHub 地址与版权声明。
- 通用技术名词：`IDM` 只在注释或设置提示里出现时顺手清理，不留也可。
- `127.0.0.1:37651` 端口、`.tdmpart` 后缀、`tasks.json` 等中性文件名：与品牌无关，1:1 保留。
- **2026-12-25 增补**：帮助菜单新增「安装浏览器插件 (Chrome / Edge)...」→ 打开自研「安装浏览器插件」说明窗（`dialog` kind=`extension`），指向内置的自研 MV3 扩展（`extension/xdm-chrome/`，释放到 `%APPDATA%\xdm\extension\xdm-chrome`）；不引用原厂商店链接，扩展内也不含任何原厂字样或外部地址（见 `DEVLOG.md` P1.2）。

## F. 发布前自检

1. 在**新工程**源码与打包产物目录检索（不含 `docs/`、`analysis-5.0.3/`、原 exe）：

   ```text
   tdmfast|actcb|freedidi|LINGDU|TDM Fast|TDM 浏览器|TDM 嗅探|TDM 加速|离线免安装|激活|授权|购买|支付|membership|paygate|purchase|license
   ```

   （`license` 若命中开源依赖的 LICENSE 文本属正常，排除第三方目录即可。）
2. 核对注册表：不再有 `tdmfast://` 协议项；Run 项名为 `XDM`。
3. 用抓包 / 代理确认进程运行期间**无任何 `*.tdmfast.com`、`*.actcb.com` 连接**，只有 `github.com` / `objects.githubusercontent.com`（内核下载）与你自建的更新 JSON 地址。
4. 打包内容不含 `analysis-5.0.3/`、原 exe、docs。