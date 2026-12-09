# 聊天记录入库与报销事项整理（主程序侧）

> 状态：draft ｜ 2026-12-08 ｜ 业务块：原始数据（`docs/analysis/dynamic-source-data-model.md`、`docs/analysis/source-data-preservation.md`）｜ 对应 `TODO.md` Phase 6A（6.1–6.10）
> 本规格是「主程序接收采集器产出并形成报销事项」这一交付单元的**唯一验收权威**。上游产出格式的唯一权威在 `docs/spec/raw-data/chat_collector.md` 第 3 节「数据契约」；本文只**引用**，不重定义。
> 与采集器之间是**只读消费**关系：主程序不启动、不控制、不等待采集器（见 `docs/adr/0002-chat-collector-isolation.md`）。

## Problem Statement

采集器把消息写进 spool 之后，主程序还缺三件事：

1. **没有来源类型**：`src-tauri/src/db/schema.rs` 的 `init_source_types` 只注册了 `bank_flow / order_flow / pos_flow / summary_flow`，`src-tauri/src/commands/raw.rs` 的 `target_fields` / `detect_source_type` 也没有 chat 分支——但 `src/pages/business/chat_records.rs:12` 已经在按 `chat_record` 查数据，页面永远是"暂无数据"。
2. **没有落库与去重**：重复扫描同一批次会把同一条消息写多遍；跨批次重扫（用户重装、改保留期）也不能重复。
3. **没有「报销事项」这一层**：消息是原文，凭证需要的是「日期 / 金额 / 方向 / 事由 / 对方 / 附件」；直接把消息变成凭证等于跳过人工判断，违反「先形成可追溯业务事项再确认」的原则。

## Solution

在主程序里补一条**只读入库管线**：

```
spool 批次 (JSONL + media)
   → 扫描/校验 (schema_version、必填字段、.part 忽略)
   → 幂等入库 (chat_conversations / chat_messages / attachments)
   → 规则识别 (金额、方向、日期、发票号、类别、置信度)
   → 报销事项草稿 (reimbursement_items, status = draft)
   → 人工确认 → (后续功能) 生成凭证草稿
```

页面 `src/pages/business/chat_records.rs` 从"通用原始记录表格"改为 `docs/uidesign/chat-records.html` 的三栏结构：会话列表 / 消息流 / 提取结果。

## User Stories

1. 作为出纳，我点「同步聊天记录」，程序只扫描收件箱里还没入库的批次，把新消息追加进来。
2. 作为出纳，我重复点同一批（或把旧批次文件放回来）不会产生重复消息，界面告诉我"跳过 N 条"。
3. 作为出纳，我在左栏看到会话列表（群名、来源渠道、最近一条消息、待提取条数），点开看消息流。
4. 作为财务，我在右栏看到从消息里识别出的报销事项：日期、金额、方向、事由、对方、发票号、置信度、来源消息。
5. 作为财务，我可以把一条报销事项标为「已确认」或「忽略」；标了「已确认」的才会出现在后续"生成凭证草稿"的候选里。
6. 作为财务，任何被识别出来的金额都能一键跳回原消息看到原文，无法追溯的金额不许进候选。
7. 作为财务，我不想看到系统"猜"出来的科目——只给金额、方向、事由这些可核对的事实。
8. 作为审计，每一次入库（批次、新增、跳过、失败）都写审计日志，能查到谁在什么时候导入了一个批次。
9. 作为审计，附件（发票照片）挂在消息上，点开能看到原图和文件名。
10. 作为使用者，采集器没装/没跑的时候，页面显示"暂无批次"而不是报错；已入库的历史消息仍可浏览。
11. 作为使用者，采集器产出了一个我这份主程序不认识的 `schema_version` 时，界面明确提示"批次版本过新，请升级程序"，而不是部分导入。
12. 作为多公司用户，我在 A 公司导入的聊天记录不会出现在 B 公司。

## Implementation Decisions

### 1. 来源类型注册（补齐现有缺口）

- `schema.rs` 的 `init_source_types` 增加 `("chat_record", "聊天记录", "chat")` 与 `("reimbursement", "费用报销", "expense")`。
- `raw.rs` 的 `target_fields("chat_record")` 返回会话名/发送人/发送时间/消息类型/正文/附件/金额字段，`detect_source_type` 认 `chat` / `聊天` / `chat_record` 关键字——使 `chat_record` 既走 spool 管线，也能手工导入 CSV/JSONL 作为兜底。
- 迁移：`INSERT OR IGNORE` 即可，不重建表（沿用现有 `init_source_types` 写法）。

### 2. 落库表（新增 4 张，均在公司库）

```sql
CREATE TABLE IF NOT EXISTS chat_conversations (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    channel       TEXT NOT NULL,        -- wechat | wecom | dingtalk
    conv_uid      TEXT NOT NULL,
    name          TEXT NOT NULL,
    conv_type     TEXT,                 -- group | direct
    first_msg_at  TEXT,
    last_msg_at   TEXT,
    created_at    TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS uq_chat_conversations
    ON chat_conversations(channel, conv_uid);

CREATE TABLE IF NOT EXISTS chat_messages (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    conversation_id INTEGER NOT NULL,
    msg_uid         TEXT NOT NULL,
    sender_name     TEXT,
    sender_uid      TEXT,
    sent_at         TEXT NOT NULL,       -- YYYY-MM-DD HH:MM:SS（原样保存，不做时区换算）
    msg_type        TEXT NOT NULL,       -- text|image|file|voice|video|card|system
    body            TEXT,
    quote_uid       TEXT,
    import_batch_id INTEGER,
    extract_status  TEXT NOT NULL DEFAULT 'pending',  -- pending|extracted|ignored
    row_hash        TEXT,
    created_at      TEXT NOT NULL,
    FOREIGN KEY (conversation_id) REFERENCES chat_conversations(id)
);
CREATE UNIQUE INDEX IF NOT EXISTS uq_chat_messages
    ON chat_messages(conversation_id, msg_uid);
CREATE INDEX IF NOT EXISTS idx_chat_messages_sent ON chat_messages(sent_at);

CREATE TABLE IF NOT EXISTS chat_ingest_batches (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    batch_uid      TEXT NOT NULL,
    schema_version INTEGER NOT NULL,
    channel        TEXT,
    mode           TEXT,                -- history|manual|scheduled|file
    message_count  INTEGER NOT NULL DEFAULT 0,
    media_count    INTEGER NOT NULL DEFAULT 0,
    imported_count INTEGER NOT NULL DEFAULT 0,
    skipped_count  INTEGER NOT NULL DEFAULT 0,
    failed_count   INTEGER NOT NULL DEFAULT 0,
    imported_at    TEXT NOT NULL,
    imported_by    TEXT
);
CREATE UNIQUE INDEX IF NOT EXISTS uq_chat_ingest_batches ON chat_ingest_batches(batch_uid);

CREATE TABLE IF NOT EXISTS reimbursement_items (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    message_id    INTEGER NOT NULL,      -- 必填：无来源消息的报销事项不接受
    item_date     TEXT,
    amount_cents  INTEGER,               -- 以分存储，禁止浮点
    direction     TEXT,                  -- expense | income
    category      TEXT,                  -- travel|office|invoice_purchase|rent|entertain|bank_fee|sales_in|other
    payee         TEXT,
    invoice_no    TEXT,
    memo          TEXT,
    confidence    INTEGER NOT NULL DEFAULT 0,   -- 0..100
    status        TEXT NOT NULL DEFAULT 'draft',-- draft|confirmed|discarded|vouchered
    voucher_id    INTEGER,
    created_at    TEXT NOT NULL,
    reviewed_at   TEXT,
    reviewed_by   TEXT,
    FOREIGN KEY (message_id) REFERENCES chat_messages(id)
);
CREATE INDEX IF NOT EXISTS idx_reimbursement_items_status
    ON reimbursement_items(status, item_date);
```

- 附件复用既有 `attachments` 表：`entity_type = 'chat_message'`，`entity_id = chat_messages.id`。
- 消息原文同时写一行 `source_records`（`source_type = 'chat_record'`，`raw_data` = 契约原行），使「原始凭证」通用能力（详情查看、审计、导出、对账引用）继续可用；`chat_messages` 是它的**结构化投影**，两者用 `msg_uid`/`record_no` 关联。

### 3. 幂等与批次账

- 一个批次文件只处理一次：`chat_ingest_batches.batch_uid` 唯一；已存在的批次直接跳过整个文件（返回 `skipped_batch`）。
- 行级幂等：`(conversation_id, msg_uid)` 唯一，冲突即跳过并计入 `skipped_count`，不更新已有行（原文一经入库不改写，改的是 `extract_status`）。
- 批次内解析失败的行不阻塞其他行：计入 `failed_count` 并写入审计日志 `comment`，`IngestResult` 返回前 20 条错误原因。
- `schema_version` 不等于 1：**整个批次拒绝**，不写任何行，返回明确错误文案。不做"尽力解析"。
- `.jsonl.part` 文件一律忽略（契约规定）。

### 4. 识别规则（无 LLM、无网络）

- **金额**：`rust_decimal` 解析；支持 `3,280.00` / `3280` / `￥3280.50` / `3280元`；多个金额时取"离方向词最近"的一个，并把全部候选写入 `raw_data` 供核对。
- **方向**：`收/收到/到账/回款/转入` → `income`；`付/付了/已付/转账给/报销/采购/支出/转出` → `expense`。两侧词都命中时取最后一个出现的，且置信度 -20。
- **日期**：优先正文里形如 `2026-10-31` / `10月31日` / `10/31` 的日期；缺失则用消息 `sent_at` 的日期部分，并在 `memo` 标注"取消息日期"。
- **发票号/收据号**：`[A-Z]{0,4}\d{8,20}` 且带"发票/收据/单号"上下文的才认。
- **类别**：关键词表映射到上面 8 个 `category`，无命中为 `other`。
- **置信度**：基础 60；命中金额 +20、命中方向 +10、命中发票号 +5、金额候选多于 1 个 -15、方向冲突 -20；上限 95（不给出"确定"的假象）。
- **只做草稿**：识别结果一律 `status = 'draft'`，不做科目映射、不写 `vouchers`/`voucher_entries`。金额、方向都必须人工看一眼。

### 5. 命令与前端

- 新增 Tauri 命令（一律带 `companyId`，前端 invoke 用 camelCase）：
  - `ingest_chat_spool(companyId, inboxPath)` → `IngestResult { batches, imported, skipped, failed, errors }`
  - `list_chat_conversations(companyId, filter)` / `list_chat_messages(companyId, conversationId, page)`
  - `list_reimbursement_items(companyId, status)` / `confirm_reimbursement_item(companyId, itemId)` / `discard_reimbursement_item(companyId, itemId)` / `update_reimbursement_item(companyId, item)`（人工修正金额/日期/类别）
- 核心逻辑放 `commands/chat_ingest.rs` 的 `*_core(&Connection, …)` 纯函数，Tauri 命令只做「取公司库 → 调 core → 包返回」，便于 `cargo test -p forgefin`。
- 收件箱路径存在公司无关的 UI 偏好里（复用 `commands/ui_prefs.rs`），默认 `%LOCALAPPDATA%\ForgeFin\collector\outbox`；主程序**不**创建、不清理该目录里的文件，只读；已消费的批次不删除（删除是采集器保留期的职责）。
- 页面：`src/pages/business/chat_records.rs` 重写为三栏（会话 / 消息流 / 提取结果），复用 `components/source/record_detail.rs` 展示原消息，金额用 `money::cents_to_yuan` 统一 2 位小数右对齐；空态文案区分"没有批次"与"批次全部重复"。
- 「同步聊天记录」按钮 = 扫描收件箱 + 入库 + 重跑识别；**不启动采集器进程**，采集器没装时给出可操作提示而不是报错堆栈。

### 6. 审计与多公司

- 每次入库写一条 `audit_logs`（`entity_type = 'chat_ingest_batch'`，`entity_id = batch_uid`，`action = 'ingest'`，`comment` 含 imported/skipped/failed）；每次确认/忽略报销事项各写一条（`entity_type = 'reimbursement_item'`）。
- 所有表在公司库内，天然公司隔离；命令必须传 `company_id`，禁止跨库查询。

## Testing Decisions

- 唯一自动化面：`cargo test -p forgefin` 下的 `commands::chat_ingest::*_core`，入参 `&Connection` + plain struct。
- 夹具（fixture）是**手写的契约 JSONL**（放在 `src-tauri/tests/fixtures/chat/`），不依赖采集器存在——这保证本规格可独立验收，同时反向约束采集器契约。
- 必测场景：
  1. 正常批次：3 条消息 → `imported = 3`，会话按 `(channel, conv_uid)` 复用而不重复建行。
  2. 同一批次文件二次入库 → `skipped_batch`，`chat_messages` 行数不变。
  3. 不同批次含同一 `msg_uid` → 行级跳过，`skipped = 1`。
  4. `schema_version = 2` → 整批拒绝，库里 0 行，错误文案含版本号。
  5. 一行缺 `sent_at` → 该行失败、其余行成功，`failed = 1` 且错误含 `msg_uid`。
  6. `msg_type = image` + `attachments[0]` → `attachments` 表写入 `entity_type = 'chat_message'` 的一行，`file_name` 与 `size` 正确。
  7. 识别：`今天现金收 3,280.00，收据 20261031-07` → `direction = income`、`amount_cents = 328000`、`invoice_no = 20261031-07`、`confidence ≥ 80`。
  8. 识别：无金额的消息 → 不产出 `reimbursement_items` 行（不是产出金额为 0 的行）。
  9. 识别：金额候选 >1 且方向冲突 → 置信度按规则扣减（断言具体数值）。
  10. 确认/忽略：`draft → confirmed` 写 `reviewed_at`，重复确认幂等；`discarded` 不出现在 `status = 'confirmed'` 查询里。
  11. 金额精度：`3280.005` 之类的 4 位小数输入按截断/四舍五入规则得到确定的分值（断言字面量），无浮点尾差。
- 页面不写自动化测试，按下方清单人工走查。

## Acceptance Criteria

- [ ] `chat_record` / `reimbursement` 两个来源类型在新建公司库里自动存在，且「原始凭证」页能按 `chat_record` 列出消息行。
- [ ] 点「同步聊天记录」后，收件箱里未处理过的批次被入库，`chat_ingest_batches` 出现一条记录，界面显示「导入 N 条 / 跳过 M 条 / 失败 K 条」。
- [ ] 同一批次文件再放回收件箱重扫，界面显示「批次已处理」，消息总数不变（逐条核对行数）。
- [ ] 两个批次包含同一 `msg_uid` 时，第二次只跳过、不新增行。
- [ ] 批次 `schema_version` 不认识时整批拒绝，界面提示需要升级程序，库中不产生任何该批次的行。
- [ ] `.jsonl.part` 文件被忽略，不产生任何入库行。
- [ ] 会话列表按 `(channel, conv_uid)` 唯一：同名群在微信与企业微信各算一个会话，不合并。
- [ ] 消息流按 `sent_at` 升序展示发送人、时间、正文；图片/文件消息显示为附件卡片，可点开原文件。
- [ ] 含金额的消息产出报销事项草稿：日期、金额（2 位小数右对齐）、方向（收/支）、事由、对方、发票号（若识别到）、置信度、来源消息链接。
- [ ] 不含金额的消息不产出报销事项（不出现 0.00 的空行）。
- [ ] 从任一报销事项点「查看原消息」能定位到对应消息并看到原文，无法定位时不提供该入口。
- [ ] 「确认」后状态变 `confirmed` 且写 `reviewed_at` / `reviewed_by`；「忽略」后状态变 `discarded`；两者都可重复点击且不报错。
- [ ] 人工修正金额/日期/类别后重新打开页面，修改值仍保留（不被重新识别覆盖）。
- [ ] 任何报销事项都**不产生**凭证：`vouchers` / `voucher_entries` 行数在入库与确认后不变。
- [ ] 每次入库、每次确认/忽略在审计日志里各有一条记录，含批次号/事项 ID 与操作者。
- [ ] 在 A 公司导入的会话与消息，切到 B 公司后不可见、不参与任何查询。
- [ ] 采集器未安装或收件箱不存在时，页面显示可操作的空态文案（不是错误弹窗、不是白屏），已入库数据仍可浏览。
- [ ] 金额一律经 `money::cents_to_yuan` 输出为 2 位小数，无浮点尾差（`3280.00` 不显示为 `3280.000000000001`）。
- [ ] `cargo fmt`、`cargo check` 通过；`cargo test -p forgefin` 通过，且新增测试用例覆盖上方 Testing Decisions 的 11 个场景。

## Out of Scope

- 生成凭证草稿、科目映射（属「出凭证」，另立规格；本规格只到 `confirmed`）。
- 采集器的任何实现（独立 app，见 `chat_collector.md`）；主程序不启动、不控制采集器进程。
- 云端/本地 LLM 识别、OCR 读发票、语音转写（`msg_type = voice` 只存原文与附件）。
- 实时消息推送、会话搜索的高级检索（首版只有关键字 LIKE + 日期区间 + 来源/状态筛选）。
- 企业微信「会话内容存档」官方 SDK 接入。
- 聊天记录的 Excel 导出（Phase 3.7 统一做）。
- 附件去重（同 `sha256` 不同消息各挂一份；去重靠采集器侧 `media/` 命名，主程序不二次去重）。

## Further Notes

- 命名对齐 `CONTEXT.md`：**归一化消息** = 契约的一行；**报销事项** = `reimbursement_items` 的一行草稿，不是凭证；**出凭证** 专指 `data_summaries` → `vouchers` 的动作，与本规格无关。
- 与 2.x 导入的关系：本管线刻意**不复用** `scan_directory_core` 的"文件名识别来源类型"逻辑（spool 批次文件名不含业务语义），只复用其批次/去重/审计的外壳思路。
- `source_records` 与 `chat_messages` 的冗余是有意的：前者喂给通用原始凭证能力，后者喂给三栏界面与识别规则。写库在同一条事务里完成，不允许只写一半。
- 若将来报销事项要直接生成凭证，应新增「报销事项 → 数据汇总 → 出凭证」的路径，而不是让 `reimbursement_items` 直接挂 `vouchers`——保持"唯一出凭证入口"这一不变量。
