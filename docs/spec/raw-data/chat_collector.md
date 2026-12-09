# 聊天记录采集器（独立应用）

> 状态：draft ｜ 2026-12-08 ｜ 业务块：原始数据（`docs/analysis/dynamic-source-data-model.md`、`docs/analysis/source-data-preservation.md`）｜ 对应 `TODO.md` Phase 6B（6.11–6.19）
> 本规格是「采集器」这一交付单元的**唯一验收权威**。主程序侧的接收与报销事项整理见 `docs/spec/raw-data/chat_ingest.md`，两者之间只有第 3 节的**数据契约**是共享面。
> 架构决定见 `docs/adr/0002-chat-collector-isolation.md`（采集器独立进程、单向 spool、不共享数据库与端口）。

## Problem Statement

报销、收款、付款、采购的事由与凭据散落在微信群、企业微信、钉钉群里：谁在哪天发了「现金收 3,280.00，收据 20261031-07」、哪张发票照片对应哪笔报销，现在只能靠人翻手机截图、手工抄成 Excel，再逐笔进系统。抄录慢、易漏、无法追溯「这条金额是从哪条消息来的」。

而「抓聊天记录」本身是高风险动作：读客户端本地数据库、拿解密 key、UI 自动化取屏，都可能被杀毒软件拦、被客户端版本更新打断、被平台风控识别。把它放进主程序（记账进程）意味着一次采集崩溃就可能拖住在做凭证的人，且不可信输入与会计数据在同一地址空间。因此采集必须**独立进程、独立崩溃域、单向输出**。

## Solution

一个独立的 Windows 桌面程序 `forgefin-collector`（托盘常驻 + 命令行两种形态），负责：

1. 按用户勾选的**会话白名单**，从本机已登录的微信 / 企业微信 / 钉钉客户端采集消息与附件；
2. 三种采集模式：**历史初始化**（一次性/按需全量）、**手动增量**（点一次，从游标取新增）、**定时增量**（可配置间隔，默认关闭）；
3. 把结果归一化成 JSONL + 附件，**原子写入** spool 目录，由主程序单向读取。

采集器不做任何会计判断：它只回答「原始消息长什么样」，不回答「记到哪个科目」。金额、方向、发票号等结构化字段由主程序侧的识别规则产出，且必须人工确认（见 `chat_ingest.md`）。

## User Stories

1. 作为出纳，我只勾选「门店收款-杭州」「报销-差旅」这几个群，别的群连读都不要读。
2. 作为出纳，第一次配置时我想一次性把这三个群的历史消息（比如近 12 个月）拉下来，而不是从今天开始。
3. 作为出纳，日常我只想点一下「采集」，程序接着上次的位置继续，不重复、不漏条。
4. 作为财务，我希望它每天自动跑一次（比如 20:00），但我可以随时关掉这个自动任务。
5. 作为财务，我希望群里发的发票照片、付款截图、Excel 附件也能存下来，并且能知道哪张图属于哪条消息。
6. 作为审计，我要能确认「采集器只读，没有往聊天软件的数据库里写过一个字节」。
7. 作为运维视角的用户，采集器崩了、被杀软拦了、微信升级导致适配失效时，主程序必须照常能开凭证、能出报表。
8. 作为使用者，我要能在采集器里看到：这次采了哪些会话、新增多少条、失败几个、失败原因是什么。
9. 作为使用者，我要能随时清空本地采集数据（含附件），并且知道清空后主程序里已入库的记录不会消失。
10. 作为合规负责人，我要在首次采集前看到一段明确的告知并勾选同意，且这个勾选被记录在采集器自己的日志里。
11. 作为使用者，我不想配置任何付费 API、不想注册第三方账号，全部本机跑。
12. 作为开发者，我希望换一条采集通道（本地库 / UI 快照 / 手工导出文件）时，主程序一行都不用改。

## Implementation Decisions

### 1. 进程与信任边界

- **独立 crate / 独立二进制**：`collector/` 为**独立 workspace**（自有 `[workspace]` 表），根 `Cargo.toml` 用 `exclude = ["collector"]` 把它排除在外——这样根目录的 `cargo fmt` / `cargo check` 不会编译采集器，采集器的编译失败也不会阻断主程序发布。它不依赖 `forgefin_lib`，不引入 `tauri`；主程序的 `Cargo.toml` **不得**新增对采集器的任何依赖。
- **不共享数据库、不共享端口**：采集器有自己独立的 SQLite（`%LOCALAPPDATA%\ForgeFin\collector\collector_state.db`，存会话白名单、游标、采集日志、同意记录）。它**不打开** `forgefin_company_*.db`，主程序**不打开** `collector_state.db`。
- **不监听任何网络端口**；除「检查更新」（可关闭）外不联网。
- **主程序不 spawn 采集器**：主程序的「同步聊天记录」按钮只扫描收件箱目录，不负责启动采集器。启动采集器是用户/任务计划的事。这是为了防止主程序被采集器的退出码、权限、崩溃拖住。

### 2. 采集通道（三条，按优先级）

| 通道 | 实现方式 | v1 是否必须 |
|---|---|---|
| `file_bridge` | 读取用户在采集器里指定的、由第三方工具或人工导出的 JSON/JSONL/CSV 文件（会话名、发送人、时间、正文、附件路径） | ✅ 必须（最小可用路径，无逆向风险） |
| `ui_snapshot` | UI Automation 读取当前会话窗口的可见消息（`winappcli` 的 `winapp ui` 是这一方向的可选开发期工具，不作运行时依赖） | ✅ 必须（只取可见窗口，翻页由采集器驱动） |
| `local_db` | 只读打开微信 4.x / 企业微信本地库的**副本**（先复制到临时目录，再解密/打开） | ⬜ 可选，随客户端版本适配情况单独验收，不阻塞 v1 |

- `local_db` 通道的硬约束：**绝不写入**客户端数据库；解密 key 只在进程内存中存在，不落盘、不写日志、不进 spool；对客户端库一律「复制副本 → 只读打开 → 读完即删临时副本」。
- **不注入、不 Hook、不改客户端 DLL**。定时采集是「定时启动一次任务 + 轮询」，不是常驻订阅客户端内部事件。
- 通道失效（客户端升级 / 库结构变化）时的表现：该通道标记为 `degraded`，采集器界面明示「通道不可用，请改用 file_bridge」，**不静默返回空结果**。

### 3. 数据契约（本规格的共享面，唯一权威）

spool 根目录 `%LOCALAPPDATA%\ForgeFin\collector\outbox\`：

```
outbox/
  <batch_uid>.jsonl       # 一个批次一个文件，一行一条消息
  <batch_uid>.manifest.json
  media/<sha256>.<ext>    # 附件，按内容哈希命名，天然去重
  error/<batch_uid>.json  # 批次级失败报告
```

每行消息（UTF-8，无 BOM）：

```json
{
  "schema_version": 1,
  "channel": "wechat | wecom | dingtalk",
  "conv_uid": "wechat:group:12345678@chatroom",
  "conv_name": "门店收款-杭州",
  "conv_type": "group | direct",
  "msg_uid": "wechat:12345678@chatroom:7788123",
  "sender_name": "张*",
  "sender_uid": "wechat:wxid_abc",
  "sent_at": "2026-10-31 10:02:11",
  "msg_type": "text | image | file | voice | video | card | system",
  "body": "今天现金收 3,280.00，收据 20261031-07，客户陈女士。",
  "quote_uid": null,
  "attachments": [
    { "sha256": "9f2c…", "name": "微信收款截图.jpg", "mime": "image/jpeg", "size": 159744, "rel_path": "media/9f2c….jpg" }
  ],
  "raw_ext": { "source": "local_db", "client_version": "4.0.6" }
}
```

`manifest.json`：

```json
{ "schema_version": 1, "batch_uid": "…", "channel": "wechat", "mode": "history | manual | scheduled",
  "started_at": "…", "finished_at": "…", "cursor_from": "…", "cursor_to": "…",
  "conversations": [{ "conv_uid": "…", "msg_count": 128, "last_msg_uid": "…", "last_msg_at": "…" }],
  "message_count": 128, "media_count": 3, "error_count": 0, "collector_version": "0.1.0" }
```

契约规则：

- **原子写**：先写 `<batch_uid>.jsonl.part`，`fsync` 后 `rename` 为 `.jsonl`；`.part` 存在即视为未完成，消费方必须忽略。
- **`schema_version` 只增不改语义**：主程序遇到不认识的版本要**拒绝该批次并报告**，不得猜测字段。
- **`msg_uid` 稳定不变**：同一平台同一消息在同会话内永不改变；客户端不提供消息 ID 时用 `sha256(channel|conv_uid|sender_uid|sent_at|body)` 派生。
- **`sent_at` 格式固定** `YYYY-MM-DD HH:MM:SS`，本地时间，无时区后缀；采集器不做时区换算。
- **`conv_uid` 稳定**：优先用平台原生 ID，退化为 `channel|conv_name`。
- 每批次 ≤ 5000 行，超出则切分多个批次文件（避免单文件过大、中断后重传全部）。

### 4. 采集模式

- **历史初始化**：按白名单逐会话从 `cursor_from`（用户可选「近 30 天 / 近 12 个月 / 全部」）拉到最新，写 `mode: "history"`。
- **手动增量**：读 `collector_state.db` 里每会话的游标（`last_msg_at` + `last_msg_uid`），只取其后消息，写 `mode: "manual"`。
- **定时增量**：默认**关闭**。开启后由 Windows 任务计划程序（或采集器内置调度，最小间隔 15 分钟）启动一次 `manual` 采集。同一时刻只允许一个采集实例（命名互斥量 `Global\ForgeFinCollector`），第二个实例直接退出并提示「已有采集在进行」。
- 每次采集结束都更新游标与采集日志（批次、会话、条数、失败、耗时、通道状态）。

### 5. 附件与保留

- 附件按 `sha256` 命名写入 `media/`，同哈希只写一次；单文件上限 50 MB，超限记 `attachments: []` 并在 `raw_ext.attachment_skipped` 说明原因。
- 附件原文件名进 `name`，不信任其路径（只取 basename），防止路径穿越。
- 保留期可配（默认 180 天）：过期批次从 `outbox/` 删除，**不删已入库到主程序的数据**（那是主程序的保留策略）。

### 6. 合规与安全（必须可核对）

- 首次运行显示告知页：采什么、存哪里、谁能看、可否关闭；用户勾选后才能开始采集；同意时间与文案版本写入 `collector_state.db.consent_log`。
- **白名单默认空**：没勾选的会话一条不采；不提供「全选所有会话」的一键按钮。
- 采集器界面常驻显示「最近一次采集时间 / 通道状态 / 待处理失败数」。
- 清空本地数据（spool + 附件 + 采集库）有二次确认，并提示「主程序已入库记录不受影响」。

### 7. 第三方项目的使用边界

- **Moect**（GPL-3.0，Windows 微信 4.x 导出工具）：仅作为 `file_bridge` 的**人工导出源**参考与文档说明。**不复制其代码、不静态链接、不作为运行时依赖**——GPL-3.0 与主程序许可不兼容，且它的适配随时会随微信升级失效。
- **microsoft/winappcli**：仅作为开发期 UI 自动化工具（`winapp ui` / `find-ui`）的参考，采集器运行时**不得**依赖它在用户机器上存在。
- 任何 `local_db` 实现只读他人导出/本地库格式，遵守「副本只读、key 不落盘」。

## Testing Decisions

- 采集器**不新增自动化测试目标**（`docs/adr/0001-automated-coverage-boundary.md` 的边界仍成立）。它的可判定性来自两件事：
  1. `forgefin-collector --dry-run` **自检模式**：不写 spool，只打印「将采集的会话、每条通道的可用性、预计条数、目录权限探测结果」，供验收时逐条核对；
  2. 人工走查下方验收条件清单。
- 契约的正确性由主程序侧承接：`chat_ingest.md` 用**契约 fixture 文件**（手写 JSONL，不依赖采集器存在）做 `cargo test -p forgefin` 的绿线。也就是说，采集器写错契约会在主程序测试里立刻红。
- 若将来要给采集器加自动化，先改 ADR-0001，再改本节的 Testing Decisions。

## Acceptance Criteria

- [ ] 安装后首次启动显示告知页；未勾选同意时，「开始采集」不可用；勾选后 `consent_log` 留下时间与文案版本。
- [ ] 会话白名单默认为空；未勾选的会话在 `--dry-run` 与正式采集的结果中都不出现。
- [ ] 历史初始化能按「近 30 天 / 近 12 个月 / 全部」三个选项之一采集，且批次 `manifest.mode = "history"`。
- [ ] 手动增量：连续点两次「采集」，第二次对无新消息的会话产出 0 条，且不重复上次已产出的 `msg_uid`。
- [ ] 定时增量默认关闭；开启后可设 ≥15 分钟间隔，到点自动产出 `mode = "scheduled"` 的批次；关闭后不再产出。
- [ ] 同一时刻只能有一个采集实例：手动启动第二次时，第二个进程退出并提示「已有采集在进行」，不产生并发写入。
- [ ] 每个批次目录下不存在残留的 `.jsonl.part`（进程被强杀后重启，旧 `.part` 被识别为未完成并忽略/清理）。
- [ ] 产出的每行 JSON 含契约要求的全部必填字段，`schema_version = 1`，`sent_at` 为 `YYYY-MM-DD HH:MM:SS`。
- [ ] 每个批次的 `manifest.json` 的 `message_count` 与实际行数一致；`error_count` 与 `error/<batch_uid>.json` 条目数一致。
- [ ] 附件按 sha256 落在 `media/`，同一附件在两个会话出现时只存一份；消息里 `rel_path` 可解析到实际文件。
- [ ] 超过 50 MB 的附件不入库，消息仍产出，且 `raw_ext.attachment_skipped` 说明原因。
- [ ] 采集器对客户端数据库为只读：采集过程中客户端库文件的 `mtime`/大小不变；临时副本在采集结束后被删除。
- [ ] 解密 key 不出现在 spool、采集器日志、`collector_state.db` 任何位置（可用字符串搜索核对）。
- [ ] 通道不可用时，采集器界面与 `manifest` 均标注 `degraded`，不出现「0 条 = 没有新消息」的静默成功。
- [ ] 采集器不监听任何 TCP/UDP 端口（`netstat -ano` 核对），除更新检查外无外联。
- [ ] 采集器崩溃/被强杀后，主程序仍能正常启动、录凭证、出报表。
- [ ] 保留期到期后过期批次与附件被删除，`consent_log` 与采集日志保留。
- [ ] 「清空本地采集数据」有二次确认，执行后 `outbox/` 与 `collector_state.db` 的业务数据清空；主程序中已入库的记录不受影响。
- [ ] `file_bridge` 通道能读取 Moect 导出的 JSONL/CSV 并归一化为同一契约（不需要 Moect 代码）。
- [ ] 全部功能在**断网**环境下可用（更新检查关闭时）。

## Out of Scope

- 把消息变成会计凭证（见 `chat_ingest.md`，且永远需要人工确认）。
- 实时消息推送 / 进程内 Hook / 消息撤回拦截 / 已读未读状态。
- 采集「所有会话」「所有员工」的全量企业监控；不做 MDM、不做驱动级采集。
- 钉钉群聊的官方全量拉取（开放平台无通用接口）；钉钉只通过 `file_bridge`（审批单导出、手工导出）接入。
- 企业微信「会话内容存档」官方 SDK（需企业认证与存档开通，属独立通道，另立规格）。
- 云端 LLM / OCR 服务、任何付费 API。
- macOS / Linux 客户端（企业微信存档 SDK 也无 macOS；本文档只承诺 Windows）。
- 采集器自身的自动更新分发、企业批量部署（MSI/GPO）。

## Further Notes

- 命名对齐 `CONTEXT.md`：**采集器**指本文的独立程序；**归一化消息**指第 3 节契约的一行；**报销事项**指主程序从消息里提取出的待确认业务条目（不是凭证）。
- 与现有代码的落差（本文不修）：`src/pages/business/chat_records.rs:12` 已硬编码 `SOURCE_TYPE = "chat_record"`，但 `src-tauri/src/db/schema.rs` 的 `init_source_types` 只注册了 `bank_flow / order_flow / pos_flow / summary_flow`，`src-tauri/src/commands/raw.rs` 的 `target_fields` / `detect_source_type` 也没有 chat 分支。这些属 `chat_ingest.md` 的范围。
- 若 `local_db` 通道长期无法稳定（客户端升级频繁），应把 v1 收敛为 `file_bridge + ui_snapshot`，并把微信侧适配交给第三方工具（如 Moect）——这是可接受的降级，不是失败。
- 合规上仍需在部署侧准备员工告知/同意材料；本文只约束程序行为，不替代法务意见。
