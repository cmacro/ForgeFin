# 前端规范整改（2026-12-22）

依据 `docs/uidesign/DESIGN.md`、`AGENTS.md` 与前端规范检查报告，完成以下修复：

## 修复内容

- **IPC 参数 camelCase**：修正 `contactType`、`voucherType`、`voucherDate`、`companyId`、`backupPath` 等顶层命令参数。
- **图标系统**：`components/icon.rs` 补全导航使用的 Lucide 图标分支，移除统一回退到 `House` 的行为。
- **页脚统计**：新增 `public/grid-stats.js` 并在 `index.html` 引入，支持单元格点击 / 拖拽框选 / `Shift` 扩选 / `Ctrl(⌘)+A` / `Esc` 清除，页脚输出合计、平均、数量、最大、最小与文本非空计数；所有带主表页面自动挂载。
- **分页与查询表单**：`Pagination` 支持页码与每页条数回调并接入凭证、审计日志、对账、数据汇总、银行/订单流水、聊天记录、往来单位；`SearchForm` 绑定输入值并将条件回传给查询回调。
- **二次确认**：新增 `ConfirmModal`，覆盖科目删除、往来单位删除、凭证删除/审核、数据汇总删除、账套删除/切换、恢复备份、银行流水余额确认/撤销、对账执行；破坏性操作要求填写原因。`Modal` 增加 `Esc` 关闭、聚焦与 `role="dialog"` / `aria-modal`。
- **深色模式**：新增 `theme.rs` 持久化主题偏好并切换 `html.dark`；顶栏与系统设置增加主题切换入口。
- **视觉规范**：表格密度、表单高度、胶囊状态标签、页面标题字号、侧栏当前项与滚动条、弹窗尺寸与详情面板宽度按 DESIGN 调整；新增 `on-brand` / 边框 / 滚动条 / 遮罩 token，清理主题 CSS 中的硬编码颜色，并同步 `docs/uidesign/tokens.css`。
- **金额与状态**：`cents_to_yuan` 复用千分位格式化；凭证统计与分录金额按元展示；原始记录金额格式化；原始记录状态、审计日志动作改为胶囊 badge。

## 未包含

- 仍使用 Placeholder 的业务页面（科目余额、试算平衡表、报表中心、固定资产、出纳管理、预算管理、税务管理）与未落地的「店面收款」页面/导航。
