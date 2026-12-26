# 02 · 数据模型与本地存储

> 证据等级：✅ 直接证据　◐ 推断　⬜ 自定义
> 品牌已定：`XDM` / `xdm` / `xdm.9tmk.com` / 标识 `com.9tmk.xdm`（见 05 文档）。

## 1. TaskSnapshot（`download_list` 返回项、`task:update` / `progress:init.snap` 载荷）

| 字段 | 类型 | 说明 | 依据 |
| --- | --- | --- | --- |
| `id` | number | 任务 id，自增（`openProgress` 会 `Number(taskId)`） | ✅ renderer.js:219、progress.js:31 |
| `kind` | `'http'` \| `'hls'` \| `'dash'` \| `'ytdlp'` | `hls` / `dash` 显示 HLS/DASH 徽标、按流式显示 | ✅ renderer.js:221–222、progress.js:70 |
| `url` | string | 原始 URL（复制地址、进度窗标题栏用） | ✅ renderer.js:72、progress.js:55 |
| `dir` | string | 保存目录 | ✅ renderer.js:64 |
| `filename` | string | 文件名（未定前可为空 → 列表显示“(获取中...)”） | ✅ renderer.js:227 |
| `filepath` | string | 完整路径；下载完成时“打开文件”选项用它 | ◐ progress.js:87（`snap.filepath`） |
| `title` | string | 视频标题（`tasks_add.title` 带入，视频任务用） | ◐ |
| `status` | string | `queued` \| `connecting` \| `downloading` \| `paused` \| `done` \| `error` \| `merging` | ✅ renderer.js:184、progress.js:25–28 |
| `error` | string \| null | 错误文案（`status=error` 时展示） | ✅ renderer.js:229、progress.js:58 |
| `progress` | number | 0–1 的整体进度（无 total 时前端回退用它） | ✅ renderer.js:214、progress.js:63 |
| `downloaded` | number | 已下字节（HTTP） | ✅ progress.js:62 |
| `total` | number | 总长度（HTTP）；HLS/DASH 下语义见 §6 ◐ | ✅ progress.js:61 |
| `speed` | number | 字节/秒 | ✅ renderer.js:215、progress.js:67 |
| `bytes` | number | 流式任务已下载字节 | ◐ progress.js:62、renderer.js:175 |
| `segments` | array \| null | HTTP 分段：`[{ start, end, cur, done }]`（`end` 含、`cur` 下一写入位置、`done` 布尔） | ✅ progress.js:110–160、README |
| `connections` | number | 每任务连接数（持久化用） | ◐ README tasks.json 引用 |
| `headers` | object \| null | 自定义请求头（持久化恢复需要） | ◐ |
| `maxRate` | number | 限速（B/s） | ◐ |
| `formatSelector` | string | yt-dlp 选择器（视频任务持久化用） | ◐ |

前端读取的字段必须存在且类型正确；未列出的字段可自由增加。

## 2. 状态字面量与状态码

内部状态码（两组独立表，序列化时映射成字符串）——✅ README：

| 码 | HTTP 快照 | 视频快照 |
| --- | --- | --- |
| 0 | connecting | connecting |
| 1 | downloading | downloading |
| 2 | paused | paused |
| 3 | done | done |
| 4 | error | error |
| 5 | error（真实触发条件未知 ◐） | merging |
| 6 | queued | queued |

## 3. HTTP 分段算法（无复用分段记录时）——✅ README 伪代码

```text
if 没有有效总长度 or total == 0 or 范围请求不可用:
    return [段(start=0, end=U64_MAX, cur=0, done=false)]

n = 1 if total < 524288 else max(1, connections)
width = (total + n - 1) // n
for i in 0 .. n-1:
    start = i * width
    if start >= total:
        break
    end = min(total - 1, start + width - 1)
    追加段(start, end, cur=start, done=false)
```

- 阈值 524,288 字节：524,287 → 1 段；524,288 → 8 段 × 65,536。`end` 含、`cur` 下一写入位置。
- 响应处理：读 `Accept-Ranges` / `bytes` / HTTP 206 判范围支持；返回像 HTML 时做页面识别；`filename*=` > `filename=` > URL > MIME 后缀。
- 分段请求若收到 HTTP 200：非首段 / 多段场景生成“服务器忽略 Range”错误（`0x14DEBE`）。
- 已知：重试策略、限速算法、单段失败对整任务的影响 ◐（asm 有代码，未完全整理）。

## 4. 断点文件 `.tdmpart` 与 `tasks.json`

### 4.1 `.tdmpart`

- 路径 = `<保存目录>\<文件名>.tdmpart`（后缀字符串 `.tdmpart` 为直接证据；完整拼法 ◐）。
- 内容（◐ 推断为 JSON）：`url`、`filename`、`total`、`connections`、`segments: [{ start, end, done }]`（注意持久化段没有 `cur`）。✅ README：写入逻辑引用这 5 个字段。
- 恢复重建：`cur = end + 1 if done and end != U64_MAX else start`（未完成段从段首重下）。✅ README
- 恢复前先校验 `total` 与 `filename` 一致、分段数组非空。✅
- 进程内暂停 / 恢复是否走这条磁盘重建路径：未确认 ◐（实现时可统一走 `cur` 保留，亦可与磁盘一致）。

### 4.2 `tasks.json`（`%APPDATA%\xdm\tasks.json`）

- 保存全部两类任务快照的数组（字段同 §1，至少 `url / filename / total / connections / segments` 等恢复所需字段）。
- 写入方式：先写 `json.tmp` 扩展名（同目录临时文件）→ 尝试 rename 覆盖；rename 失败回退直接写。✅ README `0x192467`
- 启动时读取并恢复任务表；读取失败按空表启动 ◐。

## 5. `settings.json`（`%APPDATA%\xdm\settings.json`，18 个字段）

| 字段 | 类型 | 默认 | 约束 | 说明 |
| --- | --- | --- | --- | --- |
| `defaultConnections` | number | 8 | 1–64 | 每任务连接数 |
| `maxConcurrent` | number | 3 | 1–20 | 同时下载任务数（HTTP + 视频共享，见 §7） |
| `hfConnectionCap` | number | 4 | 0–64 | Hugging Face 站点连接上限（0=不限 ◐） |
| `hfToken` | string | `''` | — | Hugging Face token（界面提示“填了额度更高、不易限流”） |
| `defaultDir` | string | `''` | — | 默认下载目录；空 → 系统“下载”目录 ◐ |
| `maxRateKB` | number | 0 | ≥0 | 全局限速 KB/s，0 不限 |
| `showProgressOnStart` | bool | true | — | 开始下载后自动弹进度窗 |
| `autoLaunch` | bool | false | — | 开机自启 |
| `usageStats` | bool | **false**（原版 true，本实现默认关） | — | 匿名统计开关；只写本地 `stats.json`，不上报 ⬜ |
| `askVideoQuality` | bool | true | — | 视频站链接先弹画质窗 |
| `lang` | string | `'zh-CN'` | `zh-CN` / `zh-TW` / `en` | 界面语言（改了提示重启生效） |
| `proxyEnabled` | bool | false | — | 启用代理 |
| `proxyType` | string | `'http'` | `http` / `https` / `socks5` / `socks4` | — |
| `proxyHost` | string | `''` | — | — |
| `proxyPort` | string | `''` | 1–65535 | 注意是字符串 |
| `proxyUser` | string | `''` | — | 可选 |
| `proxyPass` | string | `''` | — | 可选 |
| `cookieBrowser` | string | `''` | `''` / `chrome` / `edge` / `firefox` / `brave` / `chromium` | yt-dlp `--cookies-from-browser` 来源 |

写入时机：`settings_save` → 落盘 + 广播 `settings:changed`。修改 `lang` 后界面提示“语言更改将在重启后生效”。

## 6. 视频任务与流式任务

- `kind = 'ytdlp'`：`yt-dlp` 子进程下载。
  - 探测：`-J --no-warnings --no-playlist --no-check-certificates [--proxy …] [--cookies …|--cookies-from-browser <cookieBrowser>] [--add-header …]`，`Cookie:` 头可单独加。
  - 输出解析：`[download]  (\d+\.\d+)% of ~? (\d+\.\d+)([A-Za-z]+)(?: at (\d+\.\d+)([A-Za-z]+)/s)?` 与 `[download] of ` 两组正则（strings 证据）。
  - 重试：普通重试与分片重试都 10 次；并发分片 4；合并需要 ffmpeg。✅ README
  - 输出放 `%APPDATA%\xdm\logs\ytdlp.log`。
  - 任务完成后对“目标路径 / 合并 / 已下载”输出做识别并读子进程退出码。✅ README
- `kind = 'hls' / 'dash'`：流式任务，快照带 `bytes`（已下字节）与 `total`（原版前端在无 `bytes` 时把它当“段数”显示，又当总大小格式化，语义存疑 ◐）。视频表存在 `merging` 状态（状态 5），推测 HLS/DASH 合并也走视频表 ◐。
- HTTP 任务与视频任务共享 `maxConcurrent`。

## 7. 调度与并发（✅ README `0x191438`）

- 读取 `maxConcurrent`（至少取 1）。
- 统计两张任务表“正在工作”的任务数：HTTP 表状态 0、1 计入占用；视频表状态 0、1 **以及 5（merging）** 计入；两张表状态 6（queued）进入候选集合。
- 小批量分支按 id 升序插入排序；候选达 21 个时改用另一排序函数。
- 空闲名额按序派发（`dispatch_pending_tasks` / `next_queued_http`）。

## 8. 本地目录布局

```text
%APPDATA%\xdm\
  tasks.json          任务快照数组（json.tmp → rename）
  settings.json       18 字段
  stats.json          本地统计（默认不产生上报）⬜
  bin\                解析内核：yt-dlp.exe、ffmpeg.exe、ffprobe.exe、deno.exe、kernel.json
  logs\ytdlp.log      yt-dlp 输出日志
  yt-cookies.txt      视频 Cookies（Netscape 格式）
  update_skip.txt     跳过的版本号
下载目录\<文件>.tdmpart  断点元数据（随下载文件）
```

- 原版 `license.dat` 已删。
- WebView2 用户数据目录：原版用带厂牌的名字（证据字符串 `tdmfast-cookies`）→ 改为 `com.9tmk.xdm` 对应目录。
- 开机自启：注册表 `Run` 项名称改为 `XDM`（原版项名未知 ◐）。
- 单实例、托盘、窗口几何保存等 ◐（原版有，本轮不展开）。

## 9. 文案串清单

**保留（原样）**：`写盘失败：`、`打开文件失败：`、`解析输出失败：`、`正在下载 `、`需要先升级解析内核（yt-dlp / ffmpeg）`、`[sniff] 本地服务已启动 127.0.0.1:37651`、`[sniff] 绑定 127.0.0.1:37651 失败：`、`（可能已有实例在运行）`。

**删除（随授权 / 商店 / 原厂）**：`NOT_ACTIVATED`、`视频解析为付费功能，请先激活 TDM Fast。`、`请先激活 TDM Fast 会员后再更新解析内核。`、`离线授权已过期，请重新申请离线激活码`、`授权已失效`、`请输入激活码`、`不支持的支付方式`、`无法连接购买服务器，请检查网络后重试`、`购买服务器响应异常`、`离线包清单格式不对：`、原厂镜像/加速节点相关串。

**去品牌替换**：`运行 TDM Fast 失败` → `运行 XDM 失败`；`TDM Fast 多线程下载器` → `XDM 多线程下载器`。

**User-Agent**：原版 `Mozilla/5.0 (Windows NT 10.0; Win64; x64) TDMFast/5.0.3`（✅ strings）→ 改成通用 UA（如 `Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36`）或 `XDM/<version>`。

## 10. 未定 / 待动态校准

1. `total` 对 HLS/DASH 的语义；`bytes` 是否两类都有。
2. `task:update` 发射频率（推测 1–4 Hz 节流）、是否仅在状态变化时发。
3. `task:info` 的 `variants` 元素结构、`chosen.bandwidth` 单位。
4. `tasks.json` 是否保存 `status` / `error` / `speed` 等运行时字段（推测只存恢复所需字段）。
5. `maxRateKB → maxRate` 的分配方式（全局限速实现细节）。
6. `hfConnectionCap` / `hfToken` 的生效范围（只对 huggingface.co 域名 ◐）。