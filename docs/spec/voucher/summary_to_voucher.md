# 数据汇总 → 凭证草稿（出凭证）

> 状态：draft ｜ 2026-12-08 ｜ 业务块：凭证 ｜ 票：`TODO.md` MVP-2.1 – MVP-2.5
> 本文是该功能的**唯一验收权威**。术语见 `CONTEXT.md`（数据汇总 / 项目 / 出凭证）。
> 前置：`docs/spec/master-data/account_bulk_import.md`（科目表要有，且知道末级科目）。

## Problem Statement

做账人和她的先生当前每周做一次账：把银行流水、工行订单、微信群备注合并进 Excel 得到「数据汇总」，
然后**照汇总逐笔手工抄进金蝶**。抄录本身不产生任何判断价值，却是整个流程里最耗时、最容易抄错的一步
（金额抄错、借贷抄反、手续费漏拆）。

数据汇总已经在系统里（`data_summaries`，一行一笔业务，含收入/支出、项目、手续费、实收/支出金额），
科目表也能从金蝶导入。缺的只有一步：把这些汇总行按规则变成本系统的凭证草稿。

## Solution

在「数据汇总」页按期间**预览**将要生成的凭证（每行一张、分录逐条列出、未映射项目先标出来），
确认后**批量生成凭证草稿**（`status = draft`），并把 `data_summaries.voucher_id` 回填。
财务本人再按现有习惯逐张审核（MVP 不自动审核）。重复生成默认跳过已生成的行，不产生重复凭证。

## 记账规则（本 spec 的关键决定）

- **一行汇总 = 一张凭证**；凭证日期 = 汇总行日期；凭证类型「记账」；摘要 = 汇总行的「事由」
  （为空时退化为「<项目> <日期>」）。
- **金额单位**：汇总行是「元」的十进制文本，凭证分录是「分」的整数文本。
  转换时**超过 2 位小数即报错该行**（不四舍五入，不静默改金额）；全过程 `rust_decimal`，禁浮点。
- **收入行**（`category = 收入`）：
  - 借 `收款科目` = `actual_income`（实收）
  - 借 `手续费科目` = `fee`（手续费；为 0 时不出这一行）
  - 贷 `项目对应科目` = `actual_income + fee`
  - 三者借贷合计相等（`2000.29 + 5.01 = 2005.30`）。
  - 若 `payment_amount` 非空且 ≠ `actual_income + fee`：**仍按「实收 + 手续费」生成**（保持平衡），
    但该行进结果报告的 `warnings`，提示人工核对。理由：不臆造「差额待查」科目，也不静默改金额——
    差额是数据问题，不该由凭证替人做决定。
- **支出行**（`category = 支出`）：
  - 借 `项目对应科目` = `expense`
  - 贷 `付款科目` = `expense`
  - `fee > 0` 时追加一对：借 `手续费科目`、贷 `付款科目`，金额 = `fee`。
- **项目 → 科目映射**（按公司配置，键 = `direction + project`）：
  - `收入` → 贷方收入类科目（如「营业收入」→ 主营业务收入）
  - `支出` → 借方成本费用类科目（如「护理成本」→ 主营业务成本、「水电费」→ 管理费用-水电费）
  - 缺映射时：该行**不生成**，进入结果的「未映射」列表；界面可就地选科目，点
    「保存映射并重新预览」后写入本公司的映射表（下次自动带出）。
    MVP 不做「只本次生效」的临时映射——映射是公司级业务规则，落库比临时覆盖更可追溯。
- **收付款科目 / 手续费科目**：按公司一条配置（默认 `1002 银行存款` 与 `6602.03 财务费用-手续费`，
  以导入后的科目表为准，缺失则要求先选一次，不猜）。
- **只选末级科目**：映射或新增科目时，只能选 `is_leaf = 1 AND is_active = 1` 的科目；选到非末级直接拒绝。

## Implementation Decisions

- **新增表**（`src-tauri/src/db/schema.rs` 的 `init_company`，沿用现有 `IF NOT EXISTS` + 轻量迁移风格）：

  ```sql
  CREATE TABLE IF NOT EXISTS project_account_maps (
      id            INTEGER PRIMARY KEY AUTOINCREMENT,
      direction     TEXT NOT NULL,      -- income | expense
      project       TEXT NOT NULL,      -- 数据汇总.项目
      account_id    TEXT NOT NULL,
      account_code  TEXT NOT NULL,
      account_name  TEXT NOT NULL,
      updated_at    TEXT NOT NULL,
      UNIQUE (direction, project)
  );

  CREATE TABLE IF NOT EXISTS voucher_generation_settings (
      id                INTEGER PRIMARY KEY CHECK (id = 1),
      cash_account_id   TEXT NOT NULL,
      cash_account_code TEXT NOT NULL,
      cash_account_name TEXT NOT NULL,
      fee_account_id    TEXT NOT NULL,
      fee_account_code  TEXT NOT NULL,
      fee_account_name  TEXT NOT NULL,
      updated_at        TEXT NOT NULL
  );
  ```

- **分层**：数据层 `src-tauri/src/db/company.rs`（或同目录新文件 `voucher_generation.rs`）只依赖
  `rusqlite::Connection`：
  - `preview_summary_vouchers(conn, &SummaryVoucherRequest) -> PreviewReport`（只读）
  - `generate_summary_vouchers(conn, &SummaryVoucherRequest, operator: Operator) -> GenerateReport`
  命令层只做「取当前公司库 → 调数据层 → 包装返回」，参数 camelCase。
- **幂等**：默认只处理 `voucher_id IS NULL` 的汇总行；已有凭证的行计 `skipped(already_generated)`。
  `force_regenerate = true` 时先删旧凭证（连同分录，`ON DELETE CASCADE`）再重生成，且**仅当旧凭证
  `status = 'draft'`**；已审核/已记账的凭证绝不删除，转成错误。
- **批量行为**：逐行处理，每行独立事务；单行失败不中断整批，失败原因进 `errors`。
- **取号**：每张凭证用 `db::company::next_voucher_no(conn, "记账", date)`，取号后立即插入，
  避免同批重号；唯一约束冲突按单行失败处理。
- **结果结构**（前端直接渲染，不白屏）：
  `GenerateReport { generated: [{summary_id, voucher_id, voucher_no}], skipped: [{summary_id, reason}],
  unmapped: [{project, direction, count}], warnings: [{summary_id, message}], errors: [{summary_id, message}] }`
- **就地新增科目**：复用现有 `create_account_cmd`；新增成功后刷新选择器，不必离开生成页。
- **审核不自动化**：生成的凭证一律 `draft`，`operator_id/operator_name` 取当前会话用户。

## Testing Decisions

- 只测 `src-tauri` 数据层（`docs/adr/0001-automated-coverage-boundary.md`），用 `db::test_db()` 造数，不 mock。
- **Seam**：`preview_summary_vouchers` 与 `generate_summary_vouchers`（入参为 plain struct）。
- 期望金额一律用独立字面量（`"200029"` 表示 2000.29 元的分），不用被测算法重算。
- 必测场景：
  1. 收入行 + 手续费 → 3 条分录，借贷合计相等，金额分别为 2000.29 / 5.01 / 2005.30。
  2. 收入行无手续费 → 2 条分录。
  3. 支出行 → 2 条分录，借贷相等。
  4. 支出行带手续费 → 4 条分录（费用 + 手续费两对）。
  5. 未映射项目 → 该行不生成，出现在 `unmapped`，其余行照常生成。
  6. 已生成过的行 → `skipped(already_generated)`，不产生第二张凭证。
  7. `force_regenerate` 只删 `draft`；对已审核凭证返回 error 且原凭证保留。
  8. 金额 3 位小数（如 `0.005`）→ 该行 error，不写库。
  9. `payment_amount ≠ actual_income + fee` → 进 `warnings`、凭证仍按实收+手续费平衡生成。
  10. 一次 100 行批量：凭证号连续无重号，逐行事务，1 秒内完成。
  11. 选到非末级科目 → 拒绝并给出可读错误。

## Acceptance Criteria

> 复核 2026-12-14：后端条目由 `cargo test -p forgefin` 覆盖；标 🖐 的条目是界面行为，按本清单人工核对
> （走查记录：`docs/logs/mvp_work_log.md`）。

- [x] 🖐 数据汇总页可按期间「预览生成」：列出每行将生成的分录（科目 + 借方金额 + 贷方金额），未映射项显著标出。
- [x] 点「生成」后，每行生成 1 张 `draft` 凭证；凭证日期 = 汇总日期、摘要 = 事由、凭证号形如 `记-YYYY-MM-NNNN`。
- [x] 收入行（含手续费）生成 3 条分录：借实收、借手续费、贷收入科目，借贷合计相等，实收 + 手续费 = 收入总额。
- [x] 支出行生成 2 条分录（借费用/成本、贷付款科目），借贷合计相等。
- [x] 手续费为 0 时不多出 0 金额的空分录。
- [x] 没有映射的项目：该行不生成，生成结果里列出「未映射：项目 × N」，其余行正常生成。
- [x] 已生成过的汇总行再次生成时被跳过，并报告跳过条数；不会出现重复凭证。
- [x] 🖐 生成结果以结构化报告呈现：已生成 / 跳过 / 未映射 / 警告 / 失败，均可读，界面不白屏。
- [x] 🖐 生成后 `data_summaries.voucher_id` 回填，列表里能点开对应凭证。
- [x] 🖐 未映射项可在生成页当场选科目；保存后写入映射表、重新预览即可生成，下次同项目自动带出。
- [x] 🖐 选择科目时只能选末级科目；需要新科目时就地新增（编码/名称/类别/方向），新增后立即可选。
- [x] 汇总金额超过 2 位小数时该行报错、不写库，错误里带行号与原始金额。
- [x] 生成后逐张凭证借贷平衡；任一张不平衡则不得写入。
- [x] `payment_amount` 与「实收 + 手续费」不一致时给出警告，凭证仍平衡（不臆造差额科目）。
- [x] 100 行汇总批量生成在 1 秒内完成，凭证号连续无重号。
- [x] 已审核/已记账的旧凭证任何时候都不会被覆盖或删除。
- [x] `cargo fmt` / `cargo check` / `cargo test -p forgefin` 通过。

## Out of Scope

- 自动审核 / 自动记账（财务本人核对是保留步骤）。
- 凭证打印（MVP-3）、明细账与总账查看（MVP-4）。
- 发票挂账（MVP-6）、红字/冲销凭证、期初余额结转。
- 「项目 → 科目」映射的独立维护页（只在生成页就地维护；批量维护等痛点确认后再说）。
- 数据汇总行本身由系统从银行/订单流水自动聚合（`generate_summary_core` 仍是占位，另开票）。
- 多币种、数量金额式、辅助核算（项目/客户/部门维度）。
