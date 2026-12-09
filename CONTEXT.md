# 项目领域术语

## 数据源 (SourceType)

- **定义**：系统中可配置的原始凭证来源，每个企业可以拥有多个数据源，例如银行流水、项目成本、采购单等。
- **对应表**：`source_types`
- **对应 Rust 结构体**：`SourceType`
- **页面路径**：`src/pages/source_type_settings.rs`
- **说明**：数据源是静态的配置记录，用于在后续的动态字段、原始记录和映射规则中进行关联。

## 动态字段 (SourceField)

- **定义**：系统中对每个数据源的字段进行的元数据描述，用于在原始记录中存储 JSON 动态字段。
- **对应表**：`source_fields`
- **对应 Rust 结构体**：`SourceField`
- **页面路径**：`src/pages/source_field_settings.rs`
- **说明**：每个字段声明其代码、显示名、数据类型、是否金额、借贷方向等属性。

## 协作语言

**验收条件 (Acceptance Criterion)**：
一条可勾选、可判定真假的陈述，描述功能在什么情况下算完成。功能级的唯一权威载体是功能规格。
_Avoid_：验收标准（易与阶段验收汇总混淆）

**功能规格 (Spec)**：
单个功能的目标、范围、验收条件与明确不在范围内的事项。一个规格对应一个可独立验收的交付单元，按业务块分目录存放。区别于阶段计划（`docs/plan/phase*`），阶段计划只排顺序，不下验收定义。
_Avoid_：需求文档、方案

**业务块 (Business Block)**：
文档与规格的归类单位，共六个：系统与公司、基础资料、凭证核算、原始数据、资金与对账、报表。它是范围边界与不变量的宿主（`docs/analysis/<block>-domain.md`），**不是**交付单位——交付单位永远是单个功能。
_Avoid_：模块、代码模块

**票 (Ticket)**：
从验收条件机械拆分出的最小可交付工作单元，声明其阻塞边（前置票）。票不是任务清单里的随手一行。
_Avoid_：任务、待办

**先行票 (Foundational Ticket)**：
为使某类工作成为可能而必须先完成的票，例如测试基础设施。先行票未落地前，依赖它的做法一律视为不可用，而不是"以后再说"。
_Avoid_：前置任务、准备工作

**自动化覆盖边界 (Automated Coverage Boundary)**：
自动化测试只覆盖后端业务逻辑与 SQL，界面由人工按验收条件核对。见 `docs/adr/0001-automated-coverage-boundary.md`。
_Avoid_：测试范围

## 账务流程术语（2026-12-08 对齐访谈确认）

**数据汇总 (Data Summary)**：
做账人从银行流水、工行订单、微信群备注三方整理出的**一行一笔业务的记账依据**（日期、收据编号、
一级分类（收入/支出）、项目、事由、手续费、实际收入、支出、余额、备注）。
对应表 `data_summaries`；页面 `src/pages/data/data_summary.rs`。
它是"出凭证"的唯一输入，也是与三方原始数据对账的基准。
_Avoid_：汇总表、流水汇总

**项目 (Project Item)**：
数据汇总里的一级业务分类，如 `营业收入`、`护理成本`、`水电费`、`房租`、`营销费用`、`手续费`。
项目名直接决定借贷科目，因此「项目 → 科目」映射是按公司配置的一条业务规则。
_Avoid_：科目、费用类型

**出凭证 (Voucher Generation)**：
把数据汇总的一行（或一批行）按「项目 → 科目」映射转成一张**未审核凭证草稿**的动作。
不改变任何原始数据，只读汇总、只写 `vouchers` / `voucher_entries`，并把 `data_summaries.voucher_id` 回填。
_Avoid_：生成凭证、导入凭证、记账

**三源对齐 (Three-Source Alignment)**：
同一天内，银行流水、工行订单、数据汇总三者的金额与笔数是否自洽。对齐是**只读检查**，
用于在出凭证之前发现漏记、重复记、手续费漏拆。
_Avoid_：对账（对账特指银行流水与账面余额的核对，见 `reconciliation`）

**装订 (Binding / 纸质归档)**：
会计凭证按月打印、按顺序装订成纸质档案并留存的法定动作。系统必须提供可直接打印的凭证格式
（凭证封面 + 分录行 + 借贷合计 + 制单/审核签名位），而不是让做账人再回 Word 排版。
_Avoid_：打印、导出 PDF

## 聊天采集与报销事项术语（2026-12-08 采集规格对齐）

**采集器 (Collector)**：
独立于主程序的 Windows 采集程序（`forgefin-collector`），负责按会话白名单从本机已登录的
微信 / 企业微信 / 钉钉读取消息与附件，并单向写入 spool。它**不做**任何会计判断，也不是
聊天机器人或企业消息监控系统。
对应规格：`docs/spec/raw-data/chat_collector.md`；决策：`docs/adr/0002-chat-collector-isolation.md`。
_Avoid_：采集服务、爬虫、监控端

**归一化消息 (Normalized Message)**：
采集器写出的一行 JSONL，固定字段为 channel / conv_uid / msg_uid / sender / sent_at /
msg_type / body / attachments，`schema_version` 标识契约版本。它是两个交付单元之间唯一的
共享面，契约唯一权威在 `chat_collector.md` 第 3 节。
_Avoid_：原始消息、导出文件

**消息指纹 (Message Fingerprint / msg_uid)**：
一条消息在同会话内的稳定标识，优先取平台原生消息 ID，缺失时由
`sha256(channel|conv_uid|sender_uid|sent_at|body)` 派生。主程序以
`(conversation_id, msg_uid)` 唯一约束实现幂等入库。
_Avoid_：去重键、hash

**报销事项 (Reimbursement Item)**：
从一条归一化消息里识别出的**待人工确认**的业务条目（日期、金额、收支方向、类别、
对方、发票号、置信度），对应表 `reimbursement_items`，状态从 `draft` 起。它是消息与
凭证之间的那一层，**不是凭证**，也不决定科目。
_Avoid_：报销单、费用记录、凭证

**出凭证 (Voucher Generation)（补注）**：
唯一入口仍是「数据汇总 → 凭证草稿」。报销事项不得直接挂 `vouchers`；
将来若要接，走「报销事项 → 数据汇总 → 出凭证」。

**抄录 (Manual Re-entry)**：
当前流程里"照数据汇总逐笔手工录入金蝶"这一步。MVP 的目标就是把它完全消除；
它不是我们要实现的功能，而是要被删掉的成本。
_Avoid_：录入凭证
