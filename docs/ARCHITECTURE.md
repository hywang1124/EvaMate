# EvaMate 桌面架构

Windows 优先，支持离线学习。Tauri v2 承载窗口和进程生命周期。Rust 拥有学习事实、题包、偏好和调度。每个 WebView 有独立的 React 树和 Zustand 视图状态。窗口之间只传递事件和快照，不共用前端可写数据库。

## 运行路径

| 边界 | 主要文件 | 职责 |
| --- | --- | --- |
| 启动与单实例 | [lib.rs](../src-tauri/src/lib.rs)、[profile.rs](../src-tauri/src/profile.rs) | 解析隔离参数、创建数据目录、加载角色、打开学习库、初始化托盘与调度 |
| 原生窗口 | [window_manager.rs](../src-tauri/src/window_manager.rs)、[dashboard.rs](../src-tauri/src/window_manager/dashboard.rs)、[tray.rs](../src-tauri/src/tray.rs) | 管理窗口生命周期、工作区、缩放、位置与菜单 |
| 系统适配 | [platform](../src-tauri/src/platform) | Windows 轮廓与透明穿透、非激活显示、显示器变化、本地语音、固定项目链接 |
| 学习领域 | [study.rs](../src-tauri/src/study.rs)、[study/](../src-tauri/src/study) | 单选判题、出题队列、间隔状态、自评、历史和统计 |
| 存储 | [db.rs](../src-tauri/src/db.rs)、[db/](../src-tauri/src/db) | rusqlite 事务、迁移、备份、读写约束 |
| 学习中心 | [hub.rs](../src-tauri/src/hub.rs)、[hub.ts](../src/core/hub.ts)、[Dashboard.tsx](../src/windows/Dashboard.tsx) | 快照、版本检查、按页取历史、页面和操作 |
| 偏好与术语 | [preferences.rs](../src-tauri/src/preferences.rs)、[glossary.rs](../src-tauri/src/glossary.rs) | 字段校验、倒计时、词库与个人标记 |
| 弱提醒 | [scheduler.rs](../src-tauri/src/scheduler.rs)、[reminder.rs](../src-tauri/src/reminder.rs) | 预算、时段与降频，发出和撤回非阻塞小窗 |
| 朗读 | [speech.rs](../src-tauri/src/speech.rs)、[voice.rs](../src-tauri/src/platform/voice.rs) | TtsProvider 接口、取消与互斥、Windows 已安装日语语音 |

## 窗口和通信

[前端入口](../src/main.tsx)按 Tauri 标签加载界面。启动只建 `pet`，不创建学习中心。桌宠用静态透明 PNG、状态机和局部动效。动作优先级由 [petState.ts](../src/core/petState.ts) 控制。隐藏和睡眠停止呼吸动画，角色互动不读取其他应用。题目不依赖特定角色。

- `panel` 是按需创建的菜单、气泡、旧版复习和外观设置窗口。关闭后短期复用，约 60 秒后释放，睡眠和隐藏可提前释放。窗口销毁不清除进程内的待答会话。
- `dashboard` 是普通可缩放窗口，可从托盘或右键菜单打开。重复打开恢复已有窗口。关闭时记录正常窗口位置和逻辑尺寸，销毁 WebView。恢复时按目标屏幕缩放并约束到工作区。坐标可以为负。
- `invite` 只在调度允许时创建，显示前和点击时再次检查有效期。邀请不抢焦点，不自动打开试题。学习、隐藏或睡眠会撤回未处理的邀请。

一次操作从 `navigate`、`act`、`hub_act` 等命令进入。Rust 在共享状态锁内校验并完成业务，释放锁后再操作原生窗口，避免窗口回调重复拿锁。菜单和气泡使用 `generation`，学习中心使用 `version`。过期命令需要重新读取现状。反馈关联会话 ID，答题结果先显示，表情稍后触发。

学习中心先订阅 `hub-changed` 再请求 `hub_view`，气泡用 `view-changed` 与 `current_view`，桌宠用 `pet-status`。通知只提示状态变化，重新加载仍能获取完整快照。前端合并写入期间的刷新，忽略过期响应和错误。历史查询 `hub_history` 带版本和偏移量。提交内容必须携带当前 `sessionId` 和稳定选项 ID，答案由 Rust 计算。

## SQLite v4

数据库位于 Tauri 应用数据目录。程序启动时读取 `PRAGMA user_version`，取得立即事务后依次迁移。旧版本 1–3 通过第二个只读连接和 SQLite 在线备份 API 复制已提交快照，包括未做检查点的 WAL 内容。备份名含旧版本与随机 UUID，创建时拒绝覆盖，校验版本和 `quick_check`。备份、表结构或数据校验失败会停止升级。未知未来版本拒绝打开。

| 表 | 存储内容 |
| --- | --- |
| `attempts` | 逐次提交事实，主键是会话 ID，含题目 ID、版本、所选项、正误、时间、当地日期、来源、自评和交卷前状态 |
| `reviews` | 兼容旧版的错题、表达和合并掌握标记 |
| `preferences` | 角色位置、尺寸、主题、动效、自动睡眠和陪伴台词 |
| `study_cards` | 每题当前阶段、到期日、最近有效复习、技术和表达的掌握时间及手动决定 |
| `study_events` | 交卷、修正自评和手动决定产生的状态变化 |
| `local_values` | 学习设置、窗口位置、术语标记、提醒预算，按键分别保存 |

[迁移 SQL](../src-tauri/src/db/v4.sql)和[学习规则](LEARNING_SYSTEM.md)一起维护。已提交事实和阶段更新使用同一事务。按题目、日期、来源设置索引。统计在用户请求学习中心快照时顺序读取必要的作答列，按题汇总。桌宠空闲时不重复扫描历史。当前题包不认识的题保留在数据库中，历史页显示不可关联的数量。

### 本地恢复

先从托盘彻底退出。将对应目录里的当前数据库、同名 WAL、SHM 及备份一起复制到单独的保存位置。确认目标属于正式库或指定的预览库，二者不可混用。需要回到升级前时，保留升级后的文件，移出当前数据库文件及同名日志，复制一份已核对的 `learning.v3-<UUID>.sqlite3` 作为 `learning.sqlite3`。版本号以实际备份为准。用对应旧版本打开可以检查原数据，用新版本打开会再执行升级。升级以后新增的记录只在保留的新库中，恢复旧快照不会合并这部分记录。

## 系统能力与降级

弱提醒由独立 Rust 等待线程驱动，桌宠销毁时退出。学习中心打开期间跨日会收到刷新通知。调度测试可以注入固定偏移时钟，覆盖休眠、跳时和预算，详见[提醒用例](../src-tauri/src/scheduler/tests.rs)。

语音由用户开启并点击后发起，只读日文正文、术语或参考说法。合成和播放在工作线程完成。请求带窗口和唯一令牌，新请求取消上一个，物理播放器互斥。停止、切页、关闭相关窗口和退出均可取消。没有可用语音或播放失败时保留文字。不调用云服务，不修改默认音色或系统音量。macOS 目前没有经过实机验收，平台层对尚不支持的能力提供明确的降级。
