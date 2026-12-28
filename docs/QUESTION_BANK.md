# 原创题库与技术日语

EvaMate 0.2.0 包含 50 道面向基本情報技術者試験（FE）科目 A 的原创日语单选题和 135 条技术日语词条。练习针对常见工程判断，不代表 IPA 官方试题、认证或授权。题面、场景数据、选项、解析和表达范例由项目编写。技术依据保留在每道题的 `references` 中，应用离线判题时无需访问任何网址。

| 分类 | 题数 | 练习示例 |
| --- | ---: | --- |
| 数据库与 SQL | 10 | NULL、外连接、聚合、事务、窗口函数 |
| 网络与 HTTP | 7 | 条件请求、重定向、TCP 分帧、路由 |
| 算法与数据结构 | 7 | 二分查找、队列、稳定归并、最短路 |
| 操作系统与计算机基础 | 6 | 页面置换、时间片、补码、图像行宽 |
| 软件工程与测试 | 6 | 边界值、短路求值、异常路径、决策表 |
| 信息安全基础 | 6 | 最小权限、职责分离、日志最小化、恢复演练 |
| 系统架构与分布式基础 | 4 | 缓存一致性、幂等、可用性、读写仲裁 |
| 项目管理与 IT 实务 | 4 | 关键路径、挣值、故障范围、变更追踪 |

## 阅读一题

以[库存边界题](../assets/question_banks/sql-stock.json)为例。先读日语需求和例子，判断库存恰好为 20 时应不应该命中。答题后对照实际查询结果，再向同事解释需要改哪一个条件。中文提示、详细解析和参考说法分开展示，假名由学习者开启。

## 文件格式

每题一份 UTF-8 JSON，放在 [assets/question_banks](../assets/question_banks/)。[Rust 注册表](../src-tauri/src/study/bank.rs)明确列出随程序编译的题目。目录中放入新文件不会自动启用。

| 字段 | 约束与用途 |
| --- | --- |
| `id`、`revision` | 稳定 ID 与正整数版本。已有题目禁止复用 ID 或变更旧选项 ID 所指的含义 |
| `examCode`、`examVersion`、`section`、`questionType` | 新增 40 题使用 FE、2026、A。原有 10 题保留 EVAMATE、P1.1 或 P1.2 与原技术分区。全部为 single_choice |
| `category`、`difficulty`、`knowledgePoints` | 分类取上表名称，难度 1–3，首个知识点用于薄弱项统计 |
| `title`、`prompt`、`rows`、`sql` | 日文题面。行数据与代码块按题使用。`sql` 沿用旧字段名，也可放伪代码、报文和场景数据 |
| `options`、`correctOptionIds` | 四个不同的 `{id,text}`，正确引用恰好一个选项 ID。A–D 只表示展示顺序 |
| `hintZh`、`explanationJa`、`explanationZh`、`misconceptionZh` | 提示给思考方向，解析给出可复核依据，说明易错点 |
| `termIds`、`terms` | 前者关联统一词典，后者保留题内短语和旧版的日、英、中对照 |
| `reviewPromptJa`、`referenceJa`、`referenceZh` | 评审、故障说明或沟通追问及参考表述。答案只供自评 |
| `source`、`references` | 明示 original、作者、年度、自有编号、改编标志、使用说明与技术依据 |

[术语词典](../assets/japanese/terms.json)以稳定 `id` 连接题目，`ja` 是日语表记，`kana` 是平假名读音，`en`、`zh` 是英中对照，`definitionJa`、`exampleJa`、`exampleZh` 给出定义和例句。词条不按用户状态复制，收藏和掌握另存 SQLite。每题至少一个关联词可从题干或标题打开。假名按关联词匹配，避免给 SQL、代码和未核对的汉字推测读音。

## 贡献与复核

1. 从独立的工程场景写题。列出单位、边界、失败条件、执行环境和必要前提。逐一解释三个错误选项对应的误解。检查语言自然度，确保只存在一个合理答案。
2. 优先依据公开规范、官方技术文档与可重复计算的样例。禁止复制考试原题、商业题库、保密资料或个人数据。公开内容需要明确来源与使用权限。
3. 添加关联词和参考回答，检查表记、读音、例句和中文含义。保持现有十道题及其选项兼容。修订内容时评估历史记录，保留原始 revision。应用会用当前题库提供解释，无法重现已经删除的旧题面。
4. 更新注册表和数量断言，保留旧版兼容断言。为新题添加独立验证。在仓库根执行以下检查。

```powershell
. .\scripts\env.ps1
cargo test --manifest-path src-tauri/Cargo.toml study::bank
cargo test --manifest-path src-tauri/Cargo.toml study::scenarios
npm test -- src/windows/Panel.test.tsx src/windows/Dashboard.test.tsx
```

[完整性检查](../src-tauri/src/study/bank/integrity.rs)核对元数据、重复内容、异常字符、术语引用、读音格式和未作答快照的字段范围。[作答场景](../src-tauri/src/study/scenarios.rs)对每个选项发起实际判题，复查四次尝试中只有一次正确。SQL 尽量在内存 SQLite 执行，算法题复算结果，规范与业务情境按给定条件逐项比对。固定情境测试和字符检查不能判断日文语义，改题后仍需逐题阅读、验证干扰项、检查窄窗和高 DPI 排版。
