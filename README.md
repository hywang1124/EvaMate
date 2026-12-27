# EvaMate

面向开发者的离线 Windows 桌面学习伴侣。P1.2 包含 10 道原创日语技术题，可以用中文核对思路，练习在代码评审中用日语解释判断。无需账号、网络或语音服务。

## 本地体验

双击 `src-tauri/target/release/evamate.exe`。程序静音，尊重系统的减少动效偏好。按住角色可拖动，轻点头顶偶尔会收到一句日语问候。右键选择「睡眠」，轻点角色即可唤醒。自动睡眠只看与 EvaMate 的交互，面板打开时暂停计时，默认空闲 15 分钟后休息。

右键选择「来一题」。单击选项即提交，中文提示和解析可按需展开。试着先用日语说出判断理由，再展开参考说法。选择「下一题」按题包顺序轮换，「重新挑战」新开同题会话。拖动顶部可移动面板，按 Esc 或点 × 关闭。未提交的题目不会计入历史，再次出题会接续当前进程中的未答题。

答错自动加入「待复习」。即使答对也能选择「技术会，日语还说不清」。从结果页、右键或托盘打开「待复习」，按答错、表达待练或已掌握筛选。「历史」按题目汇总最近一次结果和累计次数。点开一条记录可查看解析、再次挑战或手动标记已掌握。掌握会解除两种待复习标记，保留作答历史。没有定时出题。

「设置」支持 160、220、280 逻辑像素三档尺寸、作战终端和静谧夜间主题、待机动画、减少动效、自动睡眠及陪伴台词。恢复外观保留睡眠和台词偏好。位置和设置在本机保存，不会清除学习记录。

隐藏后左键托盘图标或再次启动可恢复角色。图标可能位于 Windows 通知区「显示隐藏的图标」内。位置异常时，右键托盘图标选「恢复默认位置」回到主屏工作区右下角。彻底退出请用「退出」，关闭学习面板不会退出。

## 开发与构建

环境为 Windows x64、Node.js 22.12+、npm、Rust stable MSVC、Visual Studio C++ Build Tools、Windows SDK 和 WebView2 Runtime。安装依赖需要网络。已构建的程序可以离线学习。

在仓库根目录运行 PowerShell。若本机已有完整系统工具链，环境脚本不会要求项目内工具链。

```powershell
. .\scripts\env.ps1
npm ci
npm run tauri -- dev
```

开发服务器仅监听本机的 1420 端口。关闭开发版后再执行发布构建。

```powershell
. .\scripts\env.ps1
npm run typecheck
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri -- build --no-bundle
.\src-tauri\target\release\evamate.exe
```

## 文件与隐私

- `src/` 包含 React 界面、Zustand 视图状态及 Tauri 调用。桌宠独立显示，菜单、答题、复习和设置共用一个按需创建的面板。关闭后保留约一分钟以便快速重开。隐藏或睡眠时释放未使用的面板，不中断正在学习的会话。
- `src-tauri/src/` 负责原生窗口、托盘、角色、题目、判题与事务。Windows 轮廓裁剪在 `platform/` 中实现。
- `assets/question_banks/` 中的题包由 Rust 内嵌。提交前返回给界面的题目不包含标准答案。
- `assets/characters/orbit/` 为原创公开角色。程序优先读取用户数据目录内的 `characters/local/`，文件不可用时使用内置角色。仅支持单个静态 RGBA PNG 与版本 1 清单，动作复用同一纹理。清单样例见 [Orbit](assets/characters/orbit/manifest.json)。
- 准备好的个人角色可放在已忽略的 `.local/character/` 下，包含 `manifest.json` 和 `idle.png`，运行 `.\scripts\install-local.ps1` 复制到用户目录。已有同名文件内容不同时，脚本会停止。请勿分发个人文件或整个开发目录。
- 默认学习库为 `%APPDATA%\dev.evamate.desktop\learning.sqlite3`。首次运行 P1.2 时自动用事务迁移到 SQLite 架构 v3，新增偏好和位置。复习队列与逐次作答分表记录。作答会话唯一，时间为 Unix 毫秒。旧版程序不支持打开升级后的库。
- 验收前先退出已有实例，运行 `npm run tauri -- dev --no-watch -- -- --preview` 或 `.\src-tauri\target\release\evamate.exe --preview`，使用同一用户目录下独立的 `preview/learning.sqlite3`。加上 `--secondary` 可在副屏复验。单实例运行时，第二次启动只恢复第一个实例，不会切换数据目录。
- 桌宠或面板获得焦点时，Shift+F10 可调用与托盘共用的原生菜单。Esc 可关闭菜单或学习面板。快捷键只在应用内处理。

## 复验步骤

1. 确认现有实例已退出，再按上面的 `--preview` 命令启动。空库先出库存题，旧库从最近答过的题往后轮换。库存题选 B，检查 103 和 104 命中、102 未命中。再挑战选 A，核对待复习中的错题标记。
2. 另一道题答对后标记表达待练，在结果标题栏进入「待复习」。展开日文和中文解析、评审参考说法。按错题和表达分别筛选，检查两道题。
3. 修改主题、尺寸和位置，完全退出并以同一模式重启。核对偏好、位置、历史及复习状态。手动掌握后从「已掌握」查看累计次数。
4. 在角色下方放置测试窗，验证透明处可点击下层，头顶轻触、身体单击、拖动互不混淆。验证睡眠中可拖动和右键，轻点唤醒。测试跨屏、托盘隐藏与恢复、重复启动及完全退出。

运行隔离 Release 后，另开 PowerShell 执行 `.\scripts\measure-preview.ps1`。默认采 16 组，组间等待 2 秒，耗时以输出为准。分别在首次待机、答题中、关闭面板一分钟后采样，期间保持窗口状态不变。总工作集直接相加会重复计算共享页，私有工作集单列。CPU 为主进程和关联 WebView2 子进程的累计处理器时间差除以实测时长与逻辑处理器数。进程树发生变化时重新取样。
