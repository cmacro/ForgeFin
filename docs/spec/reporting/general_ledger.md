# 总账（General Ledger）

> 状态：已交付（2026-12-14）｜ 2026-11-04 ｜ 业务块：报表（`docs/analysis/reporting-domain.md`）｜ 对应 `TODO.md` Phase 3.2（替换 Placeholder）
> 本文是 3.2 的**唯一验收权威**；`docs/plan/phase3_plan.md` 与 `phase1_acceptance.md` 不得另立标准。
> 本文服从报表块不变量（只读、已入账口径、金额按分整数、报表间可交叉验算）；与之冲突时以域说明为准并回头修改本规格。

## Problem Statement

财务人员能录凭证、能按条件查凭证，但看不到「每个科目的期初、本期发生、期末余额」。用户现在的替代办法是把凭证导回 Excel 手工透视，既慢又容易错；科目编码一改，历史 Excel 全部失配。审计时需要回答「上个月 1001 库存现金为什么少了 3 万」，目前无法在应用内给出该科目的期间汇总。

## Solution

在 `src/pages/financial/general_ledger.rs`（当前是 Placeholder）提供一个**科目维度的期间汇总视图**：选期间 → 看到每个科目的期初余额、本期借方发生、本期贷方发生、期末余额，底部给出借贷合计并在不平衡时给出提示。只读，不改任何账务数据。

## User Stories

1. As an accountant, I want to pick a date range, so that I can look at a month, a quarter, or a full year without exporting to Excel.
2. As an accountant, I want one row per account with 期初余额 / 本期借方 / 本期贷方 / 期末余额, so that I can read a single account's movement in one line.
3. As an accountant, I want the opening balance computed from everything before the period start, so that I do not have to run closing (结账) before I can look at a period.
4. As an accountant, I want the closing balance to tie to opening + debit − credit, so that I can trust the arithmetic without re-adding.
5. As an accountant, I want the balance shown on its correct side (借 or 贷) based on the account's balance direction, so that a credit-side account's balance is not silently shown as a negative number.
6. As an auditor, I want the totals row to show total debit and total credit and to flag when they disagree, so that a corrupted voucher is visible immediately.
7. As an auditor, I want unaudited vouchers excluded by default but includable with one toggle, so that the view reflects posted books by default and can still be reconciled while a batch is pending review.
8. As an accountant, I want accounts with no movement in the period still listed (and optionally hidden), so that I can confirm an account really had zero activity instead of suspecting it was omitted.
9. As an accountant, I want rows sorted by account code, so that the order matches the chart of accounts I already know.
10. As an accountant, I want only 末级科目 rows, so that parent accounts do not double count their children.
11. As a financial manager, I want to see how many accounts had movement, so that I can spot a period where nothing was booked.
12. As an auditor, I want the money columns right-aligned and formatted to 2 decimals with thousand separators, so that I can scan amounts without re-reading digits.

## Implementation Decisions

- **No schema change.** The view is a pure read over `vouchers` + `voucher_entries` joined to `accounts`. No new table, no migration, no 期初表.
- **期初余额口径**（本 spec 的关键决定）：`期初 = Σ(该科目在 voucher_date < 期间起始日 的分录借) − Σ(贷)`，即「历史全部净发生」。不引入 `account_opening_balances` 表，也不要求先做年度结转。理由：当前凭证量小、无结账功能，期初表需要配套录入界面与结转流程，属独立功能。
  - 后果：一旦上线「年度结转」，期初口径必须改为「结转余额 + 结转后期发生」，届时需重新验收本页。
- **余额方向**：`accounts.balance_direction` 为 `debit`/`credit` 时按该侧显示；为 `auto` 时按 `account_type` 推导——`asset`、`cost` → 借；`liability`、`equity`、`profit_loss` → 贷。期末余额按方向取正数并单独显示「借/贷」列，不显示负数（除非反方向，此时数值取绝对值并翻转方向标签）。
- **凭证状态口径**：默认只统计 `status IN ('audited','posted')`；页面提供「包含未审核」开关，打开后追加 `draft`、`unaudited`。默认值的理由：未审核凭证不应进账。
- **科目范围**：只列 `is_leaf = 1` 且 `is_active = 1` 的科目，按 `code` 升序。上级科目不单独成行，避免与其下级重复计数。
- **金额表示**：`voucher_entries.debit/credit` 与 `vouchers.*_total` 均为**以分为单位的整数 TEXT**。聚合在 Rust 侧用 `i64` 做整数运算，输出前用 `rust_decimal` 的 `Decimal::new(cents, 2)` 转 2 位小数，禁止浮点。
- **分层与接口**：聚合函数放在数据层（`src-tauri/src/db/company.rs` 一侧），只依赖 `rusqlite::Connection`，不依赖 Tauri，便于测试；Tauri 命令只做「取当前公司库 → 调聚合 → 包装返回」；前端通过 `src/ipc.rs` 的封装调用，命令参数沿用 camelCase。
- **筛选条件**：`date_from`、`date_to` 必填（页面默认本年年初 → 今天）；`include_unaudited: bool` 默认 `false`。不做科目编码/名称搜索、不做分页（科目数量级小），首版一次返回全部行。
- **KPI 区**：借方合计、贷方合计、有发生额科目数、期间（显示实际起止日）。
- **不平衡提示**：借贷合计不等时在合计行给出显著警示文案；这是数据完整性信号，不是页面错误，不阻断显示。

## Testing Decisions

- 只测 `src-tauri` 侧的聚合函数（`docs/adr/0001-automated-coverage-boundary.md`）。页面不写自动化测试，由人工按下方验收条件走查。
- **Seam（唯一的测试面）**：数据层聚合函数，入参为 `&Connection` 加一个 plain struct 筛选条件，返回 `Vec<行结构>`。命令层与前端不测。
- 测试用 `db::test_db()` 的内存库（`TODO.md` `Phase 0.0` 提供），直接 `INSERT` 科目、凭证、分录造数，不用 mock。
- 必测场景：
  1. 期间内只有借方发生 → 期末 = 期初 + 借。
  2. 期间外的凭证只进期初，不进本期发生。
  3. `balance_direction = auto` 的 `asset` 科目走借方、`liability` 科目走贷方。
  4. 反方向余额（资产科目出现贷方余额）时方向标签翻转、数值为正。
  5. `draft` 凭证默认排除，`include_unaudited = true` 时计入。
  6. 无发生额的末级科目仍返回一行（本期借贷为 0，期末 = 期初）。
  7. 借贷合计相等与不等两种数据下的合计行数值。
- 期望值必须来自独立字面量（`Decimal::new(123456, 2)`），不得用与被测代码相同的算法重算。

## Acceptance Criteria

> 复核 2026-12-14：聚合口径（期初/发生/期末、状态过滤、末级科目、方向翻转、合计平衡、排序、
> 非法期间）由 `cargo test -p forgefin` 覆盖；标 🖐 的是界面行为，按本清单人工核对。

- [x] 🖐 打开「总账」页不再是 Placeholder，默认期间为「本年 1 月 1 日 → 今天」，并显示实际起止日。
- [x] 每行显示：科目编码、科目名称、期初余额、本期借方、本期贷方、期末余额、余额方向（借/贷）。
- [x] 期末余额 = 期初余额 + 本期借方 − 本期贷方，任取一行手工可验算通过。
- [x] 期初余额只受「期间起始日之前」的已入账分录影响；把起始日提前一个月，原「期初」金额随之变小/变大且等于原期末。
- [x] 只出现末级、启用状态的科目；上级科目不成行。
- [x] 行按科目编码升序排列。
- [x] 余额方向：资产类科目录借方余额，负债/权益/损益类科目录贷方余额；出现反向余额时方向标签翻转且金额显示为正数。
- [x] 默认统计已入账（`audited`/`posted`）凭证；切换「包含未审核」后，`draft`/`unaudited` 凭证金额进入本期发生，切换回来即可还原。
- [x] 底部合计行 = 各科目本期借方之和、本期贷方之和；两者不等时出现明显的「借贷不平衡」提示，等于时不出现。
- [x] 🖐 KPI 显示借方合计、贷方合计、有发生额科目数、期间。
- [x] 🖐 金额一律 2 位小数、右对齐、千分位分隔；不存在浮点尾差（如 `0.30000000000000004`）。
- [x] 🖐 切换公司后数据随之切换，不串公司；切换期间/开关时页面刷新且不残留上一公司的行。
- [x] 期间起止日非法（起始晚于结束）时给出提示，不发请求。
- [x] `cargo fmt` 与 `cargo check` 通过，`cargo test -p forgefin` 通过（`Phase 0.0` 完成后）。

## Out of Scope

- 下钻明细账（Phase 3.3）、科目余额表全量版（3.1）、试算平衡表（3.4）、利润表/资产负债表（3.5/3.6）。
- Excel 导出（3.7）。
- 年度结转、期初余额手工录入、结账锁定期间。
- 多币种折算；本期只按本位币金额汇总。
- 数量金额式科目、辅助核算（项目/客户/部门）维度。
- 科目搜索、排序自定义、列宽记忆、分页。

## Further Notes

- 命名对齐 `CONTEXT.md`：本页叫「总账」，指科目维度的期间汇总；「明细账」指单科目逐笔流水（3.3），不要混用。
- 与 3.1「科目余额表」的边界：3.1 是**全量科目 + 期初/发生/期末**的对外报表形态（可导出、可打印），3.2 是**应用内的日常查阅视图**。若后续两者字段趋于重合，应合并到同一后端聚合函数，只保留一个页面入口——现在不预做抽象。
- 若将来上「年度结转」，本页的期初口径必须重定，届时按 `docs/sdd-quickstart.md` 重走一次 spec。
