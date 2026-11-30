# ForgeFin Windows 原生开发指南

本文说明如何在项目源码位于 WSL Debian 时，在 Windows 主机上使用 VS Code 或 PowerShell 构建并运行 ForgeFin 的 Windows 桌面版。

## 先理解运行位置

VS Code 窗口显示在 Windows 桌面上，不代表终端命令也运行在 Windows。使用 **Remote - WSL** 打开的窗口中，终端和远程扩展运行在 WSL 里；在那里执行 `cargo tauri dev` 会构建 Linux 程序。VS Code 官方文档说明，WSL 窗口中的操作和终端命令运行在 WSL 环境。[VS Code：Developing in WSL](https://code.visualstudio.com/docs/remote/wsl)

本项目的 Tauri 配置会在开发时运行 `trunk serve --port 5175 --address 0.0.0.0`，并连接 `http://localhost:5175`。[tauri.conf.json](../../src-tauri/tauri.conf.json) 因此，稳定的 Windows 开发方式是：

1. 在 Windows 文件系统（例如 `C:\src\ForgeFin`）准备一份工作副本。
2. 在 Windows 本地 VS Code 窗口或 PowerShell 中进入该目录。
3. 使用 Windows Rust 工具链运行 `cargo tauri dev`。

不要直接从 WSL 的 `/home/...` 路径运行 Windows 构建。Windows 访问 WSL 的 UNC 路径（例如 `\\wsl.localhost\Debian\home\...`）时，Tauri 启动的子进程可能无法正确处理当前目录。对本项目的实际尝试中，Trunk 因此找不到配置文件；在 Windows NTFS 工作副本中构建则成功。

## 一、一次性安装 Windows 构建依赖

在 Windows 上安装以下组件：

1. **Visual Studio Build Tools**：安装器中选择 **Desktop development with C++** 工作负载。Tauri 的 Windows 开发需要 Microsoft C++ Build Tools。
2. **Microsoft Edge WebView2 Runtime**：Windows 10 1803 及以后版本通常已包含；若启动时报缺失，再安装 Evergreen Runtime。
3. **Rust stable（MSVC 工具链）**：安装 [rustup](https://www.rust-lang.org/tools/install) 后，在 PowerShell 更新工具链并添加本项目的 WASM target：

   ```powershell
   rustup update stable
   rustup default stable-x86_64-pc-windows-msvc
   rustup target add wasm32-unknown-unknown
   ```

   项目依赖中包含 edition 2024 的 crate 时，Cargo 至少需要 1.85。安装完成后可用 `cargo --version` 检查。
4. **Trunk 和 Tauri CLI**：如果命令尚不存在，可安装：

   ```powershell
   cargo install trunk --locked
   cargo install tauri-cli --version "^2" --locked
   ```

   Trunk 用于构建 Leptos/WASM 前端；Tauri CLI 的 `dev` 命令会运行应用、使用 `devUrl`，并执行 `beforeDevCommand`。[Tauri：CLI `dev`](https://v2.tauri.app/reference/cli/#dev) · [Trunk](https://trunkrs.dev/)
5. **Git for Windows**，用于获取和同步代码。
6. **Node.js/npm（可选）**：只在要运行项目 Tailwind 脚本（如 `npm run build-css`）时需要。本项目的 Tauri 开发前置命令本身是 Trunk，不是 npm。[package.json](../../package.json)

Tauri 官方列出的 Windows 必需系统依赖是 C++ Build Tools 与 WebView2；MSI 安装包另有可选的 VBScript 要求，本地 `cargo tauri dev` 不需要为此修改 Windows 可选功能。[Tauri：Windows prerequisites](https://v2.tauri.app/start/prerequisites/#windows)

## 二、准备 Windows 本机工作副本

推荐使用 Windows NTFS 目录作为原生构建工作区，而不是让 Windows 工具直接从 WSL 文件系统构建。下面以 PowerShell 为例：

```powershell
New-Item -ItemType Directory -Force C:\src | Out-Null
git clone https://github.com/cmacro/ForgeFin.git C:\src\ForgeFin
Set-Location C:\src\ForgeFin
```

如果仓库需要身份验证，请使用你已配置的 Git 凭据方式。

WSL 和 Windows 是两份独立的工作副本。要把 WSL 中的改动带到 Windows：

1. 在 WSL 副本中提交并推送到远程 Git 仓库。
2. 在 Windows PowerShell 中拉取同一个分支：

   ```powershell
   Set-Location C:\src\ForgeFin
   git switch main
   git pull --ff-only
   ```

如果你在功能分支上开发，请将 `main` 替换成对应分支。不要在两份工作副本中同时修改同一个分支的同一批文件；先提交/同步，再切换环境。

## 三、用 PowerShell 启动 Windows 桌面应用

在 Windows PowerShell 中进入 Windows 工作副本，确认工具链，然后启动：

```powershell
Set-Location C:\src\ForgeFin

where.exe cargo
rustc -vV
cargo --version
trunk --version
cargo tauri --version
rustup target list --installed

cargo tauri dev
```

`rustc -vV` 的 host 应为 `x86_64-pc-windows-msvc`，并且已安装 `wasm32-unknown-unknown` target。首次构建需要下载和编译依赖，之后会快很多。

保持该 PowerShell 窗口运行；开发服务器和 Tauri 的热重载由这个前台命令管理。按 `Ctrl+C` 会停止开发会话。

本项目的 [Makefile](../../Makefile) 也提供 `windows-dev` 目标，其命令等同于 `cargo tauri dev`：

```powershell
make windows-dev
```

只有在 Windows 上安装并正确配置了 GNU Make 时才使用此别名。Windows 自带的 `nmake` 或其他同名 `make.exe` 不一定兼容 GNU Make；不确定时直接运行 `cargo tauri dev`。

## 四、在 Windows 版 VS Code 中启动

1. 安装并打开 Windows 版 VS Code。
2. 从 **Windows PowerShell** 打开 Windows 工作副本：

   ```powershell
   code C:\src\ForgeFin
   ```

3. 确认 VS Code 左下角没有 `WSL: Debian` 等远程标识。若当前窗口是 WSL Remote 窗口，请另开一个 Windows 本地 VS Code 窗口，再打开 `C:\src\ForgeFin`。
4. 在该窗口选择 **Terminal → New Terminal**，确认终端是 PowerShell，路径位于 `C:\src\ForgeFin`。
5. 在 VS Code 集成终端运行：

   ```powershell
   cargo tauri dev
   ```

本项目推荐在集成终端执行该命令，而不是直接按 F5：F5 需要另外配置 Rust 调试器，且不是启动 Tauri 前端开发服务器的等价操作。Rust Analyzer 可用于编辑和代码分析，但它不会改变终端所使用的操作系统。

## 五、通过本地代理下载依赖（如有需要）

如果 Windows 工具链无法访问 crates.io 或 Rust 下载服务器，并且代理在 **Windows 主机** 的 `127.0.0.1:10818` 监听，可在同一个 PowerShell 会话中设置临时代理：

```powershell
Test-NetConnection 127.0.0.1 -Port 10818
$env:HTTP_PROXY = "http://127.0.0.1:10818"
$env:HTTPS_PROXY = $env:HTTP_PROXY

rustup update stable
Set-Location C:\src\ForgeFin
cargo tauri dev
```

环境变量只对当前 PowerShell 及其子进程有效；在 VS Code 集成终端使用时，也要在该终端单独设置。代理必须能从 Windows 主机访问，WSL 内部的 `127.0.0.1` 与 Windows 主机的 `127.0.0.1` 不应默认视为同一个监听地址。

## 常见问题

| 现象 | 检查与处理 |
|---|---|
| 日志显示 Linux、GTK 或 WebKitGTK | 当前命令是在 WSL 中运行。打开 Windows 本地 VS Code 窗口或 Windows PowerShell，并进入 `C:\src\ForgeFin`。 |
| `edition2024` 不受支持 | 执行 `rustup update stable`，确认 `cargo --version` 至少为 1.85。 |
| 找不到 `wasm32-unknown-unknown` | 执行 `rustup target add wasm32-unknown-unknown`。 |
| 找不到 `link.exe`、`cl.exe` 或 MSVC linker | 安装 Visual Studio Build Tools 的 **Desktop development with C++** 工作负载，然后重新打开终端。 |
| WebView2 初始化失败 | 安装/修复 Microsoft Edge WebView2 Evergreen Runtime。 |
| Trunk 找不到 `Trunk.toml` 或工作目录异常 | 检查路径是否位于 `C:\...`；不要从 `\\wsl.localhost\...` UNC 路径启动构建。 |
| 端口 5175 已占用 | 运行 `Get-NetTCPConnection -LocalPort 5175 -State Listen` 查看进程 PID，确认后再关闭占用进程，或停止另一份 ForgeFin 开发服务。 |
| `cargo tauri` 或 `trunk` 未识别 | 重新打开终端并检查 `C:\Users\<用户名>\.cargo\bin` 是否在 Windows `PATH` 中；必要时安装对应 CLI。 |

## 官方资料

- [VS Code：Developing in WSL](https://code.visualstudio.com/docs/remote/wsl) — WSL Remote 窗口中的命令和扩展运行位置。
- [Tauri v2：Prerequisites](https://v2.tauri.app/start/prerequisites/) — Windows C++ Build Tools、WebView2 和 Rust 依赖。
- [Tauri v2：CLI `dev`](https://v2.tauri.app/reference/cli/#dev) — `tauri dev` 的开发模式行为。
- [Rustup：Installation](https://rust-lang.github.io/rustup/installation/index.html) — Windows Rustup 安装路径与工具链管理。
- [Trunk](https://trunkrs.dev/) — Trunk 前端构建工具。
