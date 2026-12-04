# 导入中心 UI 落地（设计原型 → 生产页面）

日期：2026-12-01

## 变更内容

按 `docs/uidesign/import-center.html` 原型与 `DESIGN.md` §8.1 重新生成导入中心的样式与界面代码。

### 一、样式（`src/forgefin-theme/styles/`）

| 文件 | 变更 |
|---|---|
| `import-center.css`（新增） | 导入中心专用组件：步骤条（`.import-flow` / `.stepper` / `.step-line`）、双面板（`.import-panel` 头 / 正文 / 脚 + `.import-panel-idx`）、上传区（`.import-dropzone`）、文件列表（`.import-file*`、`.import-file-type/meta/dot`）、列映射表（`.map-table`、`.map-raw/val/arrow/target/kind`、`.miss-row`、`.map-note`）、余额校验条（`.balance-check*`）、批次历史（`.import-hist*`、`.batch-no`、`.ops-link`、`.mini-select`）、入库提示条（`.import-notice`） |
| `app.css` | 新增 `--mono` 等宽字族 token（单号 / 账号 / 金额列使用） |
| `layout.css` | 新增页脚规范：`.page-footer` / `.footer-stats` / `.footer-hint` / `.footer-right` / `.footer-total` |
| `table.css` | 新增 `.data-table-flush`（嵌在自带头尾面板内的无边框表格）与行级状态底色 `.row-warning` / `.row-danger`（含首列 2px 同色左边） |
| `button.css` | 新增 `.btn-ghost`（透明底次要动作） |
| `utilities.css` | 新增 `.mono` 工具类 |
| `index.css` | 引入 `import-center.css` |

所有颜色、圆角、阴影、字号均走语义 token；深色主题只做 token 覆盖，另加 `.import-panel-idx` / `.import-dropzone-icon` / `.ops-link` 的深色品牌变体，保证浅底蓝字在深色下可读。

### 二、组件（`src/components/source/`）

| 文件 | 说明 |
|---|---|
| `import_stepper.rs`（新增） | 四步步骤条：选择文件 → 列映射 → 校验 → 入库结果；右侧展示批次号 / 文件名 / 总行数与页面主操作 |
| `import_upload_panel.rs`（新增） | ① 上传 / 扫描：目录选择、扫描、全部导入、文件列表（类型徽标 + `行数 · 大小` + 状态圆点） |
| `import_mapping_panel.rs`（新增） | ② 列映射预览：原始表头 / 样本值 / 识别目标字段 / 识别结果；缺列显示 `未识别` 行与底部提示，标注「不阻断导入」 |
| `balance_check_banner.rs`（新增） | ③ 余额连续性校验提示条：警告级别、仅提示不阻断，可「稍后确认」关闭 |
| `import_batch_history.rs`（新增） | 批次历史表：批次号、来源类型、文件名、总行数、成功、失败、导入时间、查看列映射；一次性完整展示不分页；失败行淡红底 |
| `labels.rs`（新增） | 展示辅助：来源类型 / 文件类型 / 文件大小 / 批次号 / 文件状态 |

### 三、页面（`src/pages/data/raw_data.rs`）

- 「导入中心」Tab 按原型重写：步骤条 + 上传面板 + 列映射预览 + 余额校验提示 + 批次历史 + 页脚统计，替换原先的目录输入框 / 单文件导入 / 扫描结果三卡片布局。
- 「原始记录库」Tab 行为保持不变（仍用 `import_file_list` / `import_file_detail`）。
- 交互：选中文件即解析列映射；「确认映射并导入」走真实导入并推进到第 4 步；导入后刷新文件列表与批次历史、展示入库提示与余额警告；批次历史行内「查看列映射」回看历史文件。
- 原始文件只读：页面不含编辑 / 删除入口；缺列与余额不平只提示不阻断。

### 四、后端支撑（`src-tauri`，为列映射预览与历史列提供真实数据）

| 位置 | 变更 |
|---|---|
| `commands/raw.rs` | 新增 `preview_raw_file_core` + `preview_raw_file_cmd`：读取表头与前两行样本，按来源类型词表输出「原始表头 → 目标字段（类型）」识别结果与缺失关键列；不写库、不改文件 |
| `commands/raw.rs` | `RawFileInfo` 增加 `file_size`（列表展示「行数 · 大小」） |
| `commands/raw.rs` | `ImportBatch` 增加 `failed_count`（`import_errors` 中 `duplicate_row` 计数），批次历史据此显示 成功 / 失败 |
| `lib.rs` | 注册 `preview_raw_file_cmd` |
| `src/ipc.rs` | 同步 `RawFileInfo.file_size`、`ImportBatch.failed_count`，新增 `ColumnMapping` / `RawFilePreview` 与 `preview_raw_file` 封装 |

列映射词表与导入解析（`extract_value`）使用同一批表头键，避免「预览识别到的列」与「导入真正读取的列」漂移。

## 验证

- `cargo fmt` 通过；`cargo check`（native + `wasm32-unknown-unknown`）0 error，未新增 warning。
- `npx tailwindcss -i src/forgefin-theme/styles/index.css -o public/styles.css` 编译通过，`public/styles.css` 已同步。
- `preview_raw_file_core` 对 `tests/sample_data/health_company/week_2026-W19_*` 三个样本实跑：银行流水 9 列映射（交易时间 / 业务单号←凭证号 / 转入 / 转出 / 对方账号 / 对方单位 / 摘要 / 余额，缺失 借贷标志）、订单流水 8 列、POS 流水 4 列，样本值与表头对应正确。
- `cargo test -p forgefin`：21 passed / 9 failed，失败集合与改动前一致（`tests/sample_data` 目录结构调整导致的既有失败，非本次改动引入）。

## 待办（非本轮范围）

- `docs/spec/raw-data/import_center.md` 尚未创建，验收条件待 `to-spec` 补齐；`Phase 0.0` 未完成，本轮不声明测试覆盖，也未新增自动化测试。
- 列映射目前是**只读预览**：`DESIGN.md` §8.1 提到的「人工可改字段识别」与原型里的「调整映射」按钮未实现（后端导入仍按固定词表解析）。
- 入库结果的「失败行错误明细（行号 + 原因 + 原始行）」未展示：`import_errors` 已有数据，但尚无读取命令；当前只展示批次级成功 / 失败条数。
- 页脚 Excel 式框选统计（`DESIGN.md` §6）尚未在 Leptos 侧实现，当前页脚为提示文案 + 批次合计；`grid-stats.js` 仍只存在于原型。
- 拖拽上传：Tauri WebView 无法直接取得拖入文件的绝对路径，当前通过目录选择 / 扫描完成上传，拖拽入口未接线。
