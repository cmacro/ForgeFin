# ForgeFin SDD 快速上手

> 本文件是 ForgeFin 当前**实际在用**的规格驱动开发（SDD）流程说明，不是理想流程。
> 决策依据：`docs/analysis/agent-skill-adoption.md`（skill 采纳）、
> `docs/adr/0001-automated-coverage-boundary.md`（测试边界）。
> 流程有变动时先改本文件，再改 `AGENTS.md` 的指针。

## 0. 现在该看哪个文件

| 我想知道 | 看这里 |
|---|---|
| 整体做到哪了、下一步做什么 | `TODO.md` 顶部「当前状态概览」+ `Phase 0.0` |
| 某个功能算不算完成 | `docs/spec/<block>/<feature>.md` 的**验收条件**（功能级唯一权威） |
| 某个业务块的边界与不变量 | `docs/analysis/<block>-domain.md`（目前有报表块 `reporting-domain.md`） |
| 阶段目标与顺序 | `docs/plan/phase0_plan.md` … `phase5_plan.md` |
| 阶段验收汇总 | `docs/plan/phase1_acceptance.md`（**仅汇总，不定义功能验收**） |
| 业务真实来源与数据模型 | `docs/analysis/*.md`（数据来源分析、动态模型、项目扩展、保存方案、报表块说明） |
| 领域术语怎么叫 | `CONTEXT.md`（协作语言一节；唯一术语表） |
| UI 视觉基准 | `docs/uidesign/DESIGN.md`、`docs/uidesign/tokens.css` |
| 某个决定为什么这么定 | `docs/adr/` |
| 已交付了什么 | `docs/changelogs/YYYYMMDD_*.md` |
| Agent 的 skill 该用哪个 | `docs/analysis/agent-skill-adoption.md` 第 4–5 节 |

## 1. 链路与唯一权威载体

```
① 业务文档 ──grill-with-docs──► ② CONTEXT.md 术语
                                    │
                                    ▼
                    ④ docs/spec/<block>/<feature>.md 验收条件（to-spec）
                                    │
                                    ▼ (to-tickets)
                    ③ TODO.md 复选框 = 票 + 阻塞边
                                    │
                                    ▼ (tdd → implement)
                    ⑤ src-tauri 测试（cargo test -p forgefin）
                                    │
                                    ▼ (code-review)
                    交付凭证：docs/changelogs/YYYYMMDD_<feature>.md
```

铁律：每段只有一个权威载体。别处只能引用，不能另立标准。

## 2. 一个功能的标准走法

> 本节与 `AGENTS.md` 的 `Feature Delivery Steps` 同一套流程；两者冲突时以 `AGENTS.md` 为准。

1. **对齐**：`grill-with-docs` 提问，把模糊说法逼成 `CONTEXT.md` 里的词；新词当场写入。
2. **定规格**：`to-spec` → 新建 `docs/spec/<block>/<feature>.md`，必含：目标、范围、**验收条件清单**、明确不做的事。
   - `<block>` 只能是：`system` / `master-data` / `voucher` / `raw-data` / `banking` / `reporting`；按功能主要落地处选，不按代码模块选。
   - **一个 spec 对应一个可独立验收的交付单元**，不是整个业务块。块内边界与不变量写在 `docs/analysis/<block>-domain.md`（报表块已有），那里不写验收条件。
3. **拆票**：`to-tickets` → 在 `TODO.md` 加复选框，每条写清阻塞于哪张票；验收条件与票尽量 1:1。
4. **施工**：`tdd`（仅 `src-tauri`）先写失败测试再实现；`implement` 按票推进；每步 `cargo check`。
5. **复核**：`code-review` 双轴（Standards：`AGENTS.md` 规则；Spec：`docs/spec/` 验收条件）。
6. **收尾**：`cargo fmt` + `cargo check` 通过 → 勾 `[x]` → 写 `docs/changelogs/YYYYMMDD_<feature>.md`。

## 3. 硬门禁（无法用 skill 绕过）

- `cargo fmt` / `cargo check` 必须通过，否则票不算完成。
- 金额只用 `rust_decimal`；日期用 `chrono`；禁用 `unwrap()`/`expect()` 处理用户输入。
- 无 ORM，`rusqlite` 原生 SQL；Tauri 命令一律带 `company_id`（前端 invoke 用 camelCase）。
- UI 只用语义 token（`text-primary`、`bg-surface`、`border-border`…），禁 `bg-gray-100` 之类原色。
- 页面必须落在 `src/pages/`，复用组件落 `src/components/`。
- 前端页面**不写**自动化测试；验收靠人工按 `docs/spec/` 的清单走查。

## 4. 当前阻塞：测试先行票

`TODO.md` 的 `Phase 0.0` 四张票（`[dev-dependencies]` → `Makefile: test` → `db::test_db()` → 首个红绿示范）全部完成前：

- 测试优先（tdd）视为**不可用**，不得声称「测试已覆盖」；
- 任何需要「先有测试」的功能，先做 0.0.1–0.0.4。

现状：全仓仅 `src-tauri/src/commands/raw.rs` 有一个 `#[cfg(test)]`；无 `[dev-dependencies]`、无 `Makefile: test`、无 CI。

## 4.1 流程所依赖的 skill 已在库

第 2 节那六步点名的 skill 已全部装在 `.agents/skills/`：`grill-with-docs`、`domain-modeling`、`to-spec`、`to-tickets`、`implement`、`tdd`、`code-review`。其中后四个是 2026-11-04 从上游装入并**带了 `## ForgeFin adaptation` 段**（落 `docs/spec/`、票进 `TODO.md`、测试只限 `src-tauri`）；上游更新不可直接覆盖。

## 5. 反模式（做过就知道疼）

- ❌ 在 `docs/plan/phase*_acceptance.md` 里定义功能级验收 → 两处并存必然打架。
- ❌ 直接把 `TODO.md` 当规格来源 → 它只是票的容器，规格在 `docs/spec/<block>/`。
- ❌ 按业务块写一份大 spec（如「报表块规格」）→ 验收条件永远勾不完、拆票必耦合；块只出域说明（`docs/analysis/<block>-domain.md`）。
- ❌ 在 spec 里静默突破块不变量 → 要突破就先改域说明并写清理由。
- ❌ 给 Leptos CSR 页面加自动化测试 → 见 ADR 0001，host 上跑不通。
- ❌ 引入 `GLOSSARY.md` 第二术语表 → 本仓库保留 `CONTEXT.md`。
- ❌ 启用 `triage` / `wayfinder` / `implement-spec` / `pr` / `wizard` → 无 issue tracker、单 `main`、无 CI，强行用只会制造空转文档。

## 6. 现状快照（2026-11-04 对账）

- Phase 0：`0.1`–`0.3`、`0.5`、`0.6` 已完成；`0.4` 认证仅差用户管理 UI。
- Phase 1：`1.1`–`1.5` 已完成；`1.6` 缺反审核后端命令；`1.7` 只有浏览器打印，无打印模板。
- 页面：`src/pages/` 9 个，仅 `financial/general_ledger.rs` 仍为 Placeholder。
- Phase 2 已部分实现（银行流水导入、订单流水、数据汇总、对账），未对账，别按旧状态施工。
- 测试：0。changelog：3 份，落后于实际交付。
