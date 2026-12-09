# 出凭证核心：数据汇总 → 凭证草稿（数据层）

日期：2026-12-08 ｜ 票：`TODO.md` `MVP-2.1`（+ `2.2` / `2.3` 部分）｜ 规格：`docs/spec/voucher/summary_to_voucher.md`

## 为什么做

做账人当前每周把银行流水、工行订单、微信备注合并成 Excel「数据汇总」，再**照汇总逐笔抄进金蝶**。
抄录不产生任何判断价值，却是最耗时、最易错的一步（金额抄错、借贷抄反、手续费漏拆）。

数据汇总和一键导入的科目表已在系统里，缺的就是这一步：把汇总行按规则变成本系统的凭证草稿。

## 交付内容

### 1. 两张新表（`src-tauri/src/db/schema.rs` 的 `init_company`）

```sql
project_account_maps(direction, project, account_id, account_code, account_name, updated_at,
                     UNIQUE(direction, project))
voucher_generation_settings(id CHECK(id = 1), cash_account_*, fee_account_*, updated_at)
```

沿用现有 `CREATE TABLE IF NOT EXISTS` 风格，老库打开时自动补表，无需迁移脚本。

### 2. 金额换算 `src-tauri/src/money.rs`

`yuan_text_to_cents(&str) -> Result<i64, String>`：

- 空串 → 0（数据汇总的金额列缺省就是空/`0`）；
- 容忍千分位逗号（`2,005.30`）；
- **超过 2 位小数直接报错**，不四舍五入——静默改金额比报错危险得多。

### 3. 出凭证数据层 `src-tauri/src/db/voucher_generation.rs`

| 函数 | 作用 |
|---|---|
| `save_generation_settings(conn, cash_code, fee_code)` | 保存公司级收付款科目 / 手续费科目（只接受末级、启用科目） |
| `upsert_project_account_map(conn, direction, project, code)` | 记住「项目 → 科目」映射（同样只接受末级） |
| `preview_summary_vouchers(conn, &request)` | 只读：这段时间会生成哪些凭证、哪些项目没映射 |
| `generate_summary_vouchers(conn, &request, &operator)` | 批量生成 `draft` 凭证并回填 `data_summaries.voucher_id` |

记账规则（与规格一致）：

- **一行汇总 = 一张凭证**；日期取汇总日期；类型「记账」；摘要取「事由」（空则「项目 日期」）。
- **收入行**：借实收、借手续费（>0 时）、贷收入科目 = 实收 + 手续费。
- **支出行**：借费用/成本 + 贷付款科目；`fee > 0` 时再补一对手续费分录。
- **未映射项目**：该行不生成，进 `unmapped` 汇总，其余行照常生成。
- **3 位小数**：该行进 `errors`，不写库，其余行不受影响。
- **支付金额对不上**：仍按「实收 + 手续费」生成（保持平衡），进 `warnings` 提示人工核对——
  不臆造「差额待查」科目（规格已同步改这一条）。
- **幂等**：已有 `voucher_id` 的行默认 `skipped`，重复点生成不会产生第二张凭证。

### 4. 命令层 `src-tauri/src/commands/voucher_generation.rs`（4 条，已注册）

`preview_summary_vouchers_cmd` / `generate_summary_vouchers_cmd` /
`save_voucher_generation_settings_cmd` / `upsert_project_account_map_cmd`。
制单人从当前会话取；全部经 `with_company_conn` 走当前公司库。

## 验证

| 命令 | 结果 |
|---|---|
| `cargo fmt` | 通过 |
| `cargo check -p forgefin` | 通过，**无新增 warning**（模块被命令层引用后 dead_code 归零） |
| `cargo test -p forgefin` | **62 passed / 0 failed / 2 ignored**（新增 18 个用例：money 9 + 出凭证 9） |

出凭证 9 个用例（全部 `db::test_db()` 真 SQL，金额断言用独立字面量分）：

1. 收入含手续费 → 3 条分录，`200029 / 501 / 200530`，平衡。
2. 收入无手续费 → 2 条分录。
3. 支出 → 2 条分录（`243251`）。
4. 支出带手续费 → 4 条分录，平衡。
5. 未映射项目 → 不生成但计入 `unmapped`，已映射行照常生成。
6. 3 位小数 → 该行进 `errors`，另一行仍生成成功。
7. 支付金额对不上 → 进 `warnings` 且凭证平衡。
8. 非末级科目 → 保存映射时拒绝（错误含「末级」）。
9. 未配置出凭证设置 → 可读错误（指向设置）。

## 未做（下一步）

- `MVP-2.2` 剩余：`force_regenerate`（只删 `draft`，已审核凭证拒绝）。
- `MVP-2.3` 剩余：100 行批量「凭证号连续 + 1 秒内」测试。
- `MVP-2.4` 生成界面（数据汇总页「按期间预览生成」→ 确认 → 结果报告）。
- `MVP-2.5` 映射维护与就地新增科目（未映射项目当场面选科目 + 勾「记住这条」）。

## 一个已知取舍

`generate_summary_vouchers` 复用 `company::create_voucher`（它自带借贷平衡校验），因此每张凭证
的写入不是跨表事务：极端情况下「凭证已写入、`voucher_id` 回填失败」会留下未回填的凭证，
并进入 `errors`。MVP 阶段接受此取舍——回填失败会在报告里显式暴露，且下次生成该行会再报一次，
不会被静默吞掉；等 `MVP-2.2` 做 `force_regenerate` 时一并改成单行事务。

---

## 追加（同日）：幂等与重生成 + 编号与性能（`MVP-2.2` / `MVP-2.3`）

### 1. `force_regenerate`：只删草稿，审核过的绝不碰

`SummaryVoucherRequest` 增加 `force_regenerate: bool`（`#[serde(default)]`，老前端不传即 false）。
生成时对已有 `voucher_id` 的行：

| 旧凭证状态 | 行为 |
|---|---|
| 未传 `force_regenerate` | 进 `skipped`（幂等，重复点不产生第二张） |
| `draft` | 删旧 + 建新 + 回填，同一个事务 |
| `audited` / `posted` / 其它 | 进 `errors`「状态为「audited」，已审核/已记账不可重新生成」，**原凭证保留** |
| 凭证已不存在（悬空引用） | 按未生成处理，直接重生成 |

### 2. 单行事务：清掉上一轮记录的取舍

每行的「删旧草稿 → 建新凭证 → 回填 `data_summaries.voucher_id`」现在在**同一个事务**里，
失败整体回滚并在 `errors` 里给出原因——不会再出现「凭证写进去了但汇总没回填」的中间态。

### 3. 凭证取号：`COUNT + 1` → `MAX(序号) + 1`

这是本轮唯一一处**影响全应用**的改动：`db::company::next_voucher_no` 原来用
`COUNT(*) + 1` 生成 `记-YYYY-MM-NNNN`。一旦删除草稿（`force_regenerate` 就会删），
序号会留下空号，`COUNT + 1` 就会撞回已存在的号，`UNIQUE(voucher_no)` 直接失败。

改为 `MAX(CAST(substr(voucher_no, <序号起始位>) AS INTEGER)) + 1`：

- 删除中间某张也不会撞号；空号不再被复用（凭证号连续、可审计）。
- 序号起始位用 `like.chars().count()` 计算（SQLite `substr` 按字符计数，中文前缀安全）。
- `commands/raw.rs` 里那份重复实现 `next_voucher_no_in_tx` 改为直接委托，避免两套规则漂移。

### 4. 与旧行为的差异（需知晓）

以前删掉最后一张草稿后，下一张会复用同一个号；现在会继续往后走。
对账面上「凭证号是否必须连号」有要求时，新行为更安全。

## 验证（追加部分）

| 命令 | 结果 |
|---|---|
| `cargo fmt` | 通过 |
| `cargo check -p forgefin` | 通过，warning 数与基线一致（7 条既有 warning，无新增） |
| `cargo check -p forgefin-ui --target wasm32-unknown-unknown` | 通过 |
| `cargo test -p forgefin` | **65 passed / 0 failed / 2 ignored**（本轮 +3 用例） |

新增 3 个用例：

1. `force_regenerate_replaces_existing_draft` — 旧草稿被删、只剩一张、汇总回填新凭证。
2. `force_regenerate_refuses_audited_voucher` — 已审核凭证保留、`errors` 说明原因、汇总仍指向原凭证。
3. `hundred_rows_generate_with_continuous_numbers_within_a_second` — 100 行 → 100 张，
   编号 `记-2026-05-0001` … `记-2026-05-0100`、无重复、耗时 < 1 秒。

## 剩余

- `MVP-2.4` 生成界面（数据汇总页：按期间预览 → 确认 → 结果报告 → 点开凭证）。
- `MVP-2.5` 映射维护 + 就地新增科目。
