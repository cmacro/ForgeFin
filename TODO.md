# ForgeFin 开发任务清单

> 供 Agent 快速定位和跟踪开发任务。根据 `docs/开发计划.md` 与 `docs/analysis/*.md`（业务数据来源与模型分析）整理。业务流程与本仓现有能力总览见 `docs/sdd-quickstart.md`。
>
> 状态标记：`[ ]` 待办 / `[~]` 进行中 / `[x]` 完成 / `[!]` 阻塞
>
> 规则提醒：多公司隔离 · 无 ORM (rusqlite 原生 SQL) · 独立数据库文件 · 备份可恢复 · Tauri 命令携带 company_id

---

## 当前状态概览

| 维度 | 状态 |
|------|------|
| UI 框架 (Leptos 0.8 + Tauri 2 + Tailwind v4) | ✅ 完成 |
| 布局/导航 (侧边栏/顶栏/面包屑/标签页) | ✅ 完成 |
| 主题系统 (CSS 设计令牌 + 12 样式文件) | ✅ 完成 |
| 凭证管理页 (搜索+表格+详情+分页+KPI) | ✅ 完成 |
| 仪表盘 (KPI+图表+待办) | ✅ 完成 |
| 数据层 (SQLite / rusqlite / Server Functions) | ✅ 完成 (`src-tauri/src/db/`) |
| 认证系统 | 🔶 登录/会话/权限表已就绪；用户管理 UI 未完成 |
| 其余业务页面 | ✅ 总账 / 明细账 已交付；仍为 Placeholder 的 7 个路由：科目余额、试算平衡表、报表中心、固定资产、出纳、预算、税务 |
| 自动化测试 | ✅ `make test` 可跑（`cargo test -p forgefin`）：145 passed / 3 ignored；`tdd` 已可用 |
| 演示账套（脱敏基准公司） | 🔶 数据包与搭建手册已产出（DEMO-1），待人工走查（DEMO-2） |
| MVP 闭环 | 🔶 ①收料 ✅ ②入库 ✅ ③核对 半 ④出凭证 ✅ ⑤查验 ✅ ⑥归档 ✅（见 `docs/plan/mvp_plan.md`） |
| 聊天采集（独立采集器 + 主程序入库） | 📄 规格已定，未开工：`docs/spec/raw-data/chat_collector.md`、`chat_ingest.md`；见 Phase 6 |
| 最近对账 | 2026-12-14（未完成项：`0.4` 用户管理 UI、`0.0.6` / `0.0.7`、MVP-5 三源对齐、MVP-6 发票登记、MVP-1 基线） |

---

## MVP 闭环：一条日结闭环跑通并度量 ★★★★★ (当前最高优先级)

> 范围与判据的唯一来源：`docs/plan/mvp_plan.md`。度量来源：`docs/logs/mvp_work_log.md`。
> 规则：MVP 期间只做闭环上的票，**不为"以后可能有用"加功能**；下游阶段（3.5+ / 4.x / 5.x / 2.4）冻结。

> 2026-12-08 访谈确认的真实流程：钉钉/微信沟通 → 复制到 Excel 合并 → 手工抄入金蝶 → 财务本人核对
> → 月头月尾打印装订留存 → 税务网页申报。每周录入一次；单日上限约 1 万行；科目表基本不变、偶有新增。

- [x] **MVP-0** 测试门禁 — `make test` = `cargo test -p forgefin`（35 passed / 2 ignored）
- [ ] **MVP-1** 基线记录（**只记录不改码**）— 等做账人下一次真实周录入时手机计时：一次周录入总耗时、卡点步骤、返工次数，写进 `docs/logs/mvp_work_log.md`
- [x] **MVP-2.0a** 科目批量导入（数据层）— 解析 + 写入 `import_accounts`，纯 `rusqlite`，`test_db()` 测 7 个场景（spec：`docs/spec/master-data/account_bulk_import.md`）
- [x] **MVP-2.0b** 科目批量导入（界面）— 科目管理页「批量导入」对话框：粘贴 → 预览（新增/跳过/失败）→ 确认（阻塞于 MVP-2.0a）
- [x] **MVP-2.1** 出凭证核心（数据层）— 新表 `project_account_maps` + `voucher_generation_settings`；`preview_summary_vouchers` / `generate_summary_vouchers`；收入 3 分录（含手续费拆分）、支出 2 分录、未映射跳过、3 位小数报错（spec：`docs/spec/voucher/summary_to_voucher.md`，阻塞于 MVP-2.0a）
- [x] **MVP-2.2** 幂等与重生成 — 已生成行默认跳过；`force_regenerate` 只删 `draft`，已审核/已记账凭证拒绝并报错；单行事务（删旧 + 建新 + 回填）（阻塞于 MVP-2.1）
- [x] **MVP-2.3** 命令层与结构化结果 — 4 条命令（preview / generate / settings / map）+ `GenerateReport` 五段；100 行批量「编号连续 0001–0100 + 1 秒内」有测试；凭证取号改为「最大序号 + 1」，删除草稿不再撞号（阻塞于 MVP-2.2）
- [x] **MVP-2.4** 生成界面 — 数据汇总页「按期间出凭证」：期间 + 重生成开关 + 出凭证设置（收付款/手续费科目）→ 预览（逐行分录、未映射标红）→ 生成 → 结构化报告 → 「去凭证管理」（阻塞于 MVP-2.3）
- [x] **MVP-2.5** 映射维护与就地新增科目 — 未映射项目在预览里当场选科目 →「保存映射并重新预览」；每个未映射项目旁「新增科目」（编码/名称/类别/方向），建完刷新选择器并自动选中；`create_account` 拒空编码/名称与重复编码，新建科目必为末级启用（2026-12-14 完成，阻塞于 MVP-2.4）
- [x] **MVP-3.1** 分叠与批次纯逻辑 — `voucher_print::imposition`（第 k 张 A4 上半 = 第 k 张、下半 = 第 k + ceil(N/2) 张）与 `batch_ranges`（默认 40 张/批），N = 1/2/3/4/5/40/41 与「两叠各自连续」不变量都有测试（spec：`docs/spec/voucher/voucher_printing.md`，阻塞于 MVP-2.5）
- [x] **MVP-3.2** 打印设置与打印记录（数据层）— `voucher_print_settings` / `voucher_print_batches` / `voucher_print_logs` 三表 + 设置读写、`record_print_batch`、`print_counts`（阻塞于 MVP-3.1）
- [x] **MVP-3.3** 金额大写 — `money::yuan_to_uppercase`（零元整 / 角整 / 分 / 元位为零 / 负数），17 个边界值参数化测试（无阻塞）
- [x] **MVP-3.4** PDF 生成 — `printpdf` + 中文字体探测链 + A4 两张一页版式 + 中线裁切标记；分录 > 8 行或借贷不平的凭证进 `errors` 不打印；`extract_text` 断言每页凭证号顺序（落盘字节另断言可被解析且页数一致）；缺 ASCII 字形时回退内置 Helvetica（阻塞于 MVP-3.1、MVP-3.3）
- [x] **MVP-3.5** 命令层与落盘 — `preview_print_batch_cmd` / `print_vouchers_pdf_cmd` / `load_print_settings_cmd` / `save_print_settings_cmd` / `pick_print_pdf_path_cmd` / `open_pdf_cmd`，写 PDF + 记打印记录 + 返回结构化报告（阻塞于 MVP-3.2、MVP-3.4）
- [x] **MVP-3.6** 批量打印弹窗 — 凭证页「批量打印」：期间/状态/设置/「本批 N 张 = M 张 A4」/重打提示/生成后报告与「打开 PDF」（阻塞于 MVP-3.5）
- [x] **MVP-4.1** 总账最小可读版 — `db::reports::general_ledger`：期初（期间前净发生）/ 本期借 / 本期贷 / 期末 / 方向，末级启用科目按编码升序，默认只算已审核，合计与不平衡提示（spec：`docs/spec/reporting/general_ledger.md`，阻塞于 MVP-2.5，2026-12-14 完成）
- [x] **MVP-4.2** 明细账最小可读版 — `db::reports::detail_ledger`：单科目期初 + 逐笔（日期/凭证号/摘要/借/贷/逐笔余额）+ 本期合计 + 期末，日期→凭证号→行号排序（spec：`docs/spec/reporting/detail_ledger.md`，阻塞于 MVP-4.1，2026-12-14 完成）
- [ ] **MVP-5** 三源同日对齐视图 — 银行 / 订单 / 汇总 同一天金额与笔数自洽性检查，只读（阻塞于 MVP-1）
- [ ] **MVP-6** 发票手工登记并挂到凭证 — 发票先手工录入（OCR 冻结），字段最小化（阻塞于 MVP-2.5）
- [ ] **不做**：导出 / 税务申报对接 — 申报在税务网页完成，见 `docs/plan/mvp_plan.md` §4

---

## Phase 0.0：测试基础设施先行票 ★★★★★ (阻塞一切测试工作)

> 依据：`docs/adr/0001-automated-coverage-boundary.md`、`docs/analysis/agent-skill-adoption.md`。
> 自动化只覆盖 `cargo test -p forgefin`（`src-tauri` 业务逻辑与 SQL），前端页面由人工按 `docs/spec/<block>/<feature>.md` 的验收条件核对。
> 本节全部完成前：任何功能不得声明「测试已覆盖」，测试先行（tdd）视为**不可用**。

- [x] **0.0.1** 测试依赖 — `src-tauri/Cargo.toml` 增加 `[dev-dependencies]`：`rstest`、`tempfile`
- [x] **0.0.2** 测试入口 — `Makefile` 增加 `test: cargo test -p forgefin`（阻塞于 0.0.1）
- [x] **0.0.3** 测试种子 — 抽出 `db::test_db()` 内存库，以 `src-tauri/src/commands/raw.rs` 现有 `#[cfg(test)]` 为基础（阻塞于 0.0.1）
- [x] **0.0.4** 首个红绿示范 — `money::cents_to_yuan` / `money::cents_to_decimal` 按「金额 2 位小数、无浮点尾差」先红后绿，并合并 `bank_flow` / `order_flow` 中重复的两份实现（阻塞于 0.0.2 + 0.0.3）
- [x] **0.0.5** 修复既有红测试 — `raw.rs` 测试的样本目录改指 `week_2026-W18_*` 周切片并同步行数；`confirm_balance` 隔离测试改查 `order_flows.status`（原查询的 `balance_confirmed_at` 列在 `order_flows` 上不存在）
  > 2026-12-08 发现：`cargo test -p forgefin` 长期 9 failed / 21 passed，样本数据 2026-11-04 分周迁移后测试没跟上。以上修复后 28 passed / 2 ignored。
- [ ] **0.0.6** 修 `confirm_balance_batch_core` 未清理 `balance_discontinuity` 错误 — 只写时间戳、不删 `import_errors` 行；对应 `test_confirm_balance_batch_writes_timestamp_and_clears_errors` 现为 `#[ignore]`（阻塞于 0.0.5）
- [ ] **0.0.7** 补 `order_flows` 去重唯一约束 — 现只有普通索引，重叠导入不会触发 `duplicate_row` 分支（订单重复入库）；对应 `test_overlapping_order_import_dedups_by_record_no` 现为 `#[ignore]`。注意旧库可能已存在重复行，加唯一索引前需先做数据检查/迁移（阻塞于 0.0.5）

---

## Phase 0：基础设施 (Pre-MVP) ★★★★★

> 目标：建立支撑所有业务模块的底层能力。优先启动。

- [x] **0.1** SQLite 数据层 — `src-tauri/src/db/`，rusqlite `Connection` + `Mutex` 线程安全，每公司一实例，不引入连接池
- [x] **0.2** Tauri 命令层 — `src-tauri/src/commands/`，invoke 通信，所有命令携带 company_id 动态切换数据库实例
- [x] **0.3** 数据库 Schema — 系统库 `forgefin_system.db`（用户、公司/账套注册）+ 公司库 `forgefin_company_{id}.db`（科目表、凭证表、凭证分录表、客户/供应商表等）
- [~] **0.4** 认证系统 — 登录页 + 用户管理（用户跨公司，权限按公司独立控制）
- [x] **0.5** 公司/账套管理 — 多组织支持，新建/切换/编辑公司，业务数据完全隔离
- [x] **0.6** 备份与恢复 — 手动/自动备份公司数据库文件，从备份恢复，粒度：单公司/全系统，恢复需二次确认

---

## Phase 1：凭证核心 (MVP 核心) ★★★★★

> 目标：让真实业务跑起来，从手工录入到打印。依赖 Phase 0。

- [x] **1.1** 会计科目管理 — 科目 CRUD + 树形列表（替换 Placeholder），按公司隔离
- [x] **1.2** 客户/供应商管理 — 基础信息管理，按公司隔离
- [x] **1.3** 凭证录入页 — 新增凭证表单（日期、摘要、科目选择、借贷金额、自动平衡）
- [x] **1.4** 凭证保存 — Tauri 命令写入当前公司 SQLite
- [x] **1.5** 凭证查询 — 按期间/字号/类型/状态过滤 + 分页，限定当前公司
- [x] **1.6** 凭证审核/反审核 — 状态流转 + 审核日志（2026-12-14 复核：`audit_voucher` 按当前状态在 `audited` / `unaudited` 间切换，`audit_logs` 记 `audit` / `unaudit`，详情面板按钮文案随状态切换）
- [x] **1.7** 凭证打印 — A4 两张一页 + 半区分叠 + 打印记录（MVP-3.1–3.6，2026-12-14 完成）

---

## Phase 2：自动化和导入 (效率提升) ★★★★★

> 目标：提升录入效率。依赖 Phase 1。

- [ ] **2.1** Excel 导入凭证 — 解析 xlsx，自动映射列到凭证字段
- [ ] **2.2** 银行流水导入 — CSV/Excel 导入，自动匹配科目
- [ ] **2.3** 自动生成凭证 — 业务模板（采购入库→借库存/贷应付）
- [ ] **2.4** 发票 OCR — 图片上传→识别日期/金额/税率/供应商/发票号

---

## Phase 3：报表体系 (财务分析) ★★★★☆

> 目标：财务分析与报表输出。依赖 Phase 1。

- [ ] **3.1** 科目余额表 — 期初 + 本期发生 + 期末，支持筛选期间
- [x] **3.2** 总账 — 按科目汇总（由 MVP-4.1 交付，2026-12-14）
- [x] **3.3** 明细账 — 按科目逐笔展示（由 MVP-4.2 交付，2026-12-14）
- [ ] **3.4** 试算平衡表 — 借贷平衡检查
- [ ] **3.5** 利润表 — 多期间收入/成本/费用分析
- [ ] **3.6** 资产负债表 — 资产/负债/权益
- [ ] **3.7** Excel 导出 — 报表导出

---

## Phase 4：专业财务模块 (功能完善) ★★★☆☆

> 目标：完善专业财务职能。依赖 Phase 1。

- [ ] **4.1** 应收管理 — 应收款跟踪、账龄分析、催款
- [ ] **4.2** 应付管理 — 应付款跟踪、付款计划
- [ ] **4.3** 出纳管理 — 日记账、银行对账
- [ ] **4.4** 固定资产 — 资产登记、折旧计提
- [ ] **4.5** 税务管理 — 税额计算、申报辅助

---

## Phase 5：AI 辅助 (差异化竞争力) ★★☆☆☆

> 目标：差异化能力。依赖 Phase 2。

- [ ] **5.1** AI 辅助摘要生成 — 根据业务内容自动生成凭证摘要
- [ ] **5.2** 批量发票识别 → 自动生成凭证
- [ ] **5.3** 智能匹配 — 银行流水自动匹配应收/应付/订单

---

## Phase 6：聊天采集与报销事项 ★★★☆☆ (原始数据块)

> 目标：把微信群/企业微信/钉钉里的报销与收付款消息变成**可追溯的报销事项草稿**，替代每天手工复制。
> 权威规格：`docs/spec/raw-data/chat_collector.md`（采集器，独立 app）、`docs/spec/raw-data/chat_ingest.md`（主程序侧）。
> 架构决策：`docs/adr/0002-chat-collector-isolation.md` —— 采集器独立进程，只写 spool 文件，主程序只读消费。
> 开工交接：`docs/handoff/20261208_chat_collector_windows.md`（必须在 Windows 上做，WSL 不具备 UI Automation / 任务计划 / 客户端环境）。
> 硬约束：采集器与主程序**不共享数据库、不共享端口、不互相启动**；报销事项永不直接生成凭证。

### 6A. 契约与主程序入库（可独立验收，不依赖采集器）

- [ ] **6.1** 契约夹具与校验函数 — 在 `src-tauri/tests/fixtures/chat/` 写手写 JSONL 夹具（正常/重复/缺字段/版本过新/图片附件 5 类），新增 `chat_contract` 纯函数：解析一行、校验必填字段、判定 `schema_version`（无阻塞；本阶段一切验收的基准）
- [ ] **6.2** 来源类型补齐 — `schema.rs` 的 `init_source_types` 注册 `chat_record`/`reimbursement`；`raw.rs` 的 `target_fields`/`detect_source_type` 支持 chat 关键字（阻塞于 6.1）
- [ ] **6.3** 幂等入库核心 — 新增 `chat_conversations`/`chat_messages`/`chat_ingest_batches` 三表 + `ingest_spool_core`：批次只处理一次、行级 `(conversation_id, msg_uid)` 唯一、`.part` 忽略、单行失败不阻塞整批、同事务写 `source_records`（阻塞于 6.1、6.2）
- [ ] **6.4** 附件入库 — 消息附件写 `attachments(entity_type='chat_message')`，缺失/超限附件不阻塞消息入库（阻塞于 6.3）
- [ ] **6.5** 报销事项表与识别规则 — `reimbursement_items` + 规则引擎（金额/方向/日期/发票号/类别/置信度，`rust_decimal`，无金额不产出行），一律 `draft`（阻塞于 6.3）
- [ ] **6.6** 审计与公司隔离 — 入库、确认、忽略各写 `audit_logs`；核对跨公司不可见（阻塞于 6.3、6.5）
- [ ] **6.7** 命令层与 ipc — `ingest_chat_spool` / `list_chat_conversations` / `list_chat_messages` / `list_reimbursement_items` / `confirm_` / `discard_` / `update_`，一律带 `companyId`，前端 camelCase（阻塞于 6.5、6.6）
- [ ] **6.8** 聊天记录页三栏重写 — `src/pages/business/chat_records.rs` 按 `docs/uidesign/chat-records.html` 改会话/消息流/提取结果三栏，金额走 `money::cents_to_yuan`（阻塞于 6.7）
- [ ] **6.9** 空态与错误态 — 「采集器未装 / 无批次 / 批次已处理 / 版本过新」四种可操作文案，已入库数据仍可浏览（阻塞于 6.8）
- [ ] **6.10** 报销事项确认与追溯 — 确认/忽略/人工修正金额日期类别，改后不被重跑识别覆盖；「查看原消息」定位到原文（阻塞于 6.8）

### 6B. 采集器（独立 app，可并行推进）

- [ ] **6.11** 采集器骨架 — 独立 workspace `collector/`（根 `Cargo.toml` 用 `exclude = ["collector"]` 排除，不依赖 `forgefin_lib`/`tauri`）；`collector_state.db`（会话白名单/游标/同意记录）；`--dry-run` 自检输出（无阻塞；可与 6A 并行）
- [ ] **6.12** 归一化与 spool 原子写 — 契约 JSONL（`schema_version=1`）+ `manifest.json` + `media/<sha256>`；`.part` → rename；单批次 ≤5000 行切分；`schema_version` 只增不改语义（阻塞于 6.11）
- [ ] **6.13** `file_bridge` 通道 — 读取第三方/人工导出的 JSONL/CSV（含 Moect 导出格式），归一化为契约；**不复制 Moect 代码、不静态链接**（阻塞于 6.12）
- [ ] **6.14** `ui_snapshot` 通道 — UI Automation 读当前会话可见消息并驱动翻页；通道不可用时标 `degraded`，不静默返回 0 条（阻塞于 6.12）
- [ ] **6.15** 历史初始化与手动增量 — 游标（`last_msg_at` + `last_msg_uid`）续采；历史范围「近 30 天 / 近 12 个月 / 全部」（阻塞于 6.12；6.13 或 6.14 之一可用后验收）
- [ ] **6.16** 定时增量 — 默认关闭，间隔 ≥15 分钟，任务计划或内置调度；命名互斥量保证单实例（阻塞于 6.15）
- [ ] **6.17** 附件采集与保留 — sha256 去重落盘、单文件 50MB 上限、保留期（默认 180 天）清理、「清空本地数据」二次确认（阻塞于 6.12）
- [ ] **6.18** 采集器合规与隔离走查 — 告知同意留痕；客户端库 mtime 不变（只读核对）；key 不落盘（字符串搜索）；`netstat` 无监听端口；断网可用；强杀采集器后主程序正常（阻塞于 6.16、6.17）
- [ ] **6.19** [可选，不阻塞 v1] `local_db` 只读副本通道 — 先复制再只读打开再删临时副本；随微信/企业微信版本适配单独验收（阻塞于 6.12）

---

## 演示账套（脱敏基准公司）

> 规格：`docs/spec/system/demo_company.md`（验收权威）。数据：`docs/reference/demo_company_202609_balances.tsv`（唯一真相）+ `docs/reference/demo_company_2026-09.md`（人读与手册）。
> 用途：评审/走查/演示时让页面有可核对数字。**不是客户账套，不是测试夹具**；不引入代码路径。

- [x] **DEMO-1** 脱敏数据包与搭建手册 — 86 科目（15 汇总 / 71 末级）金额按 `×0.37` 折算并回填尾差、`3103` 按损益结转重算（抹平原表 82.60 差额）、汇总行由末级重算；期初凭证 32 行（2026-08-31，借贷各 7,188,087.47）、联系人 21 条；已验算借贷双向相等、父子合计、期末公式、真实名称 0 命中（无阻塞）
- [ ] **DEMO-2** 按手册人工搭出演示公司并核对 — 新建公司 → 导入 86 科目（零失败）→ 21 联系人 → 32 行开账凭证并**审核** → 总账 2026-09 期初与 TSV 一致、本期发生为 0 → 备份一次（阻塞于 DEMO-1）
- [ ] **DEMO-3** 演示公司 9 月业务流水 — 10–15 张凭证覆盖收入/成本/工资/社保/折旧/手续费，每张分录 ≤8 行以保证可打印；数据取自 TSV 的「本期借/贷」列（阻塞于 DEMO-2）

---

## 业务模块参考（来自真实业务分析）

> 以下模块来自真实业务分析（`docs/analysis/health-source-data-analysis.md`、`docs/analysis/project-source-data-analysis.md`、`docs/analysis/project-accounting-extension.md`），反映真实会计职能需求，开发 Phase 1–4 时应予覆盖。

| 模块 | 关联阶段 | 关键要点 |
|------|----------|----------|
| 项目收支核算 | P1/P3 | 按项目独立核算，收入-支出=利润，逐笔凭证记录 |
| 税务管理 | P4 | 增值税/城建税/教育附加/所得税预缴，按项目记录 |
| 材料采购管理 | P1/P4 | 供应商/金额/发票类型，材料余款跟踪 |
| 劳务分包管理 | P4 | 班组结算、合同/已付/未付余款跟踪 |
| 保证金与押金 | P4 | 投标/履约/装修押金，退还跟踪 |
| 费用报销 | P1/P4 | 差旅/办公/房租/招待，发票类型跟踪 |
| 收款与付款管理 | P4 | 多银行账户、交易单位、批量付款 |
| 发票管理 | P2 | 专票/普票、已收/后补，关联付款 |
| 废旧物资处置 | P4 | 回购收入/支出，物资类型 |
| 汇总报表 | P3 | 按年汇总，项目进度/合同额/结算价/收付款 |

---

## 目录约定速查

| 类型 | 路径 |
|------|------|
| 页面 | `src/pages/*.rs` |
| 组件 | `src/components/{layout,table,form,charts}/` |
| 数据层 | `src-tauri/src/db/` |
| Tauri 命令 | `src-tauri/src/commands/` |

## 完成校验

每个任务完成前必须通过：

```sh
cargo fmt
cargo check
```

两者均成功方可标记为 `[x]`。

---

## 迭代节奏

每 1–2 周完成 1 个小功能 → 真实业务使用 → 收集反馈 → 优化。
最优先启动：**Phase 0 (数据层 + 认证) → Phase 1 (科目 + 凭证录入 + 凭证查询)**。