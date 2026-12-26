# 03 · 前端补丁清单（方案 A：最小补丁真删 + 去原厂化）

> 基线：`F:\nx\tdm\analysis-5.0.3\frontend\`（31 项，SHA-256 已复核）。
> 行号均指 `frontend/` 下原文件行号。**只改下列各处**，其余保持原字节。
> 目标：保留 6 个页面（主窗 index、newdownload、quality、progress、settings、dialog）、12 个 js（去掉 purchase.js、qrcode.min.js）、1 个 css、4 个 i18n 文件，共 **19 项原版资产 + 新图标**（修订：原稿漏计 `i18n/i18n.js` 桥接脚本，被 index/settings/progress.html 引用，必须保留）。

## 1. 整项删除 / 不移植

| 原文件 | 原因 |
| --- | --- |
| `renderer/activate.html` | 激活页（整页授权） |
| `renderer/purchase.html`、`renderer/purchase.js`、`renderer/paygate.html`、`renderer/qrcode.min.js`、`renderer/payicons/*.svg`（5 个） | 商店 / 支付页及其依赖 |
| `index.html`（根目录） | 原厂“授权模块测试”页，正常启动不可达；内含 `license_*` / `download_add` / `check_version` 直调。不移植（`app_version`、`download_add` 仅作为后端兼容命令保留） |
| `renderer/logo.png`、`renderer/tray.png` | 原厂品牌图。不复用，换成自绘/占位新图标（文件名保持 `logo.png` / `tray.png` 以便页面与后端引用不变） |

## 2. `renderer/tauri-shim.js`

| 位置 | 动作 |
| --- | --- |
| L20–26 `add` | 删掉 `NOT_ACTIVATED` 分支，只保留 `alert('添加下载失败：' + e); return null;` |
| L28–31 `resume` | 删掉 `.catch` 里 `NOT_ACTIVATED` 分支 → `resume: (id) => invoke('download_resume', { id }),` |
| L95–100 | 删 `licenseStatus`、`licenseActivate`、`licenseRelease`、`licenseIsActivated`、`openActivation`（保留 L96 `openExternal`） |
| L102–109 | 删 `openPurchase`、`onPurchaseReason`、`shopPackages`、`shopCreateOrder`、`shopOrderStatus`、`openPaygate`、`closePaygate` |
| L110 | 删 `statsEvent`（空函数，原版注释“当前版本不上报购买统计”） |
| L111–112 | 删 `openOfflineActivation`、`showLicenseInfo`（保留 L113 `updateCore`、L114 `showAbout`） |
| L115–117 | 删 `licenseCopy`、`licenseActivateOffline`、`chooseLicenseFile`（保留 L118 `takePrefill`） |
| L119 | 删 `onLicenseChanged` |
| L135–140 | 删整个 `requireActivation` |
| L151–153 | 删 `if (cur.label === 'main') { on('need-activate', …) }` 整块 |

保留不动：`appVersion`（Tauri API）、`qualityClose`、`onQualityLoad`、`settingsClose`、`closeSelf`、`whoami`、`onTask*`、`onSniff`、`onPrefill`、`onProgressInit`、`onMenu`、`onSettingsLoad/Changed`、`onKernelProgress`。

## 3. `renderer/renderer.js`

| 位置 | 动作 |
| --- | --- |
| L306–308 | `help` 菜单删 `激活 / 授权…`、`我的激活信息`（以及紧邻分隔符） |
| L310–311 | 删 `安装浏览器插件 (Chrome)` / `(Edge)` 两项（原厂商店链接） |
| L315–316 | 删 `购买激活码`（activate.tdmfast.com）、`访问官网`（www.tdmfast.com） |
| L318 | `关于 TDM Fast` → `关于 XDM` |
| L339–344 | 菜单点击处理里删掉「点帮助先查 `licenseIsActivated`，未激活弹激活窗」整段 |
| L467–476 `gateVideo` | 删 L469 `if (!(await window.api.requireActivation())) return;`，其余保留（内核门槛、`_pendingKind==='hls'||'dash'`） |
| L502 | 删 `showOfflineOffer();`（内核升级失败回调里） |
| L508–531 | 删 `offlineZipUrl()` 与 `showOfflineOffer()` 两块（含 `get.tdmfast.com` 离线包链接与“TDM Fast.exe / 离线免安装版”文案、注释） |
| L592–611 | 删整个「激活状态提示条」IIFE（`licBanner` / `licActivateBtn` / `btnOptions` 变暗 / `licenseStatus().then(apply)`） |
| L623–700 | 插件安装引导 IIFE：① 删 `CHROME_URL` / `EDGE_URL`（L625–626）与 `extChrome`/`extEdge` 绑定（L663–667）；② 删 `maybePromptExt`（L683–699，依赖 `licenseStatus`）与两处调用（L698–699）；③ `optModal`/`extModal` 的处置见下条 |
| L629–661（选项弹层） | 二选一。**默认（简洁）**：删 `optModal`、`extModal` 两套弹层与 `optSniff`/`optExt`/`extChrome`/`extEdge` 绑定，`#btnOptions` 直接 `window.api.openSettings()`。**备选（改动更小）**：保留 `optModal`，删 `optExt` 按钮及其绑定，`optSniff` 的 alert 文案改为中性（不含“TDM 嗅探插件”）；`extModal` 整块删 |
| L655 | `请在浏览器安装 TDM 嗅探插件…` → 按上条随弹层删除或改写 |
| L672 / L686 | localStorage 键 `tdm_ext_prompt_done_v2` → `ext_prompt_done_v2`（若保留弹层） |
| L546、L82 等注释 | 删 “IDM 式 / IDM” 字样（顺手清理，非必须） |

保留：右键菜单、批量栏、菜单栏其余项（`添加新下载...`、`全部开始/暂停`、`退出`、`打开下载文件夹`、`从剪贴板添加URL`、`恢复/暂停/删除选中`、`清空所有任务`、`选项/设置...`、`刷新`、`打开进度窗口`、`更新解析内核 (yt-dlp)`、`关于 XDM`）、快捷键、内核升级弹窗、`showKernel`/`isVideoUrl` 等。

## 4. `renderer/newdownload.js`

| 位置 | 动作 |
| --- | --- |
| L113 | 删 `if (!(await window.api.requireActivation())) return;`（`gateVideo` 其余保留） |

## 5. `renderer/dialog.js`

| 位置 | 动作 |
| --- | --- |
| L33–60 `renderLicense` | 整块删 |
| L75–105 `renderOffline` + `importLicense` | 整块删 |
| L44、L173 | 引用了 `openActivation` / `NOT_ACTIVATED` 的分支随上删除或改写：L173 改为 `msg('更新失败：' + s + '\n若正在下载视频，请先暂停后再试；也可在「设置」里配置代理后重试。', false)` |
| L63–73 `renderAbout` | 标题 `TDM Fast Download Manager` → `XDM`；删“官网”一行（L67）与 L71 `$('site').onclick`；保留版本行与第三方声明（yt-dlp / FFmpeg 开源声明，不属原厂） |
| L108–143 更新对话框 | 删 `d.download_url || 'https://www.tdmfast.com'` 回落（两处）：没有 `download_url` 时不打开外链（按钮禁用或只关闭） |
| L149 `renderCore` | 文案改为：`将从 GitHub 官方源下载最新版 yt-dlp，并做 SHA256 校验。`（删“连不上 GitHub 时自动切换到 TDM 加速节点”） |
| L181–192 `switch` | 删 `case 'license'`、`case 'offline'`（`default: close()` 处理未知 kind） |

保留：`renderAbout`、`renderUpdate`、`renderUpdateSoft`、`renderCore`、`runCore`、`takePrefill`。

## 6. `renderer/progress.js` / `progress.html`

| 位置 | 动作 |
| --- | --- |
| progress.js L78 | `document.title` → `` `XDM  ·  （xdm.9tmk.com）  ${pct.toFixed(0)}% ${snap.filename || '下载进度'}` ``（没有新域名就写 `XDM · ${pct}% …`） |
| progress.html L5 `<title>` | `TDM Fast · （tdmfast.com） 下载进度` → `XDM · 下载进度` |
| progress.js L43/77/140 注释 | 清理 “IDM” 字样（顺手） |

## 7. `renderer/quality.js` / `quality.html`

| 位置 | 动作 |
| --- | --- |
| quality.js L17–23 `YT_LOGIN_HELP` | 删掉“点 TDM 浏览器插件下载一次…（也可在设置 → 视频 Cookies 里导入 cookies.txt）”中的插件句，改为：`2. 在 Chrome / Edge 登录后打开视频页面的「设置 → 视频 Cookies」导入 cookies.txt（或选择 Firefox 直接读取）。` |
| quality.js L65 | `打开 TDM Fast「设置 → 视频 Cookies」` → `打开 XDM「设置 → 视频 Cookies」` |
| quality.html L50 | `正在通过 TDM Fast 解析可用清晰度，请稍候…` → `正在通过 XDM 解析可用清晰度，请稍候…` |

## 8. `renderer/settings.html` / `settings.js`

| 位置 | 动作 |
| --- | --- |
| settings.html L132 | `帮助改进 TDM Fast：发送匿名使用统计（只统计次数…）` → `记录匿名使用统计（只统计次数，不含任何个人信息、文件或网址；默认关闭，仅保存在本机）` |
| settings.html L198 | 删“推荐用 TDM 浏览器插件下载…；这里选 Firefox 才能稳定读取”这段中的插件推荐，改为只说明 Firefox / 导入 cookies.txt 的可行方式 |
| settings.html L208 | 删“用 TDM 浏览器插件下载一次，软件会自动记住”，改为“从浏览器导出 cookies.txt 后在本页导入” |
| settings.html L210 | `%APPDATA%\tdm\yt-cookies.txt` → `%APPDATA%\xdm\yt-cookies.txt` |
| settings.html L54 | `IDM 通常用 8–16` → `一般 8–16`（去第三方品牌，非必须） |
| settings.js | 无需改（`usageStats` 默认关闭由后端默认值 `false` 提供；页面 `s.usageStats !== false` 会把 false 显示为未勾选） |

## 9. `renderer/index.html`（主窗）

| 位置 | 动作 |
| --- | --- |
| L5 `<title>` | `TDM Fast · （tdmfast.com）` → `XDM · （xdm.9tmk.com）` |
| L13 `.tb-name` | `TDM Fast` → `XDM` |
| L15 `.tb-site` | `tdmfast.com` → `xdm.9tmk.com`（没有就删该 span） |
| L34–38 `licBanner` 块 | 整块删 |
| L53 `#btnOptions` 的 `title` | 改为 `选项：设置` |
| L71 `extModal` 文案 | 随 §3 弹层删除；若保留弹层则整段重写（去掉 TDM Fast / 浏览器商店下载按钮） |
| L41 注释 `IDM-style` | 顺手清理 |

## 10. 其他 HTML / i18n

| 文件 | 动作 |
| --- | --- |
| `dialog.html` L4 | `<title>TDM Fast</title>` → `XDM` |
| `i18n/zh-CN.js`、`zh-TW.js`、`en.js` | `app_name`、`about_title`、`help_about` 改 `XDM`；删 `need_activate_msg`（L40）及任何含“激活/购买/授权/license”的 key；`lic_*` 类 key 同删（若被引用的 DOM 已删） |
| `newdownload.html`、`quality.html`、`settings.html` | `<title>` 已是中性文案，不动 |
| `i18n/i18n.js` | 桥接脚本（按语言加载 zh-CN/zh-TW/en 并暴露 `t()`），**整文件保留不改**；原稿漏计，实施时补入 |

## 11. 后端侧相关（不在前端文件里，列此备查）

- Tauri `tauri.conf`：`productName`、`identifier`（原 `com.freedidi.tdmfast`）、窗口标题、图标 → 全部换新。
- 自定义协议 `tdmfast://` 不注册；原厂 `%APPDATA%\tdm` → `xdm`；WebView 数据目录 `tdmfast-cookies` → `com.9tmk.xdm`。
- HTTP 客户端 UA 不再用 `TDMFast/5.0.3`。
- 不再请求的域名：`tdmfast.com` 全部子域、`actcb.com` 全部子域（详见 04、05）。

## 12. 改完自检（grep 应全部 0 命中）

在改完的前端目录里检索：

```text
tdmfast|actcb|freedidi|chrome\.google|microsoftedge|get\.tdmfast|加速节点|离线免安装
license|requireActivation|openActivation|onLicenseChanged|shop_|openPurchase|paygate|NOT_ACTIVATED
TDM Fast|TDM 浏览器插件|TDM 嗅探
```

（`licBanner` 之类 DOM 已删，理论上应无残留；`i18n` 里提示类 key 可留可删，只要不渲染出来。）