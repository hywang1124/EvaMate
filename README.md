# EvaMate

**Windows 桌面学习伴侣 · P2.0 · v0.2.0**

写代码的间隙，读一道日语技术题。先判断 SQL、代码或系统的实际行为，再试着用日语向同事解释原因。EvaMate 会把答错、猜对、读不懂术语和说不清楚分别记下来，供下一次复习。

開発の合間に一問。日本語で仕様を読み、技術的な判断を自分の言葉で説明するための、オフライン学習用デスクトップアプリです。

## 用一题试试

1. 启动后，右键桌宠选「来一题」。空库第一题是库存查询。先想想「20以上」和「20を超える」对库存恰好为 20 的商品有什么区别。
2. 点选即交卷。对照实际命中的行，展开中文解析，点带虚线的日语术语查看假名和例句。
3. 试着回答「コードレビューでどう説明しますか。」再展开参考说法。即使技术判断正确，也能选「日语还说不清」。
4. 右键或从托盘打开「学习中心」。在「复习中心」分别重练技术题或练习表达，在「学习记录」查看历史。重新挑战会创建新会话，重复提交不会重复结算。

## 日常使用

| 入口 | 能做什么 |
| --- | --- |
| 桌宠与气泡 | 拖动、轻触、摸头、睡眠和唤醒。透明部分可以点到下层窗口。空闲 15 分钟后可自动休息 |
| 今日学习 | 默认每天 5 道不同的题。查看今日到期、表达待练、考试倒计时和近 7 天记录 |
| 题库 | 8 类共 50 道原创日语单选题。按分类、难度和状态筛选，搜索或指定练习 |
| 复习中心 | 1、3、7、14、30 天间隔。区分到期复习、错题重练和提前练习。手动掌握保留历史 |
| 技术日语 | 135 条术语，含假名、英中对照、日文定义、例句和关联题。可收藏和标记掌握 |
| 学习记录 | 首次与到期正确率分开，查看 7 天或 30 天趋势、分类进度、薄弱知识点和自评原因 |
| 设置 | 作战终端与静谧夜间两套主题，三档尺寸、动效、目标、提醒、朗读、数据说明和版本 |

**默认静音，提醒默认关闭。** 如需朗读，在「学习中心 → 设置 → 本地朗读」启用本机日语语音。点击题干、重点术语或参考说法旁的按钮开始，再点一次停止。没有可用语音时仍能学习。开启弱提醒后可设置时段、免打扰、间隔和每日上限，随时暂停或今天不再提醒。只显示可忽略的小邀请。

隐藏后左键托盘图标可恢复，图标可能位于 Windows 通知区折叠菜单中。位置异常时选「恢复默认位置」。Esc 关闭气泡或退出当前练习。应用内 Shift+F10 可打开与托盘相同的原生菜单。关闭学习中心后桌宠继续运行，从托盘或桌宠菜单选「退出」才会完全退出。

## 准备开发环境

Windows x64，Node.js 22.12+、npm、Rust stable MSVC、Visual Studio C++ Build Tools、Windows SDK 和 WebView2 Runtime。依赖安装和首次编译通常需要网络。完成构建后，题库、术语和核心学习功能均可离线使用。

在仓库根目录打开 PowerShell。环境脚本只在当前进程中加载可选的项目本地工具链，已有完整系统工具链时可直接使用。

```powershell
. .\scripts\env.ps1
npm ci
npm run tauri -- dev --no-watch -- -- --preview --profile demo
```

开发服务器仅监听本机 1420 端口。正式与预览共用单实例限制，切换数据目录前先从托盘完全退出。已运行时重复启动只会恢复现有实例。

### 构建与启动

```powershell
. .\scripts\env.ps1
npm run tauri -- build --no-bundle
.\src-tauri\target\release\evamate.exe --preview --profile demo --orbit
```

以上示例使用单独的预览库和内置 Orbit。需要正式使用时，完全退出预览，双击 `src-tauri/target/release/evamate.exe`。本版提供本地构建方式，不含安装程序。

### 自动化检查

```powershell
. .\scripts\env.ps1
npm run typecheck
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

在独立 Release 预览运行时，可另开 PowerShell 执行 `.\scripts\measure-preview.ps1`。按场景分别采样。总工作集相加可能重复计算共享页，需同时查看私有工作集。CPU 是进程树累计处理器时间差除以实测时长和逻辑处理器数。进程树变化时应重新选择稳定阶段。

## 数据与隐私

- 正式学习库位于 `%APPDATA%\dev.evamate.desktop\learning.sqlite3`。旧版库升级至 SQLite v4 前，在同一目录创建带原版本号和 UUID 的一致性副本。迁移出错时停止升级。备份与正式库同样包含私有数据。恢复步骤见[架构说明](docs/ARCHITECTURE.md)。
- `--preview` 使用 `preview/learning.sqlite3`，加 `--profile demo` 则使用 `preview/profile-demo/learning.sqlite3`。名称以字母或数字开头，允许连字符，最长 32 位。预览可加 `--secondary` 测试副屏，加 `--orbit` 跳过本机角色。
- 无需账号，不记录全局输入，不录音，没有云同步。学习记录与设置只保存在本机。只有主动点击设置中的 GitHub 项目入口才请求系统浏览器打开项目链接。
- 公共构建只内置原创 [Orbit](assets/characters/orbit/manifest.json)。个人角色包使用版本 1 清单和单张透明 RGBA `idle.png`。将自己有权使用的两份文件放在已忽略的 `.local/character/`，运行 `.\scripts\install-local.ps1` 复制至应用数据目录的 `characters/local/`。内容冲突时脚本停止。缺失或无效时回退到 Orbit。请勿分发个人目录。
- 原创题目围绕日本基本情報技術者試験（FE）科目 A 的技术知识编写。内容独立制作，未获 IPA 官方认证。每题保存原创说明、技术依据和稳定 ID。

## 工程导览

| 路径 | 职责 |
| --- | --- |
| [src/windows](src/windows/) | React 19 窗口和学习页面，TypeScript 严格模式、Vite、Tailwind CSS、Framer Motion |
| [src/core](src/core/) · [src/components](src/components/) · [src/types](src/types/) | Zustand 窗口状态、共享题面和类型 |
| [src-tauri/src](src-tauri/src/) | Tauri v2、Rust、rusqlite、学习领域、调度、语音和 Windows 适配 |
| [assets/question_banks](assets/question_banks/) · [assets/japanese](assets/japanese/) | 离线题包和技术日语词典 |
| [scripts](scripts/) | 开发环境、个人角色安装及预览性能测量 |

进一步阅读 [架构与迁移](docs/ARCHITECTURE.md) · [复习算法与统计口径](docs/LEARNING_SYSTEM.md) · [题包与内容复核](docs/QUESTION_BANK.md)。

## 当前限制与方向

当前面向 Windows。仅支持单选和静态 2D 角色。假名覆盖经核对的重点术语。语音依赖本机日语语音和音频设备。桌面运行时的工作集会受 WebView2、显示环境和窗口使用影响。未完成的会话只在当前进程接续，已提交历史和偏好跨重启保存。

后续可根据实际反馈评估更多题型、正式双语说明、Windows 安装包和其他平台适配。
