# 凭证打印（PDF 两张一页 + 半区分叠）

> 状态：已交付（2026-12-14）｜ 2026-12-14 ｜ 业务块：凭证 ｜ 票：`TODO.md` MVP-3.1 – MVP-3.6
> 本文是该功能的**唯一验收权威**。术语见 `CONTEXT.md`（两张一页 / 半区分叠 / 打印批 / 打印记录）。
> 前置：`docs/spec/voucher/summary_to_voucher.md`（要有凭证草稿可打）、`docs/spec/master-data/account_bulk_import.md`（科目名要有）。

## Problem Statement

做账人每个月末要把当月凭证打成纸质档案：**A4 一页打两张凭证，裁刀裁成上下两张，再按顺序装订**。
现在的系统只能对当前页面调 `window.print()`，打出来是界面截图——没有凭证框、没有借贷合计栏、
没有制单/审核签名位，裁开就散。这不是"打印不够漂亮"，是**纸质档案不合法**。

真实约束（2026-12-14 对齐）：

- 单联（只归档一份），不搞多联复写；
- 金额印阿拉伯数字，大小写由配置决定；
- 签名位由配置决定（制单 / 审核 / 记账 / 出纳 / 主管，哪些要印）；
- 80g 纸**手工裁切量不能大**，所以一次别让人切 100 张；
- 裁完要能按顺序装订，**因此打印顺序必须预先排好**——这不是排版细节，是功能本身。

## Solution

在凭证管理页给出「批量打印」：选期间 + 状态 → 系统按「半区分叠」排好版 →
生成一个 PDF（A4 纵向，每页上下两张凭证，中线带裁切标记）→ 用户用系统 PDF 查看器打印 → 记录打印次数。

**半区分叠**（本 spec 的关键决定）：

```
设本批 N 张凭证，half = ceil(N/2)
第 k 张 A4 (k = 0..half-1)：
    上半 = 第 k 张凭证
    下半 = 第 k + half 张凭证（超出 N 时留空，不打占位凭证）
```

N = 5 时：

```
A4#1: [1] / [4]      A4#2: [2] / [5]      A4#3: [3] /（空）
裁开 → 上叠 1,2,3（连续）  下叠 4,5（连续）  → 下叠垫到上叠下面 = 1..5
```

对比「顺序流（上 1,3,5 / 下 2,4,6）」：裁开后两叠交错，必须人工洗牌，裁切量越大越容易乱。
排序规则在批内计算，跨批不重排。

## 版式规则

- **纸张**：A4 纵向 210 × 297 mm，PDF 页面无页边距（内容自带 8 mm 内边距）。
- **两张一页**：上半占 `y ∈ [148.5, 297]`，下半占 `y ∈ [0, 148.5]`；中线 `y = 148.5` 画细虚线，
  并在左右两端画裁切角标。
- **每张凭证框** 194 × 140.5 mm，框内自上而下：
  1. 标题「记账凭证」+ 凭证号（右对齐，形如 `记-2026-12-0001`）；
  2. 第二行：日期、附单据张数（留空供手填）、「上半 / 下半」小字标记（便于裁完后分辨哪叠在上）；
  3. 分录表：列 = 摘要 / 科目编码 / 科目名称 / 借方 / 贷方，行高 7 mm，**最多 8 行**；
  4. 合计行：借贷各自合计，两者必须相等（不等的凭证不打印，进结果报告）；
  5. 金额区：阿拉伯数字 `2,005.30`；配置为 uppercase / both 时追加人民币大写；
  6. 签名位：按配置印「制单：＿＿＿ 审核：＿＿＿ 记账：＿＿＿ 出纳：＿＿＿ 主管：＿＿＿」，
     只印启用的项，签名线长度自适应。
- **分录超过 8 行**：该凭证**不打印**，进结果报告的 `errors`（说明"分录 N 行超过单页上限 8 行"）；
  不缩字号、不截断、不跨页——跨页会把一张凭证撕成两半，纸质档案里等于错账。
- **凭证号与日期**：一律用凭证自身字段，不重新取号。

## 打印设置（按公司）

| 项 | 默认 | 说明 |
|---|---|---|
| `amount_mode` | `plain` | `plain` 只印数字 / `uppercase` 只印大写 / `both` 都印 |
| `show_creator` | 开 | 制单签名位 |
| `show_auditor` | 开 | 审核签名位 |
| `show_bookkeeper` | 开 | 记账签名位 |
| `show_cashier` | 关 | 出纳签名位 |
| `show_manager` | 关 | 主管签名位 |
| `batch_size` | 40 | 一个打印批的凭证上限（= 20 张 A4） |

设置随「生成 PDF」弹窗一起改，保存后本公司与后续打印沿用。

## 打印记录与重打提示

- 每次**成功生成 PDF**（文件已落盘）即写一条 `voucher_print_batches` 与逐张 `voucher_print_logs`。
- 生成前先查本批凭证的历史打印次数：有已打印过的，弹窗显著提示
  「本批 40 张中 12 张已打印过，最多 3 次」，用户确认后才继续（不禁止重打——重打是合法的，
  打错了要重打；只是不能不知不觉地打第二遍）。
- 打印次数以**凭证**为单位累计，跨批、跨月累加；批次记录只用于追溯「哪一次打的」。

## Implementation Decisions

- **PDF 生成**：`printpdf 0.13`（`default-features = false`）。字体子集化（`subset_fonts`）需要
  `text_layout` 特性，而该特性的依赖 `azul-layout` 要求尚未发布的 `lru 0.18.2`，因此**当前整字体嵌入**：
  一个 40 张凭证的批约 2 MB。已记入 changelog 的已知限制，等上游可解析后再开子集。
- **中英混排**：中文字体可能没有 ASCII 字形（Linux 的 `DroidSansFallback` 就没有），
  这时数字/日期/连字符回退到 PDF 内置 Helvetica 逐段绘制，否则金额会印成一排方框。
- **字体**：PDF 必须嵌入中文字体，按以下顺序找，找不到就**报错而不是出乱码 PDF**：
  1. 环境变量 `FORGEFIN_PDF_FONT`（绝对路径，`.ttf/.otf/.ttc`）；
  2. Windows：`C:\Windows\Fonts\simfang.ttf`、`simhei.ttf`、`simkai.ttf`、`msyh.ttc`；
  3. macOS：`/System/Library/Fonts/Supplemental/Songti.ttc`、`/System/Library/Fonts/PingFang.ttc`；
  4. Linux：`/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf`、
     `/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc`。
  错误文案要指明「设置 FORGEFIN_PDF_FONT 指向中文字体文件」。
- **分层**：
  - `src-tauri/src/voucher_print/mod.rs` — 纯逻辑：`imposition(total) -> Vec<PrintSheet>`、
    `batch_ranges(total, batch_size)`、`PrintSettings` 默认值与签名位顺序；
  - `src-tauri/src/voucher_print/pdf.rs` — 排版与 PDF 字节（依赖 font 数据，不碰数据库）；
  - `src-tauri/src/voucher_print/store.rs` — 设置读写、打印记录读写（只依赖 `rusqlite::Connection`）；
  - `src-tauri/src/commands/voucher_print.rs` — 命令层：取当前公司库 → 查凭证 → 生成 → 落盘 → 记记录。
- **新表**（`db/schema.rs`，沿用 `IF NOT EXISTS` 风格）：

  ```sql
  CREATE TABLE IF NOT EXISTS voucher_print_settings (
      id             INTEGER PRIMARY KEY CHECK (id = 1),
      amount_mode    TEXT NOT NULL DEFAULT 'plain',
      show_creator   INTEGER NOT NULL DEFAULT 1,
      show_auditor   INTEGER NOT NULL DEFAULT 1,
      show_bookkeeper INTEGER NOT NULL DEFAULT 1,
      show_cashier   INTEGER NOT NULL DEFAULT 0,
      show_manager   INTEGER NOT NULL DEFAULT 0,
      batch_size     INTEGER NOT NULL DEFAULT 40,
      updated_at     TEXT NOT NULL
  );

  CREATE TABLE IF NOT EXISTS voucher_print_batches (
      id             TEXT PRIMARY KEY,
      batch_no       INTEGER NOT NULL,
      voucher_count  INTEGER NOT NULL,
      sheet_count    INTEGER NOT NULL,
      file_path      TEXT NOT NULL,
      operator_id    TEXT,
      operator_name  TEXT,
      printed_at     TEXT NOT NULL
  );

  CREATE TABLE IF NOT EXISTS voucher_print_logs (
      id          TEXT PRIMARY KEY,
      batch_id    TEXT NOT NULL,
      voucher_id  TEXT NOT NULL,
      voucher_no  TEXT NOT NULL,
      printed_at  TEXT NOT NULL,
      FOREIGN KEY (batch_id) REFERENCES voucher_print_batches(id) ON DELETE CASCADE
  );

  CREATE INDEX IF NOT EXISTS idx_voucher_print_logs_voucher
      ON voucher_print_logs(voucher_id);
  ```

- **命令**（camelCase 参数，全部带 `companyId` 语义上的当前公司）：
  `print_vouchers_pdf_cmd(request, savePath)`、`load_print_settings_cmd()`、
  `save_print_settings_cmd(settings)`、`print_counts_cmd(voucherIds)`。
- **落盘**：前端用系统「另存为」对话框选路径，后端只负责写字节 + 记记录；
  写完返回 `file_path`，前端用已装的 `tauri-plugin-opener` 打开该 PDF。
- **金额**：`money::yuan_to_uppercase(cents)`，`rust_decimal`/整数运算，不碰浮点。
  规则：`0` → 「零元整」；有角无分 → 「…元…角整」；有分 → 「…元…角…分」；元位为 0 时不写「元」。

## Testing Decisions

- 只测 `src-tauri`（`docs/adr/0001-automated-coverage-boundary.md`），`cargo test -p forgefin`。
- **纯函数 seam**：`imposition` / `batch_ranges` / `yuan_to_uppercase` / `select_font_path`。
- **PDF 用往返验证**（不靠肉眼）：生成字节后用 `PdfDocument::parse` + `extract_text` 读回来，
  断言页数与每页文本里的凭证号顺序——这正是"上半是谁、下半是谁"的可判定形式。
- 必测场景：
  1. 分叠：N = 1 / 2 / 3 / 4 / 5 / 40 / 41 的上下半编号；奇偶与「留空」都要断言。
  2. 分叠不变量：任意 N，把所有 sheet 的上半按序拼起来 + 下半按序拼起来 = 0..N 的完整排列，
     且每一叠自身连续。
  3. 打印批：41 张按 40 切 → 两批（40 + 1）；每批内部重新分叠。
  4. 大写金额：`0`、`1.00`、`10.00`、`1005.00`、`2005.30`、`0.05`、`0.50`、`1234567.89`。
  5. PDF：3 张凭证 → 2 页；第 1 页文本含第 1 与第 3 张的凭证号，第 2 页含第 2 张。
  6. PDF：分录 9 行的凭证不进 PDF，进 `errors`，其余照常打印。
  7. 借贷不平衡的凭证不打印，进 `errors`。
  8. 设置读写：默认值；保存后读回；非法 `amount_mode` 被拒。
  9. 打印记录：同一凭证打两次 → 次数 2；不同批次累计；未打印的凭证次数 0。
  10. 字体解析：候选路径全不存在 → 返回可读错误（提示 `FORGEFIN_PDF_FONT`），不产生 PDF。

## Acceptance Criteria

> 复核 2026-12-14：分叠顺序、金额大写、签名位、分录上限、借贷平衡、打印记录、字体错误均有
> `cargo test -p forgefin` 覆盖；标 🖐 的条目靠人工按本清单核对（版式另用 gs 栅格化目检）。

- [x] 🖐 凭证管理页可「批量打印」：选期间与状态，看到「本批 N 张凭证 = M 张 A4」。
- [x] 🖐 生成的是 PDF 文件（系统「另存为」选路径），不是界面截图、不是调用系统打印机。
- [x] 🖐 PDF 每页 A4 纵向，上下各一张完整凭证框；中线有裁切标记。
- [x] 打印顺序符合半区分叠：设 N、half = ceil(N/2)，第 k 张纸上半 = 第 k 张凭证、下半 = 第 k + half 张；
      N 为奇数时最后一张纸下半留空。
- [x] 裁开后的上叠与下叠各自是连续凭证号区间，下叠垫到上叠下面即为完整顺序（无需洗牌）。
- [x] 🖐 每张凭证印：标题、凭证号、日期、分录（摘要/科目编码/科目名称/借方/贷方）、借贷合计、签名位。
- [x] 金额印阿拉伯数字；设置为 uppercase / both 时追加人民币大写，大写与数字一致。
- [x] 签名位按配置：制单 / 审核 / 记账 / 出纳 / 主管 各自可开关，只印启用的。
- [x] 分录超过 8 行的凭证不打印并进结果报告的失败清单（不截断、不跨页），其余凭证照常打印。
- [x] 借贷不平衡的凭证不打印并进失败清单。
- [x] 🖐 一个打印批默认上限 40 张凭证（20 张 A4），弹窗里显示本批张数，可分批续打。
- [x] 🖐 PDF 生成前提示本批中已打印过的凭证数量与最多打印次数；确认后继续。
- [x] 每次成功生成 PDF 后写入打印记录；再次生成时次数累加。
- [x] 🖐 生成结束时报告：文件路径、凭证张数、A4 页数、失败清单、重打张数。
- [x] 找不到可嵌入的中文字体时给出可操作错误（提示 `FORGEFIN_PDF_FONT`），不生成乱码 PDF。
- [x] `cargo fmt` / `cargo check` / `cargo test -p forgefin` 通过。

## Out of Scope

- 直接驱动系统打印机（不接管打印对话框；PDF 交给系统查看器）。
- 多联复写（只打一联）、骑缝章、水印、套打（预印凭证纸的固定坐标对位）。
- 凭证封面 / 装订册封面 / 批量导出 Excel。
- 红字凭证、外币凭证的特殊打印格式。
- 打印设置的用户级（而非公司级）差异、按模板保存多套版式。
- 明细账 / 总账打印（MVP-4 只做屏幕查看，打印另开票）。
