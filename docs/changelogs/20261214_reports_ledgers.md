# 报表：总账 + 明细账（MVP-4）

日期：2026-12-14
票：`TODO.md` MVP-4.1 / MVP-4.2（同时关闭 Phase 3.2 / 3.3）
规格：`docs/spec/reporting/general_ledger.md`（既有）、`docs/spec/reporting/detail_ledger.md`（本次新建）

## 背景

MVP-2 之后系统能「数据汇总 → 凭证草稿」，但没有任何地方能验算这些凭证对不对：
凭证列表只能一张张翻，看不到「某个科目这个月净动了多少、动在哪几笔」。
`financial/general_ledger.rs` 一直是 Placeholder，`明细账` 路由也是 Placeholder。

总账的规格早就写好（2026-11-04），明细账没有规格——按 SDD 先补 spec 再实现。

## 口径（两块必须一致）

- **期初 = 期间起始日之前全部计入分录的净发生（借 − 贷）**，不引入期初余额表、不要求先结账；
- 本期借 / 本期贷 = 期间内分录合计；
- 期末 = 期初 + 本期借 − 本期贷（内部一律用「借正贷负」的净额 `i64` 计算）；
- 默认只统计 `audited` / `posted`，页面可切换「包含未审核」；
- 只列**末级且启用**科目，按科目编码升序（上级科目会与下级重复计数）；
- 余额方向：净额正 → 借、负 → 贷；恰好为零时按科目 `balance_direction`（`auto` 时按类别推导）；
  反方向余额方向标签翻转、金额仍显示为正数；
- 金额是「分」的整数 `i64`，展示层转 2 位小数 + 千分位，全程不碰浮点。

## 改动

### 数据层 `src-tauri/src/db/reports.rs`（新文件）

- `LedgerQuery { date_from, date_to, include_unaudited }` + `validate_query`（起止必填、起始不晚于结束）；
- `general_ledger(conn, &query) -> LedgerReport`：一条 SQL 扫三个数（期间前净额 / 期间借 / 期间贷），
  状态过滤放在 `LEFT JOIN vouchers ... AND v.status IN (...)` 里，被排除的凭证让 `v` 为空、
  `CASE` 返回 `NULL`、`SUM` 自动忽略——`draft` 凭证不会污染期初；
- `detail_ledger(conn, &query, &account_code) -> DetailLedgerReport`：校验末级/启用/存在 →
  算期初 → 按 `voucher_date, voucher_no, line_no` 取本期分录 → 逐笔累加余额；
  分录摘要为空时退回凭证摘要（`COALESCE(NULLIF(TRIM(e.summary),''), v.summary)`）；
- 合计与 `balanced`（借贷是否相等）由聚合结果直接给出，不另算。

测试 15 条（总账 9 + 明细账 6），全部用 `db::test_db()` 造数，断言用独立字面量
（如 `70_000` 表示 700.00 元），不用被测算法重算。

### 命令层 `src-tauri/src/commands/report.rs`（新文件）

`general_ledger_cmd(query)` / `detail_ledger_cmd(query, accountCode)`，只做「取当前公司库 → 调聚合」。

### 前端

- `src/format.rs`（新）：`format_cents`（千分位 + 2 位）、`side_label`（借/贷）+ 2 条测试；
- `src/ipc.rs`：`LedgerQuery` / `LedgerRow` / `LedgerTotals` / `LedgerReport` /
  `DetailLedgerRow` / `DetailLedgerReport` 与两个调用封装；
- `src/pages/financial/general_ledger.rs`：替换 Placeholder —— 期间 + 「包含未审核」+ 查询，
  KPI（借方合计 / 贷方合计 / 有发生额科目数 / 期间），不平衡时红条提示差额，
  表格带合计行与「平衡 / 不平衡」标记；
- `src/pages/financial/detail_ledger.rs`（新）：科目下拉只列末级启用科目，期间 + 开关 + 查询，
  表头显示「期初 借 X」，行内逐笔余额，表尾本期合计与期末；未选科目时给提示而不是空白表格；
- `src/app.rs`：`DetailedLedger` 路由从 Placeholder 换成真实页面。

## 与规格的偏差 / 需要人工走查的地方

- 明细账「超过 5000 行提示缩小期间」未实现（当前数据量远低于此；规格里写在实现决策，
  没有进验收条件，这里明确记为未做）。
- 界面行为（默认期间、KPI、切换公司不串数据、表格格式化）自动化测不到，已标 🖐 待人工走查。

## 验证

```sh
cargo fmt                # 通过
cargo check --workspace  # 通过，warning 23（与改动前一致，无新增）
cargo test -p forgefin   # 145 passed / 0 failed / 3 ignored
```
