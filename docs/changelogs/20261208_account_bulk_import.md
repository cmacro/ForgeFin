# 科目批量导入（粘贴金蝶科目表）

日期：2026-12-08 ｜ 票：`TODO.md` `MVP-2.0a` / `MVP-2.0b` ｜ 规格：`docs/spec/master-data/account_bulk_import.md`

## 为什么做

做账人的科目表已在金蝶成型（百余条、带层级）。迁到 ForgeFin 若靠页面一条条建，
光建科目就要一下午且极易错层级；而「出凭证」（MVP-2.1）必须先有科目表和末级标记。

金蝶能导出科目表，粘贴即可拿到 Unicode 文本 —— 因此**不解析 xlsx、不处理 GBK**，
用「粘贴 → 预览 → 确认」三步完成迁移。

## 交付内容

### 数据层 `src-tauri/src/db/account_import.rs`

| 函数 | 作用 |
|---|---|
| `parse_account_lines(text) -> Vec<ParsedAccountRow>` | 纯解析，不触库；支持 Tab / 逗号（含全角）/ 连续空格；忽略空行；非法行保留并带 `error` |
| `import_accounts(conn, rows) -> AccountImportReport` | 单事务写入：只新增不覆盖、前缀推断父级、末级标记重算；返回 `added / skipped / failed` |

要点：

- **编码规则**：只允许数字与小数点（金蝶风格 `6602.03` 可导入）。
- **类别/方向**在行尾识别（最多剥两个词），兼容「资产类 / 损益类 / 借 / 贷 / auto」；
  单词名称（如科目名恰好叫「成本」）不会被误判成类别。
- **层级**：在「库内已有 ∪ 本批已接受」里找最长前缀（≥ 4 位）作为父级；
  父级先写，避免外键失败；成为父级的科目 `is_leaf` 置 0。
- **重复**：库内已有或批内重复的编码一律 `skipped`，既有科目**不被覆盖**。
- **失败隔离**：非法行进 `failed`（带行号与原因），其余行照常写入；数据库错误整体回滚。

### 命令层 `src-tauri/src/commands/account.rs`

- `preview_account_import_cmd(text)` — 只解析，供界面预览。
- `import_accounts_cmd(text)` — 解析 + 写入当前公司库，`text` 参数名与前端 JSON 键一致。

### 界面 `src/pages/financial/accounts.rs`

科目管理页 action-bar 新增「批量导入」：

1. 粘贴框（占位符给三行金蝶风格示例）。
2. 「预览」→ 表格逐行回显 编码 / 名称 / 类别 / 方向 / 校验结果。
3. 「确认导入」→ 显示 `已新增 N · 跳过 M · 失败 K`，失败行列出原因与原文；导入后科目树自动刷新。
4. 全部行非法时确认按钮禁用；进行中按钮文案切换为「处理中…」。

## 验证

| 命令 | 结果 |
|---|---|
| `cargo fmt` | 通过 |
| `cargo check --workspace --all-targets` | 通过（warning 数与改动前一致） |
| `cargo check -p forgefin-ui --target wasm32-unknown-unknown` | 通过 |
| `cargo test -p forgefin` | **44 passed / 0 failed / 2 ignored**（新增 9 个用例） |

新增用例（`db/account_import.rs`，全部走 `db::test_db()` 内存库）：

1. Tab / 逗号 / 空格三种分隔符解析结果一致。
2. 缺类别缺方向 → `asset` / `auto`。
3. 单词名称「成本」不被当成类别。
4. `100101` 挂到 `1001` 下且父级末级标记变 0。
5. 既有科目成为父级时也重算末级标记。
6. 已存在编码跳过且名称不被覆盖。
7. 批内重复编码只写第一条。
8. 非法行进 `failed`，其余行照常写入。
9. 空文本不报错、不写库。

## 未做（按 spec 的 Out of Scope）

- 直接解析 `.xlsx`；覆盖更新已有科目；批量删除/停用；科目期初余额导入；辅助核算/外币/数量金额属性；列映射 UI。

## 下一步

`MVP-2.1` 出凭证核心：按 `docs/spec/voucher/summary_to_voucher.md` 建
`project_account_maps` / `voucher_generation_settings` 两张表，先写失败测试再实现
`preview_summary_vouchers` 与 `generate_summary_vouchers`。
