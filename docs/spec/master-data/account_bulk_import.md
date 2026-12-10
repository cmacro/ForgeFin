# 科目批量导入（粘贴金蝶科目表）

> 状态：draft ｜ 2026-12-08 ｜ 业务块：基础资料 ｜ 票：`TODO.md` MVP-2.0
> 本文是该功能的**唯一验收权威**。

## Problem Statement

做账人现在用金蝶，科目表（100+ 条，含层级）已经成型。迁到 ForgeFin 时如果靠页面一条条新建，
光是建科目就要一下午，而且极易录错层级（金蝶的 `100101` 属于 `1001`）。而「出凭证」必须先有科目表，
且必须知道哪些是末级科目。

金蝶可以导出科目表，粘贴到任何地方都是 Unicode 文本，因此不需要 xlsx 解析器，也不需要处理 GBK。

## Solution

在科目管理页提供「批量导入」：把金蝶导出的科目表**粘贴**进文本框 → 预览（新增/跳过/失败）→ 确认写入。
只新增、不覆盖；层级由编码前缀自动推断；末级标记自动重算。

## User Stories

1. As an accountant, I want to paste the whole 科目表 at once, so that I do not create 100 accounts by hand.
2. As an accountant, I want to see what will be added / skipped / rejected **before** anything is written, so that a bad paste cannot corrupt the chart of accounts.
3. As an accountant, I want `100101` to become a child of `1001` automatically, so that my 科目树 matches 金蝶.
4. As an accountant, I want existing codes never overwritten, so that a re-paste is harmless.
5. As an accountant, I want a parent account to stop being 末级 once it has children, so that 凭证 only picks 末级科目.

## Implementation Decisions

- **两种入口**：`粘贴`（默认）与 `从文件导入（.tsv / .csv / .txt）`。
  - 文件入口只做「读成文本 + 编码校验」，之后与粘贴走**同一个解析器**，不产生第二条路径。
  - **只接受 UTF-8**（含 BOM 自动剥离）；UTF-16 或 GBK 直接报错并给出处置办法（另存为 UTF-8），
    不接受「猜编码」——按错误编码解码会得到乱码科目名，比报错危险。
  - 体积上限 5 MB（真实科目表几百行，远超即异常）。
- **输入列**：每行 `编码` + `名称` 必填，`类别` + `方向` 可选；分隔符接受 Tab / 逗号 / 连续空格；忽略空行与首尾空白。
  - 类别取值映射到 `accounts.account_type`：`资产→asset`、`负债→liability`、`权益/所有者权益→equity`、`损益/成本→profit_loss`、`成本→cost`。
  - 方向映射到 `balance_direction`：`借→debit`、`贷→credit`、缺省 `auto`。
- **兼容金蝶「科目余额表」整行粘贴**（真实格式，见 `tests/sample_data/accounts/`）：
  - 金蝶导出首列是「期间」，因此**编码从前三个字段里找**（只含数字与小数点、≥4 位的那个），名称取编码之后的连续字段；
  - 遇到**金额列即停**，金额不会混进名称；
  - **表头与合计行自动跳过**（命中 `期间 / 科目代码 / 科目名称 / 合计 / 小计 / 总计 / 币别` 等固定词），
    不计入失败；其余非法行仍然报错。
- **类别缺省时按编码首位推断**（金蝶科目余额表不带类别列）：`1→asset`、`2→liability`、`3→equity`、
  `4→cost`（企业会计准则）、`5→profit_loss`（小企业会计准则）、`6→profit_loss`；无法识别时退回 `asset`。
- **层级推断**：对编码 `C`，在**已存在**（含本批已接受）的编码里找最长前缀 `P`（`P` 是 `C` 的真前缀且长度 ≥ 4），命中的即为父级；无命中则为顶级科目。
- **末级重算**：某科目一旦成为父级，`is_leaf = 0`；被导入科目默认 `is_leaf = 1`。父级变动后在同一次写入里重算。
- **重复处理**：库里已存在同一 `code` → 跳过（计 `skipped`），**不覆盖**名称/类别/方向；同一批文本里第二次出现同一 `code` → 也跳过。
- **失败**：编码为空、编码含数字与小数点以外的字符、名称为空 → 该行计入 `failed` 并带行号与原因；其余行照常导入。
  编码允许小数点（金蝶常见 `6602.03` 这类格式）。
- **写入粒度**：单事务；任一行数据库错误整体回滚并返回错误（不留下半张科目表）。
- **接口分层**：纯解析 `parse_account_lines(text) -> Vec<ParsedAccountRow>`（无 IO）、写入
  `import_accounts(conn, rows) -> AccountImportReport`（只依赖 `rusqlite::Connection`）放在数据层；
  Tauri 命令只做「取当前公司库 → 调这两个函数 → 包装返回」。
- **不做金额**：科目表不带余额；期初余额口径见 `docs/spec/reporting/general_ledger.md`。

## Testing Decisions

- 只测 `src-tauri` 数据层（`docs/adr/0001-automated-coverage-boundary.md`），用 `db::test_db()` 造数，不 mock。
- **Seam**：`parse_account_lines` 与 `import_accounts`。
- 必测场景：
  1. Tab / 逗号 / 空格三种分隔符解析出同样的行。
  1b. 金蝶整行粘贴（`9 / 1001 / 库存现金 / 672784.71 / …`）解析出正确的编码与名称，金额不进名称。
  1c. 表头行与「合   计」行静默跳过，不计失败。
  1d. 真实脱敏样表（86 个科目）导入后：全部新增、零失败、层级与类别正确。
  2. 缺类别缺方向 → 默认 `asset` / `auto`。
  3. `100101` 在 `1001` 存在时挂到 `1001` 下，且 `1001.is_leaf` 变为 0。
  4. 库中已有 `1001` 时再次导入 `1001` → `skipped`，名称保持不变。
  5. 批内重复编码 → 第二次 `skipped`。
  6. 非法行（空编码 / 含字母的编码 / 空名称）→ `failed` 带行号，其余行仍写入。
  7. 空文本 → 0 新增 0 失败（不报错）。

## Acceptance Criteria

- [ ] 科目管理页有「批量导入」，粘贴 ≥1 行 `编码 名称` 即可解析，无需选择文件。
- [ ] 预览列出新增 N 条 / 跳过 M 条（编码已存在）/ 失败 K 条（含行号与原因）。
- [ ] 确认后只写入通过校验且库中不存在的编码；已存在科目**不被覆盖**。
- [ ] `100101` 在 `1001` 存在时自动挂为其子级，且 `1001` 的末级标记变为非末级。
- [ ] 三种分隔符（Tab / 逗号 / 连续空格）都能正确解析；空行与首尾空白被忽略。
- [ ] 缺类别/缺方向时落库为 `asset` / `auto`。
- [ ] 导入后科目树与凭证录入的科目选择器立即可见，且按编码升序。
- [ ] 编码只允许数字与小数点（`1001` 与金蝶风格的 `6602.03` 都能导入）。
- [ ] 可直接粘贴金蝶「科目余额表」整行（首列是期间、后面跟金额列），表头与合计行自动跳过。
- [ ] 未提供类别时按编码首位推断（`1`→资产、`2`→负债、`3`→权益、`5`/`6`→损益、`4`→成本）。
- [ ] 真实脱敏样表 `tests/sample_data/accounts/202609_kingdee_accounts.tsv`（86 个科目）一次导入成功、零失败。
- [ ] 「从文件导入」能选中 `.tsv`/`.csv`/`.txt`，读入后自动预览，界面显示已载入的文件名。
- [ ] 非 UTF-8（GBK/UTF-16）文件报错并提示「另存为 UTF-8」，不写入任何数据。
- [ ] 超过 5 MB 的文件被拒绝。
- [ ] 文件里的 BOM 被剥离（首行表头不会被解析成带 BOM 的非法编码）。
- [ ] 空文本、全是空行时给出提示且不写库，不报错。
- [ ] 一次导入 100 条科目在 1 秒内完成（单事务）。
- [ ] `cargo fmt` / `cargo check` / `cargo test -p forgefin` 通过。

## Out of Scope

- 直接解析 `.xlsx` / `.xls`（用户从 Excel 复制粘贴即可）。
- 覆盖更新已有科目（名称、类别、方向）、批量删除、批量停用。
- 科目期初余额导入（见 `general_ledger` 的期初口径决定）。
- 金蝶特有的辅助核算、外币、数量金额式科目属性。
- 自动识别金蝶导出的表头字段名（按列序 + 可选表头，不做列映射 UI）。
