# 依赖升级（Rust 工具链 / Tauri 2.13 / Leptos 0.8.23）

日期：2026-12-01

## 一、Rust 工具链

本机 `stable` 工具链此前处于「部分安装」损坏状态（`~/.rustup/toolchains/stable-*/` 下只剩空 `lib/`，`rustc` / `cargo` 组件缺失，`rustc --version` 直接报错）。本轮通过 `rustup update stable` 自动修复：

| 项目 | 升级前 | 升级后 |
|---|---|---|
| rustc | 损坏（无法读取版本） | 1.100.1 (2026-11-25) |
| cargo | 损坏 | 1.100.1 |
| rustup | 1.29.0 | 1.29.3 |
| targets | wasm32-unknown-unknown / x86_64-unknown-linux-gnu | 不变 |

## 二、Cargo 依赖

### 前端 crate（根 `Cargo.toml`，`forgefin-ui`）

| 依赖 | 升级前 | 升级后 |
|---|---|---|
| leptos | 0.8.19 | 0.8.23（含 leptos_macro 0.8.16 → 0.8.20） |
| wasm-bindgen | 0.2.125 | 0.2.130 |
| wasm-bindgen-futures | 0.4.75 | 0.4.80 |
| js-sys | 0.3.102 | 0.3.107 |
| web-sys | 0.3.102 | 0.3.107 |
| lucide-leptos | 3.23.0 | 3.63.0 |

### 后端 crate（`src-tauri/Cargo.toml`，`forgefin`）

| 依赖 | 升级前 | 升级后 |
|---|---|---|
| tauri | 2.11.3 | 2.13.0 |
| tauri-build | 2.6.3 | 2.8.0 |
| tauri-plugin-dialog | 2.7.2 | 2.9.0 |
| tauri-plugin-opener | 2.5.4 | 2.7.3 |
| tauri-plugin-window-state | 2.4.1 | 2.5.1 |

传递依赖同步抬升：wry 0.55.1 → 0.58.2、webkit2gtk 2.0.2 → 3.0.0、webview2-com 0.38 → 0.39、window-vibrancy 0.6 → 0.8。

### 全局工具

`cargo install tauri-cli --version "^2.13"`：tauri-cli 2.2.5 → 2.13.0，`cargo tauri info` 显示三者版本一致。

## 三、升级引起的不兼容修复

1. **`syn` 大小版本冲突（导致 `cargo check` 失败）**
   leptos 0.8.23 拉入 `leptos_macro 0.8.20` / `attribute-derive 0.11`（`syn` 3.x），而锁文件里的 `server_fn_macro_default 0.8.5` 仍用 `syn` 2.x，`server_fn_macro_default` 编译报 `syn::path::Path: syn::parse_quote::ParseQuote` 未满足。
   修复：`cargo update -p server_fn_macro_default` → 0.8.6（改用 `syn ^3.0`，与 leptos 宏侧一致）。

2. **图标重命名（lucide-leptos 3.23 → 3.63）**
   - `Trash2` → `Trash`：字形完全一致（`trash_2.rs` 与新 `trash.rs` 的 path 数据相同），仅导出名变化。涉及 `contacts.rs`、`company_management.rs`、`settings.rs`、`voucher.rs`、`voucher_entry.rs`、`accounts.rs`、`data_summary.rs`。
   - `Building2` → `Building`：3.63.0 的包内仍带 `building_2.rs` 但 `lib.rs` 未声明导出的上游打包缺陷，只能改用规范名 `Building`。字形由「带门廊的楼房」变为「点窗楼宇」，语义不变（用于 `src/components/icon.rs` 的 `"building"` 映射）。

## 四、验证

| 命令 | 结果 |
|---|---|
| `cargo fmt` | 通过 |
| `cargo check --workspace --all-targets` | 0 errors，20 warnings（均为既有的 dead code / unused import） |
| `cargo check -p forgefin-ui --target wasm32-unknown-unknown` | 0 errors |
| `cargo build -p forgefin` | 0 errors（webkit2gtk 3.0 系统库链接正常） |
| `trunk build` | 成功，自动下载并使用 wasm-bindgen-cli 0.2.130 |

警告数由升级前的 21 条降为 20 条（`proc-macro-error2` 的 future-incompat 警告随 Tauri 升级消失）。

## 五、未处理项（后续可选）

| 依赖 | 当前 | 最新 | 说明 |
|---|---|---|---|
| rusqlite | 0.40.1 | 0.43.0 | 跨 3 个 minor，需核对 `params!` / statement API，单独一个 ticket |
| dirs | 6.0.0 | 7.0.0 | 主版本跃迁，需核对 `BaseDirs` API |
| sha2 | 0.10.9 | 0.11.3 | 随 digest 0.11 跃迁，`Digest` trait 用法需复核 |
| uuid / rust_decimal / tokio / serde / serde_json | — | 有 patch 级更新 | 低风险，可在下次例行 `cargo update` 内一并带上 |
| leptos | 0.8.23 | 0.9.0-rc1 | 仍在 RC，不建议生产分支跟进 |
