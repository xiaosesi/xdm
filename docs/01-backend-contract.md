# 01 · 后端契约（36 命令 / 13 事件）

> 证据等级：✅ 直接证据（前端代码 / 反汇编 / 分析包 README）　◐ 推断（由调用方用法约束）　⬜ 自定义（不接原服）
> 基准：`analysis-5.0.3/ipc.csv`（68 行 = 52 命令 + 16 事件）减去授权 9 + 商店 3 + 窗口 4 命令、3 事件。

## 0. 全局约定

- invoke 载荷键名是 **camelCase**（`deleteFile`、`taskId`、`packageId` …），与 `ipc.csv` 的 `ArgumentKeys` 列一致；命令名 / 事件名是 snake_case / 冒号分隔，逐字照抄。
- 失败通过 Promise reject 一个**字符串**（前端用 `String(e)` 处理）。
- 任务 `id` 为**数字**（`window.api.openProgress` 会 `Number(taskId)`；`tasks.set(s.id, s)` 不转换，所以 `download_list` / `task:update` 里的 `id` 必须是 number 而不是字符串）。
- 返回 void 的命令成功时给 `null` 即可。
- Tauri 命令参数以 Rust 的 snake_case 定义，Tauri 自动对齐前端 camelCase；下表写前端实际发的键。

## 1. 保留命令（36）

### 1.1 应用 / 杂项（8）

| 命令 | 前端入口 | invoke 载荷 | 返回 | 行为与依据 |
| --- | --- | --- | --- | --- |
| `app_quit` | `api.quit()` | — | 无 | 退出整个应用（所有窗口 + 托盘）。✅ |
| `app_version` | 仅根页直接 invoke（根页不移植） | — | `"5.0.3"`（字符串） | 兼容保留。主界面版本走 Tauri 内置 `T.app.getVersion()`（读 `tauri.conf` 的 version），不走本命令。✅ |
| `check_update` | 根页直接 invoke；后端启动自动检查也可复用 | — | `{ must_update?: bool, has_update: bool, latest: string, current: string, notes?: string, download_url?: string }` | ⬜ 改为拉自建 JSON（schema 见 04）。字段名来自 strings：`must_update / has_update / latest / current`；`notes / download_url` 来自 `dialog.js` renderUpdate / renderUpdateSoft。 |
| `update_skip` | `api.updateSkip(version)` | `{version}` | 无 | 写 `%APPDATA%\xdm\update_skip.txt`（内容为该版本号）；之后不再提示该版本。✅ |
| `open_url` | `api.openExternal(url)` | `{url}` | 忽略（bool ◐） | 系统默认浏览器打开。✅ |
| `open_path` | `api.openFolder(path)` / `api.openFile(path)` | `{path}` | 忽略（bool ◐） | 目录 → 资源管理器；文件 → 默认关联程序。`openFolder` 与 `openFile` 共用同一个命令。✅ |
| `clipboard_read` | `api.clipboardRead()` | — | `string`（shim 捕获异常返回 `''`） | 读文本剪贴板。✅ |
| `clipboard_write` | `api.clipboardWrite(text)` | `{text}` | `bool`（shim 捕获异常返回 `false`） | 写文本剪贴板。✅ |

### 1.2 文件 / 目录（3）

| 命令 | 前端入口 | invoke 载荷 | 返回 | 行为与依据 |
| --- | --- | --- | --- | --- |
| `choose_dir` | `api.chooseDir()`、`api.settingsChooseDir()` | — | 路径字符串 或 `null`（取消） | 原生目录选择框。✅ |
| `choose_save_as` | `api.chooseSaveAs(name)` | `{name}` | 完整路径 或 `null` | “另存为”对话框，初始文件名取 `name`（当前保存名）。✅ |
| `default_download_dir` | `api.defaultDir()` | — | 路径字符串 | 返回 `settings.defaultDir`；为空时回落到系统“下载”目录。◐ |

### 1.3 任务（7）

| 命令 | 前端入口 | invoke 载荷 | 返回 | 行为与依据 |
| --- | --- | --- | --- | --- |
| `tasks_add` | `api.add(opts)` | `{opts}` | `number`：任务 id | `opts` 见 1.3.1。原版未激活返回含 `NOT_ACTIVATED` 的错误，**已删除**。✅ |
| `download_add` | 仅根页直接 invoke（根页不移植） | `{url, dir, filename, connections}` | 同 `tasks_add` | 兼容保留：等价于最小参数的 `tasks_add`。✅ |
| `download_list` | `api.list()` | — | `Snapshot[]`（字段见 02 文档） | 合并 HTTP 表与视频表全部任务快照（含从 `tasks.json` 恢复的任务）。顺序 ◐（按 id）。✅ |
| `download_pause` | `api.pause(id)` | `{id}` | 无 | 暂停任务；HTTP 任务暂停时落 `.tdmpart`（见 02）。◐ |
| `download_resume` | `api.resume(id)` | `{id}` | 无 | 恢复任务。原版未激活抛 `NOT_ACTIVATED`（已删）。任务不存在时 reject。◐ |
| `download_remove` | `api.remove(id, del)` | `{id, deleteFile}` | 无 | 移除任务；`deleteFile=true` 同时删已下载文件；广播 `task:remove {id}`。✅ |
| `tasks_remove_all` | `api.removeAll(del)` | `{deleteFile}` | 无 | 清空全部任务；`deleteFile` 同上；每个被删任务发 `task:remove`（前端同时清空本地 Map）。✅ |

#### 1.3.1 `tasks_add` 的 `opts`

| 键 | 类型 | 说明 | 证据 |
| --- | --- | --- | --- |
| `url` | string | 必填；空串 reject | ✅ newdownload.js / renderer.js |
| `dir` | string | 保存目录 | ✅ |
| `filename` | string \| null | 为空由后端推断（`Content-Disposition` 的 `filename*=` / `filename=`、URL 末段、MIME 后缀） | ✅ README `0x1C8FE6` |
| `kind` | `'http'` \| `'hls'` \| `'dash'` \| `'ytdlp'` \| null | null 视为 `http` | ✅ |
| `headers` | object \| null | 自定义请求头（嗅探 / 画质窗带入） | ✅ |
| `connections` | number | 每任务分段数，1–64，缺省 8 | ✅ |
| `maxRate` | number | 字节/秒（界面输入 KB × 1024），0 = 不限 | ✅ |
| `startPaused` | bool（可缺省） | “稍后下载” → 入队即不启动 | ✅ newdownload.js `#later` |
| `formatSelector` | string（可缺省） | yt-dlp 格式选择器（`ytdlp_build_selector` 返回值） | ✅ quality.js |
| `title` | string（可缺省） | 视频标题 | ✅ quality.js |
| `openProgress` | bool（可缺省） | 新建窗口 `collectOpts` 附带；后端可不依赖它（是否开进度窗由 `settings.showProgressOnStart` 决定，实际开窗是前端调用） | ◐ |

### 1.4 视频 / 解析内核 / Cookies（10）

| 命令 | 前端入口 | invoke 载荷 | 返回 | 行为与依据 |
| --- | --- | --- | --- | --- |
| `is_ytdlp` | `api.ytdlpIsVideo(url)` | `{url}` | `bool` | 是否视频站链接。原版是站点域名表（strings 中可见 `youtube.com` `youtu.be` `youtube-nocookie.com` 等，界面文案称 1800+ 站点）；实现建议：先按 yt-dlp 支持的通用规则 + 已知域名表判定 ◐ |
| `ytdlp_probe` | `api.ytdlpProbe(url, headers)` | `{url, headers}` | `info` 对象（1.4.1） | 成功返回 info；失败 reject 错误字符串，前端按 4 类正则分派文案（见 1.4.2）。✅ |
| `ytdlp_build_selector` | `api.ytdlpBuildSelector(choice)` | `{choice}` | selector 字符串 | `'best'` → `bestvideo+bestaudio/bestvideo.mp4`（strings 字面量）；`'<h>p'` → `bestvideo[height<=h]+bestaudio/best[height<=h]` 类 ◐；`'audio'` → `bestaudio/best` ◐ |
| `kernel_ready` | `api.kernelReady()` | — | `bool` | `bin` 目录内 yt-dlp / ffmpeg（可选 ffprobe、deno）是否齐全。◐ |
| `kernel_install` | `api.kernelInstall()` | — | 无 | 下载安装全部组件；过程中发 `kernel:progress`；完成后 resolve。失败 reject（前端显示“升级失败：…请检查网络/代理后重试”）。✅ |
| `kernel_update` | `api.kernelUpdate()` | — | 字符串（新版本号，可为空） | 仅更新 yt-dlp：GitHub 官方源下载 + SHA256 校验（原版失败会切 TDM 加速节点，**已去掉**）；发 `kernel:progress`。✅ dialog.js `runCore` |
| `yt_cookies_status` | `api.ytCookiesStatus()` | — | `{saved: bool, updatedAt: number}` | `updatedAt` 为毫秒时间戳。✅ settings.js `fmtTime(ms)` |
| `yt_cookies_import` | `api.ytCookiesImport()` | — | `number`（导入条数）或 `null`（取消） | 选文件或从浏览器导入；写 `%APPDATA%\xdm\yt-cookies.txt`；异常 reject 字符串（前端 alert）。✅ |
| `yt_cookies_import_text` | `api.ytCookiesImportText(text)` | `{text}` | `number` ◐ | 粘贴 Netscape cookies 文本导入。✅ shim |
| `yt_cookies_clear` | `api.ytCookiesClear()` | — | 无 | 删除 `yt-cookies.txt`。✅ |

#### 1.4.1 `ytdlp_probe` 的 `info`

`quality.js` 读取：`title`、`uploader`、`duration`（秒）、`thumbnail`、`formats[]`；`formats[]` 每项：`height`、`ext`、`vcodec`、`acodec`、`fps`、`tbr`（kbps）、`filesize`、`filesize_approx`、`hasVideo`、`hasAudio`。
strings 证据里后端生成的格式字段集合：`resolution`、`vcodec`、`acodec`、`format_id`、`fps`、`filesize`、`tbr`、`note`、`format_note`、`hasVideo`、`hasAudio`（另有 yt-dlp 原始 `height`、`ext`、`filesize_approx`）。另有顶层 `webpage_url`、`isLive` / `is_live`（字符串证据）。
也就是说：后端跑 `yt-dlp -J` 后把原始 JSON 映射/裁剪为上述字段再给前端。

#### 1.4.2 `ytdlp_probe` / 视频下载的错误文案（前端正则依赖）

| quality.js 匹配的正则 | 命中后展示 |
| --- | --- |
| `/not a bot|Sign in to confirm|or --cookies for the authentication|YouTube 拦截了当前网络/i` | YouTube 登录指引（`YT_LOGIN_HELP`） |
| `/page needs to be reloaded|playability status: UNPLAYABLE|解析内核版本太旧/i` | “YouTube 拒绝了这次解析…更新解析内核” |
| URL 含 `youtube.com|youtu.be` 且 `/cookies|Sign in|login/i` | 同上登录指引 |
| `/Fresh cookies|cookies.*needed|请先登录|login required|Sign in/i` | 抖音/需 cookies 的指引 |
| 其它 | `解析失败：` + 原文 |

后端保留的提示串（strings 证据）：`解析输出失败：`、`需要先升级解析内核（yt-dlp / ffmpeg）`、`写盘失败：`、`打开文件失败：`、`正在下载 `、`离线包清单格式不对：`（离线包逻辑已随去原厂化删除）。

### 1.5 设置（2）

| 命令 | 前端入口 | invoke 载荷 | 返回 | 行为与依据 |
| --- | --- | --- | --- | --- |
| `settings_get` | `api.getSettings()` | — | settings 对象（18 个字段，全给默认值） | 字段与默认值见 02 文档 §4。✅ |
| `settings_save` | `api.saveSettings(s)` | `{settings}` | 无 | 落盘 `settings.json`，并广播 `settings:changed`。✅ |

### 1.6 窗口（6）

| 命令 | 前端入口 | invoke 载荷 | 返回 | 行为与依据 |
| --- | --- | --- | --- | --- |
| `win_new_download` | `api.newDownload(prefill)` | `{prefill}` | 无 | 打开“下载文件信息”窗口（label 建议 `newdownload`）；窗内 `win_take_prefill` 取 `prefill`，已开窗时发 `prefill` 事件。✅ |
| `win_open_dialog` | `api.showAbout()` → `{kind:'about'}`；`api.updateCore()` → `{kind:'core'}`；更新提示 → `{kind:'update'}` / `{kind:'update-soft'}`（`license`、`offline` 已删） | `{kind}` | 无 | 打开通用对话框窗口，prefill = `{kind, data}`（见 §5）。✅ |
| `win_open_progress` | `api.openProgress(taskId)` | `{taskId}` | 无 | 打开进度窗口，prefill = `{taskId, snap}`。✅ |
| `win_open_quality` | `api.openQuality(prefill)` | `{prefill}` | 无 | 打开画质选择窗口，prefill = `{url, title?, headers?}`。✅ |
| `win_open_settings` | `api.openSettings()` | — | 无 | 打开设置窗口（单例）。✅ |
| `win_take_prefill` | `api.takePrefill()`；shim 在 onQualityLoad / onPrefill / onProgressInit 里也会调一次 | — | 该窗口待取载荷 或 `null` | 一次性取走并清空。✅ |

## 2. 删除的命令（16）

| 类别 | 命令 | 原调用位置（删除 / 改动见 03 文档） |
| --- | --- | --- |
| 授权（8） | `license_activate` `license_activate_offline` `license_copy` `license_info` `license_is_activated` `license_release` `license_verify` `license_machine_code` | `tauri-shim.js` 95–119、134–140；`renderer.js` 342、469、608、640、698；`activate.html`；`dialog.js` 34–105；`purchase.js` 292；根页 |
| 文件（1） | `choose_license_file` | `tauri-shim.js` 117、`dialog.js` 95 |
| 商店（3） | `shop_packages` `shop_create_order` `shop_order_status` | `tauri-shim.js` 104–107、`purchase.js` |
| 窗口（4） | `win_open_activation` `win_open_purchase` `win_open_paygate` `win_close_paygate` | `tauri-shim.js` 100、102、108–109、152；`renderer.js` 307、343、643、606；`purchase.js` 194、268、285、306、325 |

删除后前端不再有任何调用方；后端若收到这些命令名，统一 reject `"unknown command"` 即可（不需要实现）。

## 3. 保留事件（13）

| 事件 | 载荷 | 说明 / 依据 |
| --- | --- | --- |
| `task:update` | Snapshot（见 02） | 任务状态 / 进度刷新。主窗口 `tasks.set(s.id, s)` 按 id 替换；进度窗口按 id 过滤。发射频率 ◐（见 02 §6） |
| `task:info` | `{ id: number, info: { chosen?: {resolution?, bandwidth?}, variants: any[], warning?: string } }` | 视频格式 / 清晰度结果。只据 `renderer.js` 563–571 用法（`info.chosen.resolution||info.chosen.bandwidth`、`info.variants.length`、`info.warning`）◐ |
| `task:log` | `{ id?: number, line: string }` | yt-dlp 输出行；前端 `console.log(p.line)`。✅ |
| `task:remove` | `{ id: number }` | 任务被移除；主窗口据此删行（不要前端本地直接删，避免竞态）。✅ |
| `kernel:progress` | `{ pct?: number, message?: string }` | 组件安装 / 更新进度（`pct` 0–100）。✅ |
| `settings:load` | settings 对象 | 设置窗加载回填（`settings.js` `onSettingsLoad`）。✅ |
| `settings:changed` | settings 对象 | 设置已保存广播。✅ |
| `quality:load` | `{ url: string, title?: string, headers?: object }` | 画质窗数据（同时也可能经 `win_take_prefill` 拿到；两处都兼容）。✅ |
| `prefill` | 各窗口自己的 prefill（见 §5） | 窗口已打开时推送。✅ |
| `progress:init` | `{ taskId: number, snap?: Snapshot }` | 进度窗初始化。✅ |
| `sniff:incoming` | `{ items: [{ url, filename?, kind?, headers?, size? }] }`；单项时也接受直接传单项对象（前端 `data.items \|\| [data]`） | 嗅探结果送主窗：单项 → `win_new_download` 预填；多项 → 批量确认（confirm 后逐个 `tasks_add`，connections 8、maxRate 0）。✅ |
| `sniff:ytdlp` | ⬜ 自定义：`{ url: string, title?: string }`（与 `sniff:incoming` 单项同形即可） | 原版仅根页 `index.html:271` 监听，语义未确认；保留事件名与 `sniff:incoming` 同构。 |
| `menu` | string：`resumeAll` `pauseAll` `resumeSelected` `pauseSelected` `deleteSelected` `clearAll` `refresh` | 原生菜单命令，`renderer.js:383–391` 分发。✅ |

## 4. 删除的事件（3）

| 事件 | 原用途 |
| --- | --- |
| `license:changed` | 授权状态变化 → 主窗激活条 / 插件引导 / 购买窗刷新 |
| `need-activate` | 后端拦截未激活操作后让主窗弹激活窗 |
| `purchase:reason` | 购买窗的弹窗理由文案 |

## 5. 各窗口 prefill 载荷（`win_take_prefill` 返回 / `prefill` 事件）

| 窗口 | 载荷 |
| --- | --- |
| main | 无（`null`） |
| newdownload（下载文件信息） | `{ url?, filename?, dir?, headers?: {k: v}, kind?: 'hls'|'dash', size?: number }` |
| quality（选择视频质量） | `{ url, title?, headers? }` |
| progress（下载进度） | `{ taskId, snap? }` |
| dialog（通用对话框） | `{ kind: 'about'|'core'|'update'|'update-soft', data: {...} }`：`about.data = { version }`；`core` 无 data；`update.data = { notes?, download_url? }`；`update-soft.data = { latest, current, notes?, download_url? }` |
| settings（选项） | 不需要 prefill；加载时自己调 `settings_get` 并监听 `settings:load` |

## 6. 门禁（原版授权 / 会员限制）移除对照

| 原版门禁 | 去掉后 |
| --- | --- |
| `tasks_add`、`download_resume` 未激活 → reject 含 `NOT_ACTIVATED` | 不做任何授权判断 |
| 视频解析（`ytdlp_probe`）、嗅探被拦 → 后端弹激活窗 / 发 `need-activate` | 不拦、不发事件 |
| `kernel_install` / `kernel_update` 未激活拒绝（文案“请先激活 TDM Fast 会员后再更新解析内核”） | 直接执行 |
| 前端 `requireActivation()`（renderer.js:469、newdownload.js:113） | 删除调用 |
| 会员专属能力（视频、HLS/DASH、批量、64 线程、内核更新） | 全部开放；不做替代上限，设置里原有上下限保持（连接 1–64、并发 1–20、Hf 上限 0–64） |

## 7. 1:1 验收口径

- 保留命令：命令名、载荷键名、返回字段名、状态字面量、默认值、校验上下限、提示文案与原版逐字一致（除 05 文档列出的去原厂化替换）。
- 任何错误信息中**不得**出现 `NOT_ACTIVATED` / 激活 / 购买 / 授权 字样。
- 前端可观察行为：任务列表列、进度窗（画布分段 + 线程表）、画质窗、设置窗（18 项）、对话框（about / core / update / update-soft）、批量选择、右键菜单、快捷键（Ctrl+N / Ctrl+V / Ctrl+, / F5）、菜单栏，均与原版已激活状态一致。