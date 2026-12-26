# 后端复刻 · P0 文档（去授权 / 去商店 / 去原厂化）

| 项 | 值 |
| --- | --- |
| 研究对象 | `F:\nx\tdm\TDM_Fast_5.0.3_x64-portable.exe`，6,509,368 字节，SHA-256 `39efd8393f19bbdb9d9b854d52e495f236e60e166fd89b8c52872ecbe08783d3` |
| 分析依据 | `F:\nx\tdm\analysis-5.0.3\`（REA 7.2.0 静态分析包，31 项前端资源 SHA-256 已复核 31/31） |
| 原版技术栈 | Tauri 2.12.3（wry 2.12.1 / webview2 0.39.1）+ Rust（tokio 1.53.2 / reqwest 0.12.28），标识 `com.freedidi.tdmfast` |

## 已确认的决策（2026-12-24）

1. **前端方案 A**：以原版 31 个前端资源为基线，最小补丁真删授权 / 商店。
2. **1:1 基准 = 原版「已激活」状态下的行为**。授权与商店整体摘除，原会员限制（视频、流、批量、64 线程、内核更新）全部消失，不做替代限制。
3. **不接原厂服务器**：
   - 更新检查 → 自建 JSON（schema 见 04）；
   - 统计上报 → 默认关闭（仅保留本地 `stats.json` 开关）；
   - 解析内核 → 只用 GitHub 官方源，去掉 `ffmpeg.tdmfast.com` / `ffmpeg.actcb.com` 镜像；
   - `tdmfast://` 协议 → 不注册；
   - 嗅探服务 → 保留 `127.0.0.1:37651` 与 `sniff:incoming` 载荷形状，报文按已知字段自定义。
4. **全面去原厂化**：所有原厂域名 / 接口 / 协议 / 标识 / 品牌文案 / 图标 / 包元数据一律不出现，详见 [05-vendor-removal.md](05-vendor-removal.md)。品牌已定：`XDM`；域名 `xdm.9tmk.com`（**占位**，正式上线时替换，工程里只保留一处常量）；标识 `com.9tmk.xdm`；数据目录 `%APPDATA%\xdm`。

## 规模变化

| 维度 | 原版 | 去授权 / 商店版 |
| --- | --- | --- |
| 命令 | 52 | **36**（删 16） |
| 事件 | 16 | **13**（删 3） |
| 页面 | 10（含根页） | **6**（根页不移植） |
| 前端资产 | 31 | **18 保留 + 新图标**（删 10 项授权/商店资产 + 1 项根页 index.html + 2 项原厂品牌图 logo.png / tray.png） |
| 逆向模块 | 11 | **8**：main / engine / ytdlp / kernel / sniff_server / windows / stats / settings |

## 文档索引

| 文件 | 内容 |
| --- | --- |
| [01-backend-contract.md](01-backend-contract.md) | 36 个命令逐条契约（入参 / 返回 / 行为 / 证据等级）、13 个事件载荷、删除清单、门禁移除对照 |
| [02-data-model.md](02-data-model.md) | TaskSnapshot 字段、状态码表、分段算法、`.tdmpart`、`tasks.json` / `settings.json` / `stats.json`、目录布局、文案串清单 |
| [03-frontend-patch-list.md](03-frontend-patch-list.md) | 方案 A 的前端逐处改动（文件 / 行号 / 动作）、删除资产、残余引用自检 |
| [04-external-deps.md](04-external-deps.md) | 保留的外部依赖：内核下载源、更新 JSON 自定义 schema、嗅探自定义报文、已删除域名 |
| [05-vendor-removal.md](05-vendor-removal.md) | 去原厂化总清单：域名 / 协议 / 标识 / UA / 数据目录 / 文案 / 图标 / 构建痕迹，含逐处位置与新值占位 |

## 证据等级图例（贯穿所有文档）

- ✅ **直接证据**：前端代码、反汇编注释或分析包 README 明确写出。
- ◐ **推断**：由前端调用方用法约束得出，后端内部细节未经运行验证。
- ⬜ **自定义**：不接原服后由本项目自定，只要求前端兼容。

## 待动态验证清单（不阻塞开工，实现时留校准点）

1. `tasks.json` / `settings.json` / `stats.json` 的实盘字段名与顺序（目前只从代码反推）。
2. `task:update` 的发射频率与合并节流；`task:info` 中 `info.variants` / `info.chosen` 的完整结构。
3. HTTP 状态码 5（序列化为 `error`）的真实触发条件；`hls` / `dash` 任务归 HTTP 表还是视频表。
4. 进程内暂停 / 恢复是否走 `.tdmpart` 磁盘重建路径（README 已标注未确认）。
5. 原版 `ytdlp_probe` 的错误文案全集（前端只对其中几类做了正则匹配）。
6. 原版嗅探 HTTP 报文（已放弃兼容原厂插件，改为自定义）。