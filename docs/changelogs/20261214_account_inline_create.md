# 出凭证：未映射项目就地新增科目（MVP-2.5 收尾）

日期：2026-12-14
票：`TODO.md` MVP-2.5（阻塞于 MVP-2.4）
规格：`docs/spec/voucher/summary_to_voucher.md`

## 背景

MVP-2.4 交付后，「按期间出凭证」能预览、能生成、未映射项目能当场选科目并保存映射。
最后一个卡点：**要用的科目不存在时，必须离开生成页 → 打开科目管理 → 新建 → 回来重新预览**，
一次真实录入里出现 3～5 个新科目就要来回 3～5 趟。

## 本次改动

### 数据层（`src-tauri/src/db/company.rs`）

`create_account` 补两条校验，避免就地新建成为「随手灌脏科目」的入口：

- 编码 / 名称去空白后不得为空，错误文案分别指明「科目编码不能为空」「科目名称不能为空」；
- 编码重复时先查后插，返回「科目编码 560203 已存在，请换一个编码」，
  不再把 `UNIQUE constraint failed: accounts.code` 直接抛给用户；
- 写入使用 trim 后的编码与名称。

无父科目新建沿用原行为：`is_leaf = 1`、`is_active = 1`，即新增科目当场可记账。

### 界面（`src/components/voucher/generation_modal.rs`）

预览的「未映射项目」区，每个项目行增加「新增科目」：

- 展开一行内联表单：科目编码 / 科目名称 / 科目类别（资产·负债·权益·成本·损益）/ 余额方向（自动·借·贷）；
- 默认值按项目方向带出（收入 → 损益 + 贷，支出 → 损益 + 借），可改；
- 「创建并选用」→ 调 `create_account_cmd` → 重新拉取末级科目 → 新科目立刻出现在下拉并自动选中；
  随后照旧点「保存映射并重新预览」把映射写进公司映射表；
- 下拉框改为受控（`prop:value` 绑定已选科目），新建后不会显示回「选择科目…」；
- 末级科目加载逻辑抽成 `reload_leaf_accounts`，开关弹窗与新建科目后共用一份。

创建期间按钮禁用（`创建中…`），错误复用弹窗内的错误条。

### 测试（`cargo test -p forgefin`：72 → 76）

- `db::company::tests::create_account_rejects_blank_code_or_name`
- `db::company::tests::create_account_reports_duplicate_code_instead_of_raw_sql_error`
- `db::company::tests::created_account_without_parent_is_leaf_and_active`
- `db::voucher_generation::tests::newly_created_account_is_usable_as_mapping_immediately`
  —— 先预览出「未映射 ×1」，再用 `company::create_account` 建 `560203`、存映射、重新预览，
  断言 2 条分录且平衡金额 `38050`（独立字面量，不用被测算法重算）。

后两条先红后绿：空白编码/重复编码的两条在实现校验前确实失败。

## 文档同步

- `docs/spec/voucher/summary_to_voucher.md`：17 条验收条件逐条勾选；标 🖐 的是界面行为，
  仍需做账人按清单人工核对（走查记录在 `docs/logs/mvp_work_log.md`）。
- `TODO.md`：`MVP-2.5` 置 `[x]`；概览表测试数 35 → 76、最近对账改为 2026-12-14；
  `1.6` 复核后置 `[x]`（审核/反审核本来就是同一个命令按状态切换，此前记的「反审核后端命令缺失」已过期）。

## 刻意不做

- 不在收付款/手续费科目下拉里也加「新增科目」——那两个科目是公司级设置，一年改不了几次，
  加了反而把弹窗撑长；
- 不做「新建科目 + 自动存映射」的一步操作：映射是公司级业务规则，让财务看一眼再点保存更可控；
- 不做上级科目选择：就地新增只建一级末级科目，要挂层级请去科目管理页。

## 验证

```sh
cargo fmt       # 通过
cargo check     # 通过，warning 数量 23（与改动前一致，无新增）
cargo test -p forgefin   # 76 passed / 0 failed / 2 ignored
```
