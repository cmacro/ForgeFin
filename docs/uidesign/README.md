---
title: ForgeFin UI 原型目录
description: docs/uidesign 原型清单、OpenDesign 统一项目 forgefin-uidesign 的预览地址规则，以及新增原型的流程
---

# ForgeFin UI 原型目录

本目录存放 ForgeFin 各业务页面的高保真原型，以及这些原型共同遵循的**统一设计规范**。当前共 27 个页面，分五条线：原始凭证 5 个（导入中心、银行流水、订单流水、店面收款、对账中心）、报表账簿 5 个（科目余额表、总账、明细账、试算平衡表、报表中心）、往来与职能管理 6 个（应收管理、应付管理、固定资产、出纳管理、预算管理、税务管理）、凭证作业 6 个（凭证管理、凭证录入、凭证审核、凭证查询、会计科目、客户/供应商）、数据与系统 5 个（数据汇总、聊天记录、审计日志、账套管理、系统设置）。

- 设计规范（单一事实源）：[`DESIGN.md`](./DESIGN.md)
- 机器可读 token / 基础组件样式：[`tokens.css`](./tokens.css)
- 预览入口：[`index.html`](./index.html)

## 文件清单

| 文件 | 页面 | 说明 |
|---|---|---|
| `index.html` | 原型总览 | 卡片导航，链接到下面二十七个页面 |
| `import-center.html` | F1 导入中心 | 文件/目录导入、列映射预览、余额连续性校验、批次历史 |
| `bank-flow.html` | F2 银行流水 | 三色余额校验、原始表只读、行详情抽屉、按批次确认余额 |
| `order-flow.html` | F3 订单流水 | 手续费/实收差异校验、费率复算、归集状态 |
| `store-collection.html` | F9 店面收款 | 线下收款登记、附件、审核、作废留痕、生成汇总 |
| `reconciliation.html` | F4 对账中心 | 三方勾稽、KPI、差异清单、忽略差异、生成汇总草稿 |
| `account-balance.html` | 科目余额表 | 期初 / 本期发生 / 期末六列对照，级次与编码范围筛选，含未审核开关，合计行与借贷平衡提示条 |
| `general-ledger.html` | 总账 | 科目维度期间汇总，KPI（借/贷合计、有发生额科目数、期间），余额方向标签，行详情抽屉含本科目凭证分录 |
| `detailed-ledger.html` | 明细账 | 左侧科目树 + 单科目逐笔流水，本月合计 / 本年累计行，凭证详情抽屉 |
| `trial-balance.html` | 试算平衡表 | 六列（期初/本期/期末 借贷）对照与合计，平衡状态条 |
| `report-center.html` | 报表中心 | 报表目录树 + 生成参数卡 + 生成记录表，预览抽屉、删除二次确认 |
| `accounts-receivable.html` | F11 应收管理 | 客户账龄分布、期末 = 期初 + 新增 − 收回、信用额度使用率、对账单弹窗、收款登记 |
| `accounts-payable.html` | F12 应付管理 | 供应商应付与付款条件、未来 4 周付款排期弹窗、付款登记与二次确认 |
| `fixed-assets.html` | F13 固定资产 | 原值 / 累计折旧 / 净值联动，整批计提折旧、处置留痕（二次确认 + 原因） |
| `cashier.html` | F14 出纳管理 | 资金账户概览卡、日记账逐笔余额递推、银行对账弹窗（未达账项与调节后余额） |
| `budget.html` | F15 预算管理 | 年度预算 vs 执行率、超支预警分色、预算调整需填原因 |
| `tax.html` | F16 税务管理 | 按税种跟踪应纳税额 / 已缴 / 待缴，申报与缴款流转，计税过程抽屉 |
| `voucher-management.html` | F17 凭证管理 | 凭证汇总行 + 展开分录子表 + 常驻 420px 详情面板（审核日志、行内审核） |
| `voucher-entry.html` | F18 凭证录入 | 四种凭证类型、分录行借贷互斥、借贷平衡实时校验与按钮禁用 |
| `voucher-audit.html` | F19 凭证审核 | 批处理工作台：进度条 + 待审队列 + 批量审核 + 审核意见，不平禁止审核 |
| `voucher-query.html` | F20 凭证查询 | 多条件检索 + 常用方案 chip + 列排序 + 结果导出 + 抽屉查看 |
| `chart-of-accounts.html` | F21 会计科目 | 级次缩进科目树 + 详情卡 + 720px 新增/编辑弹窗 + 停用/删除约束 |
| `contacts.html` | F22 客户/供应商 | 客户与供应商统一维护，账号/电话脱敏，抽屉含最近往来与操作记录 |
| `data-summary.html` | F23 数据汇总 | 由原始流水派生，实际收入 = 支付金额 − 手续费，整批生成凭证 |
| `chat-records.html` | F24 聊天记录 | 会话 / 消息流 / 抽取卡三栏，解析置信度与生成店面收款草稿 |
| `audit-log.html` | F25 审计日志 | 只读追溯：操作类型、对象、变更前→后对照、危险操作筛选 |
| `company-management.html` | F26 账套管理 | 一账套一库：账套卡片、切换二次确认、备份与数据概况 |
| `settings.html` | F27 系统设置 | 用户管理 / 备份与恢复 / 偏好设置三 Tab，恢复备份须写明覆盖范围 |
| `DESIGN.md` | — | 统一设计规范（色板/字体/间距/组件/状态色/逐页规格） |
| `tokens.css` | — | 设计 token 与原型基础组件样式（与 `src/forgefin-theme/styles/app.css` 对齐） |
| `grid-stats.js` | — | 表格页脚统计：单元格选区（点击/拖拽/Shift/Ctrl+A）实时输出合计、平均、数量、最大、最小 |

## 预览方式

原型托管在 OpenDesign 项目 `forgefin-uidesign` 中，与本地文件保持同名：

```
http://127.0.0.1:7456/api/projects/forgefin-uidesign/raw/{文件名}
```

- 总览：<http://127.0.0.1:7456/api/projects/forgefin-uidesign/raw/index.html>
- 直接双击本地 HTML 也可打开（除 `tokens.css` 用相对路径外无外部依赖，无 CDN、无框架）。

## 设计规范要点

| 维度 | 约定 |
|---|---|
| 色彩 | 只用语义 token（`--color-brand`、`--color-surface`、`--color-danger` …），禁止硬编码 hex 与 Tailwind 原色类 |
| 主题 | 浅色为默认，`html.dark` 覆盖 token；切换后不得出现不可读文本 |
| 数字 | 金额两位小数、千分位、右对齐、等宽（`.text-money`）；负数红色 |
| 布局 | 侧栏 220px + 顶栏 64px + 内容区 + 页脚 40px；表格 sticky 表头、行高 30px（密度优先） |
| 状态 | 绿=正常/通过，橙=待处理/警告，红=不平/失败，蓝=已过账/汇总，灰=草稿/忽略 |
| 安全 | 原始表只读；确认余额、审核、作废、忽略差异必须二次确认并填写原因 |
| 页脚 | 每页底部固定 40px 页脚：左侧 Excel 式选中区域统计（合计/平均/数量/最大/最小 + 清除），右侧记录数与分页；未选中时显示操作提示 |
| 数据 | 全部为脱敏示例数据（账号 `1001****7575`、公司「示例商贸有限公司」） |

## 新增原型流程

1. 先读 `DESIGN.md` 与 `tokens.css`，参照基准页 `bank-flow.html` 的组件形态。
2. 在 OpenDesign 项目 `forgefin-uidesign` 根目录新增自包含 HTML，页面级样式写在 `<style>` 内，公共样式只引用 `tokens.css`。
3. 同步一份到本目录，并更新 `index.html` 入口卡与上表。
4. 保持侧栏分组与 `src/nav.rs` 一致，只改变高亮项；不得自创配色、字体、圆角或导航分组。
