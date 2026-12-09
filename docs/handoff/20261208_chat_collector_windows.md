# 交接：聊天采集器（在 Windows 上开工）

> 交接日期：2026-12-08 ｜ 接手环境要求：**Windows 10 1809+ / Windows 11 x64**（不是 WSL）
> 权威规格：`docs/spec/raw-data/chat_collector.md`（采集器）、`docs/spec/raw-data/chat_ingest.md`（主程序侧）
> 工单：`TODO.md` Phase 6（6.1–6.19）｜ 架构决策：`docs/adr/0002-chat-collector-isolation.md`
> 本文只是**开工说明**，不定义任何验收标准。文内与 spec 冲突时，一律以 spec 为准。

---

## 0. 为什么必须切到 Windows

当前开发机是 WSL2 Linux（`Linux KAIFAPC 6.18.58.1-microsoft-standard-WSL2`，rustc 1.100.1）。以下四件事在 WSL 里做不了或不可靠：

| 做不了的事 | 原因 |
|---|---|
| UI Automation 读聊天窗口 | 需要 Windows COM（`IUIAutomation`），WSL 侧只能跨进程访问 `\\wsl$`，拿不到桌面会话 |
| 确认微信/企业微信本地库是否只读 | 需要真实客户端数据目录与真实文件锁行为 |
| 定时增量 | 需要 Windows 任务计划程序（`schtasks`），WSL 没有 |
| 单实例互斥量行为核对 | `Global\` 命名内核对象只存在于 Windows |

**结论**：6B（6.11–6.19）全部在 Windows 上做；6A（6.1–6.10）理论上 Linux 也能写，但为了不在两条机器间来回搬代码，建议**整套在 Windows 上做**。

> 不要在 WSL 里交叉编译到 `x86_64-pc-windows-msvc`：`windows` crate 的 COM 绑定、UI Automation、`rusqlite` bundled 的 C 工具链都会把你拖进链接器地狱，收益为零。

---

## 1. 环境准备（Windows 侧，按顺序）

```powershell
# 1.1 Rust（MSVC 工具链，与仓库当前版本对齐 1.100.1）
winget install Rustlang.Rustup
rustup default stable-msvc
rustup show            # 期望 host = x86_64-pc-windows-msvc

# 1.2 VS Build Tools（C++ 桌面开发 + Windows 10/11 SDK）——rusqlite bundled 与 UIAutomation 都需要
winget install Microsoft.VisualStudio.2022.BuildTools

# 1.3 WebView2（主程序 Tauri 需要；Win11 已内置）
winget install Microsoft.EdgeWebView2Runtime

# 1.4 前端工具链（主程序 `cargo fmt`/`cargo check` 需要 workspace 能解析）
winget install OpenJS.NodeJS.LTS
cargo install trunk --locked

# 1.5 测试用客户端（至少各装一个，用测试账号登录）
#     微信 4.x / 企业微信 4.x / 钉钉 7.x
```

**代码放哪**：不要直接在 `\\wsl$\...` 路径上构建（文件锁 + 大小写 + 增量编译都会出问题）。把仓库 clone 或复制到 Windows 本地盘，例如 `D:\work\ForgeFin`。

**基线自检**（必须在动手前全绿，否则先修环境）：

```powershell
cd D:\work\ForgeFin
cargo fmt --check
cargo check
cargo test -p forgefin          # 期望 35 passed / 2 ignored（见 TODO.md Phase 0.0）
```

若 `cargo test` 数量不符，先读 `docs/changelogs/20261208_test_infrastructure_phase0_0.md`，不要在这个状态下开工。

**测试数据准备**（手工，一次性）：

1. 建 1 个测试微信群名形如 `测试-报销-YYYYMMDD`，拉 2 个同事账号；
2. 在群里发 5 条消息覆盖：纯文本金额、金额+发票号、图片附件、无金额闲聊、同一金额出现两次（用于置信度扣分）；
3. 企业微信/钉钉各建一个同样的群（验证 `channel` 不串）。

---

## 2. 开工顺序与每票的完成定义

严格按 `TODO.md` 的阻塞边推进。**每票完成时必须**：测试先红后绿 → `cargo fmt` → `cargo check` → `cargo test -p forgefin` 全绿 → 勾 `[x]`。

### 第一批（必做，无外部依赖）

| 票 | 落点 | 完成定义 |
|---|---|---|
| 6.1 | `src-tauri/tests/fixtures/chat/*.jsonl`、`src-tauri/src/commands/chat_contract.rs` | 5 个夹具 + `parse_line`/`validate_line`/`check_schema_version` 三个纯函数，单测覆盖「正常/缺字段/版本 2/`.part` 忽略/附件缺失」 |
| 6.2 | `src-tauri/src/db/schema.rs` 的 `init_source_types`；`src-tauri/src/commands/raw.rs` 的 `target_fields`、`detect_source_type` | 新建公司库后 `source_types` 含 `chat_record`/`reimbursement`；文件名含 `chat`/`聊天` 能被识别 |
| 6.3 | `src-tauri/src/commands/chat_ingest.rs` + `schema.rs` 建表 | `ingest_spool_core` 幂等：同批次二次调用 `skipped_batch`；同 `msg_uid` 跨批次跳过；`schema_version=2` 整批拒绝 |

6.1–6.3 是**整条链的地基**，在此之前不要动页面。

### 第二批（主程序侧收口）

6.4 附件 → 6.5 识别规则 → 6.6 审计/公司隔离 → 6.7 命令 + `src/ipc.rs` → 6.8 三栏页面 → 6.9 空态 → 6.10 确认与追溯。

页面视觉基线只有一个：`docs/uidesign/chat-records.html`（三栏：会话列表 / 消息流 / 提取结果）。样式只用语义 token，见 `docs/uidesign/DESIGN.md`。

### 第三批（采集器，Windows 专属）

6.11 骨架 → 6.12 归一化与原子写 → 6.13 `file_bridge` **或** 6.14 `ui_snapshot` → 6.15 游标 → 6.16 定时 → 6.17 附件与保留 → 6.18 合规走查。6.19 可选。

> **先做 6.13（file_bridge）验证整条链路**：不碰客户端、不碰 COM，一天内就能让主程序看到真实数据。6.14（UI Automation）再单独攻。

---

## 3. 要创建/修改的文件清单

### 主程序（`forgefin`）

```
src-tauri/tests/fixtures/chat/
    ok_5_messages.jsonl          # 5 条正常消息（含 1 条 image + 附件）
    dup_batch.jsonl              # 与上者 msg_uid 高度重合，用于行级去重
    bad_missing_sent_at.jsonl    # 1 行缺 sent_at，其余正常
    bad_schema_v2.jsonl          # schema_version = 2
    dangling_attachment.jsonl    # rel_path 指向不存在的 media 文件
src-tauri/src/commands/chat_contract.rs   # 新：解析/校验/版本判定（纯函数）
src-tauri/src/commands/chat_ingest.rs     # 新：ingest_spool_core、识别规则、确认/忽略
src-tauri/src/commands/mod.rs             # 改：注册两个新模块
src-tauri/src/db/schema.rs                # 改：4 张新表 + init_source_types 两项
src-tauri/src/commands/raw.rs             # 改：target_fields / detect_source_type chat 分支
src/ipc.rs                                # 改：7 个命令的前端封装（camelCase 参数）
src/pages/business/chat_records.rs        # 重写：三栏
```

`chat_records.rs` 现有的 `SOURCE_TYPE = "chat_record"` 常量可以保留，但它查的是 `source_records`；新页面应以 `list_chat_conversations` / `list_chat_messages` 为主，`source_records` 只用于「原始凭证」通用页。

### 采集器（独立 workspace）

```
Cargo.toml                          # 改：workspace 增加 exclude = ["collector"]
collector/Cargo.toml                # 新：自有 [workspace] 表，不依赖 forgefin_lib / tauri
collector/src/main.rs               # 新：CLI（--dry-run / --collect / --once）+ 托盘入口
collector/src/state.rs              # 新：collector_state.db（白名单、游标、consent_log、采集日志）
collector/src/contract.rs           # 新：归一化结构体（与 spec 第 3 节逐字段对齐）+ 序列化
collector/src/spool.rs              # 新：.part → rename 原子写、manifest、media/<sha256>
collector/src/channel/file_bridge.rs
collector/src/channel/ui_snapshot.rs   # #[cfg(windows)]
collector/src/channel/mod.rs           # 非 windows 平台给出 Unsupported 桩
```

**关键约束**：`collector/` 是**独立 workspace**，根 `Cargo.toml` 用 `exclude = ["collector"]` 排除。这样根目录 `cargo check` 不编译它，它崩了也不阻断主程序发布。不要把它加进 `members`。

---

## 4. 契约速查（写代码时照抄，勿改字段名）

spool 根：`%LOCALAPPDATA%\ForgeFin\collector\outbox\`

```
outbox/
  <batch_uid>.jsonl          # 一行一条消息
  <batch_uid>.manifest.json
  media/<sha256>.<ext>
  error/<batch_uid>.json
```

完整一行样例（可直接作为 `ok_5_messages.jsonl` 的第一行）：

```json
{"schema_version":1,"channel":"wechat","conv_uid":"wechat:group:12345678@chatroom","conv_name":"测试-报销-20261208","conv_type":"group","msg_uid":"wechat:12345678@chatroom:7788123","sender_name":"张*","sender_uid":"wechat:wxid_abc","sent_at":"2026-10-31 10:02:11","msg_type":"text","body":"今天现金收 3,280.00，收据 20261031-07，客户陈女士。","quote_uid":null,"attachments":[],"raw_ext":{"source":"local_db","client_version":"4.0.6"}}
```

图片行：

```json
{"schema_version":1,"channel":"wechat","conv_uid":"wechat:group:12345678@chatroom","conv_name":"测试-报销-20261208","conv_type":"group","msg_uid":"wechat:12345678@chatroom:7788124","sender_name":"张*","sender_uid":"wechat:wxid_abc","sent_at":"2026-10-31 10:23:05","msg_type":"image","body":"[图片]","quote_uid":null,"attachments":[{"sha256":"9f2c0b…","name":"微信收款截图.jpg","mime":"image/jpeg","size":159744,"rel_path":"media/9f2c0b….jpg"}],"raw_ext":{"source":"local_db"}}
```

硬规则（写错会被主程序测试打回）：

- `sent_at` 固定 `YYYY-MM-DD HH:MM:SS`，本地时间，**无时区后缀**，不做换算；
- `amount` 不在契约里——金额永远由主程序从 `body` 识别，采集器不许猜；
- `schema_version` 只增不改语义；
- 原子写：先 `<batch_uid>.jsonl.part` → `fsync` → `rename`；
- 单批次 ≤ 5000 行，超出切多个文件；
- `media/` 按 `sha256` 命名，同哈希只写一次；附件只取 `basename`，防路径穿越；单文件 50 MB 上限。

---

## 5. 严禁事项（踩了要返工）

1. **不复制 Moect 代码、不静态链接**（GPL-3.0，许可不兼容）。只能作为「人工导出源」读它导出的 JSONL/CSV。
2. **不注入进程、不 Hook、不改客户端 DLL**；不改客户端数据库（只读副本，读完删）。
3. **解密 key 不落盘、不进日志、不进 spool**。
4. **采集器不开端口、主程序不 spawn 采集器**。
5. **报销事项永远不写 `vouchers` / `voucher_entries`**；唯一出凭证入口仍是「数据汇总 → 凭证草稿」。
6. **不把 `collector` 加进根 workspace 的 `members`**。
7. 页面不写自动化测试（`docs/adr/0001`）；后端逻辑必须有 `cargo test -p forgefin` 覆盖。
8. 金额只用 `rust_decimal` + 整数分；日期用 `chrono`；不用 `unwrap()` 处理用户输入。

---

## 6. 验证命令速查

```powershell
# 主程序硬门禁（每票都要跑）
cargo fmt
cargo check
cargo test -p forgefin

# 采集器（在 collector/ 目录里，独立 workspace）
cd collector
cargo run -- --dry-run                 # 不写任何文件，只打印将采集什么
cargo run -- --collect --mode history  # 写一个批次到 outbox/
Get-ChildItem "$env:LOCALAPPDATA\ForgeFin\collector\outbox" | Select Name,Length

# 采集器只读核对（6.18）
(Get-Item "$env:USERPROFILE\Documents\xwechat_files\*\db_storage\*.db").LastWriteTime   # 采集前后不变

# 无端口核对（6.18）
Get-NetTCPConnection -OwningProcess (Get-Process forgefin-collector).Id

# 单实例互斥（6.16）
Start-Process forgefin-collector.exe -ArgumentList "--collect"; Start-Process forgefin-collector.exe -ArgumentList "--collect"
# 期望：第二个进程立即退出并提示「已有采集在进行」
```

> `xwechat_files` 是微信 4.x 的数据目录**参考位置**（`%USERPROFILE%\Documents\xwechat_files\<wxid>\db_storage\`）。现场以实际客户端版本为准，**不要把它写死进代码或文档的验收条件里**；6.19 是可选票，做不了就跳过，用 `file_bridge` 交付 v1。

---

## 7. 交接时需要确认的开放问题

这些答案会影响实现细节，**开工前问一次**（问不到就按括号里的默认值走）：

| # | 问题 | 默认取值 |
|---|---|---|
| 1 | 客户用的是企业微信/钉钉**企业版**，还是个人版？ | 默认个人版 → v1 只承诺 `file_bridge` + `ui_snapshot` |
| 2 | 报销有没有审批流（钉钉审批 / 企微审批）？ | 默认没有 → 聊天是主数据源；有则改接审批 API 优先级更高 |
| 3 | 采集器界面形态：托盘 + 设置窗口，还是纯命令行？ | 默认**托盘 + 最小设置页**（白名单勾选必须可视化，命令行做不到） |
| 4 | 客户是否能接受「每次采集时自动把客户端窗口切到目标会话」？ | 默认可以（`ui_snapshot` 需要驱动翻页），但必须显式开关 |
| 5 | 附件是否要复制进公司库备份范围？ | 默认不复制：主程序只记录路径与哈希，`attachments.file_path` 指向 spool |

---

## 8. 回报方式

每票收尾：

1. `cargo fmt` + `cargo check` + `cargo test -p forgefin` 全绿；
2. `TODO.md` 勾 `[x]`；
3. 写 `docs/changelogs/YYYYMMDD_<feature>.md`（命名见 `AGENTS.md` Changelog Rules），说明：票号、改了哪些文件、测试覆盖了哪几条验收条件、遗留问题；
4. 如果实现了与 spec 不同的决定，**先改 spec 再改代码**（`docs/sdd-quickstart.md` 铁律：每段只有一个权威载体）。

Phase 6 全部完成后，`docs/spec/raw-data/chat_collector.md` 与 `chat_ingest.md` 的验收条件清单应能被逐条打勾；打不勾的条目要么改 spec（并说明理由），要么开新票，不许「口头完成」。
