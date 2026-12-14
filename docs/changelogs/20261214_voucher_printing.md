# 凭证打印：A4 两张一页 + 半区分叠 + 打印记录

日期：2026-12-14
票：`TODO.md` MVP-3.1 – MVP-3.6（同时关闭 `1.7` 凭证打印）
规格：`docs/spec/voucher/voucher_printing.md`
术语：`CONTEXT.md`「两张一页 / 半区分叠 / 打印批 / 打印记录」

## 背景

真实工作流程（2026-12-14 对齐）：**A4 一页打两张凭证 → 裁刀裁成上下两张 → 按顺序装订**。
80g 纸手工裁切的量不能大。原来只有对页面调 `window.print()`，打出来是界面截图，
没有凭证框、借贷合计、签名位——不是"不够漂亮"，是纸质档案不合法。

用户当场给出的关键约束，直接决定了设计：

- 单联（只归档一份）
- 金额印阿拉伯数字，**大小写由配置**
- 签名位（制单/审核/记账/出纳/主管）**由配置**
- 一次 PDF 生成（不接管系统打印对话框）
- 记录打印次数，重打前提示

## 关键设计：半区分叠（这是功能，不是排版细节）

设本批 N 张、`half = ceil(N/2)`：

```
第 k 张 A4：上半 = 第 k 张凭证    下半 = 第 k + half 张凭证（超出则留空）
```

裁开后上叠 = `1..half`（连续）、下叠 = `half+1..N`（连续），
**下叠整叠垫到上叠下面就是完整顺序，零洗牌**。对照「顺序流（上 1,3,5 / 下 2,4,6）」——
那个方案裁开必须交错整理，越厚越容易乱。

N = 5 的例子写进了测试：`A4#1: 1/4`、`A4#2: 2/5`、`A4#3: 3/空`。

## 本次改动

### 纯逻辑 `src-tauri/src/voucher_print/mod.rs`

- `imposition(total) -> Vec<PrintSheet>`：上面的分叠规则；
- `batch_ranges(total, batch_size)`：默认 40 张/批（= 20 张 A4），0 归一化为 1；
- `PrintSettings`：`amount_mode`（plain / uppercase / both）+ 5 个签名位开关 + `batch_size`；
  `signature_slots()` 按固定顺序（制单 / 审核 / 记账 / 出纳 / 主管）输出启用项；
  `validate()` 拒非法金额方式与越界批量。

测试 11 + 4 条：N = 1/2/3/4/5/40/41 的上下半编号，加上 1..=60 的不变量
（两叠各自连续、合起来恰好是 0..N 的一次排列、张数 = ceil(N/2)）。

### 数据层 `src-tauri/src/voucher_print/store.rs`

新表（`db/schema.rs`）：`voucher_print_settings`（单行）、`voucher_print_batches`、`voucher_print_logs`
（批次删除级联删记录，`voucher_id` 不设外键——凭证被删了历史打印记录仍要留痕）。

- `load_settings` / `save_settings`（读不写库，非法设置不落库）；
- `record_batch`（批次头 + 逐张记录，同一事务）；
- `print_counts`（批量查次数，没打过的不出现在结果里）；
- `load_print_batch`：按期间/状态取数 → 按 `(voucher_date, voucher_no)` 升序 →
  切批 → 载入分录（金额文本解析为分）→ 算重打清单与 A4 张数；空期间返回空计划而不是报错。

测试 11 + 5 条，含 41 张切两批（40 + 1）、越界批次报错、重打清单、状态过滤。

### 金额大写 `src-tauri/src/money.rs`

`yuan_to_uppercase(cents)`：`0`→零元整；有角无分→「…角整」；有分→「…角…分」；
元位为零有分→「零元零伍分」；负数加「负」；支持万/亿分组与「壹佰万零壹佰元」式补零。
17 个参数化边界值。

### PDF 排版 `src-tauri/src/voucher_print/pdf.rs`

- A4 纵向 210×297，每页上下各一张凭证框（194×132.5），中线虚线 + 两端裁切刻度；
- 框内：标题、凭证号（右对齐）、日期、附单据张数、上半/下半标记、分录表（摘要/编码/名称/借/贷，
  行高 7mm，**最多 8 行**）、合计行、金额（数字 + 可选大写）、按配置的签名位；
- 分录 > 8 行或借贷不平的凭证**不进 PDF**，进 `errors` 带原因（不截断、不跨页、不缩字号）；
- 字体探测链：`FORGEFIN_PDF_FONT` → Windows(`simfang/simhei/simkai/msyh`) →
  macOS(`Songti/PingFang`) → Linux(`DroidSansFallback/NotoSansCJK/wqy`)；找不到就报错，
  文案指明设置 `FORGEFIN_PDF_FONT`，绝不生成乱码 PDF；
- **中英混排回退**：中文字体缺 ASCII 字形时（Linux 的 `DroidSansFallback` 就没有），
  数字/日期/连字符逐段改用内置 Helvetica，否则金额会印成一排方框。

测试 10 条：3 张凭证 2 页且第 1 页 = 0001/0003、第 2 页 = 0002（半区分叠）、
大写开关、签名位开关、9 行分录被拒但其余照打、借贷不平被拒且报金额、空批次、
金额千分位、字体解析、缺字体的可操作错误、ASCII 回退。

### 命令层 `src-tauri/src/commands/voucher_print.rs`

`preview_print_batch_cmd`（只算不写：本批张数 / A4 张数 / 重打清单）、
`print_vouchers_pdf_cmd`（生成 → 落盘 → 只给真正进了 PDF 的凭证记次数 → 返回结构化报告）、
`load_print_settings_cmd` / `save_print_settings_cmd`、
`pick_print_pdf_path_cmd`（系统「另存为」）、`open_pdf_cmd`（交给系统查看器打印）。

### 界面 `src/components/voucher/print_modal.rs` + 凭证页工具栏

凭证管理页「批量打印」→ 弹窗：期间 + 状态 + 打印设置（金额方式 / 每批张数 / 5 个签名位）→
「预检」显示「本批 N 张凭证 = M 张 A4（第 i / j 批，期间内共 K 张）」→
已打印过的凭证逐条列出并要求勾「确认重打」→ 生成后报告路径/张数/页数/失败清单/重打张数，
一键「打开 PDF」，并提示「A4、缩放 100%、页边距无；裁开后下叠垫到上叠下面」。

## 已知限制（写在这里，不藏）

1. **字体子集化没开**：`printpdf` 的 `subset_fonts` 需要 `text_layout` 特性，
   而该特性的依赖 `azul-layout 0.0.22` 要求尚未发布的 `lru 0.18.2`（crates.io 只有 0.18.0），
   装不上。当前整字体嵌入：一页 A4 约 1 MB，40 张一批约 2 MB。
2. **PDF 文本复制/搜索可能乱码**：保存后再解析出来的 ASCII 段落无法正确反向映射
   （`/ToUnicode` 与字体子集化同源问题）。印刷与视觉不受影响；版面断言因此在
   内存文档上做（`extract_text`），落盘字节另断言「能被解析且页数一致」。
3. **未做套打**：不预印凭证纸的固定坐标对位，只保证普通白纸裁切版式。
4. **macOS 字体**：只列了 `Songti.ttc` / `PingFang.ttc`，未在真机验证。

## 手工目检

生成样例后栅格化看版式（不是靠想象）：

```sh
cargo test -p forgefin --lib sample_pdf -- --ignored --nocapture
gs -dNOPAUSE -dBATCH -sDEVICE=png16m -r110 -sOutputFile=/tmp/page%d.png /tmp/forgefin_vouchers_sample.pdf
```

三轮目检修掉的真问题：
1. 表格线画出凭证框外（半张纸几何算错：`HALF_H/2` 当成框高）；
2. 除标题外全部文字消失（绘图指令插在 `BT/ET` 中间，把文本对象截断了）；
3. 金额与日期印成一排方框（字体没有 ASCII 字形）。

## 验证

```sh
cargo fmt                # 通过
cargo check --workspace  # 通过，warning 23（与改动前一致，无新增）
cargo test -p forgefin   # 130 passed / 0 failed / 3 ignored
```

3 个 ignored：`0.0.6`、`0.0.7`（既有缺陷）+ `sample_pdf`（手动目检用）。
