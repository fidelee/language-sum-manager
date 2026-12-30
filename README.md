<h1 align="center">Language Sum Manager · lsm</h1>

<p align="center">
  <a href="https://github.com/fidelee/language-sum-manager/releases/tag/v0.1.5"><strong>v0.1.5</strong></a>
  · macOS / Linux / Windows · x64 / ARM64<br><br>
  在终端输入 <code>lsm</code>，从 83 种语言和开发工具中选择一个，查看版本并安装。<br>
  同一台电脑上，老项目继续用 Node.js 20，新项目用 Node.js 22。
</p>

<p align="center">
  <a href="#一键安装"><strong>一键安装最新版</strong></a>
  · <a href="#手动安装">六个平台下载</a>
  · <a href="#怎样从旧版升级">从旧版升级</a>
  · <a href="#交互选版">交互选版</a>
  · <a href="docs/usage.md">使用手册</a>
  · <a href="docs/tools.md">83 项工具速查</a>
  · <a href="docs/plugin-switch.md">Linux 与 Windows 实测</a>
  · <a href="#常见问题">常见问题</a>
</p>

## 一键安装

复制对应命令即可安装 GitHub 上的[最新正式版](https://github.com/fidelee/language-sum-manager/releases/latest)。脚本自动识别系统和 x64 / ARM64 架构，下载并核对 SHA-256。无需登录 GitHub、安装 Git 或编译 Rust。

**macOS / Linux**

```sh
curl -fsSL https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.sh | sh
```

**Windows · PowerShell（已实测 PowerShell 7）**

```powershell
irm https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.ps1 | iex
```

看到 `Installed` 后，**重新打开同一种终端**。运行 `lsm --version` 查看版本，`lsm plugins` 列出可用工具，输入 `lsm` 打开交互菜单。已有旧版时，安装器会保留原文件，请按[升级说明](#怎样从旧版升级)确认替换。

[查看一键安装实测](docs/verification.md#一键安装实测) · [手动下载指定平台的安装包](#手动安装) · [Wine 兼容安装](#wine-兼容安装)

> **在 Wine 里运行 Windows ARM64 版时**，请用 [Wine 专用的 PowerShell 启动命令](#wine-兼容安装)，避免 PowerShell 在安装脚本执行前异常退出。Windows 两种架构均用 Wine 实测，尚未在原生 Windows 上验证。

<details>
<summary><strong>安装位置、环境要求和脚本说明</strong></summary>

- macOS 和 Linux 默认安装到 `~/.local/bin/lsm`，Windows 安装到 `$HOME\.local\bin\lsm.exe`。可重复安装同一版本。
- macOS 和 Linux 需要 `curl`、`tar`、`awk`，以及 `sha256sum` 或 `shasum`。Linux 要求 glibc 2.28 或更高版本。支持 Bash、zsh 和 Fish。
- Windows 请在 PowerShell 中运行，使用的终端需要允许执行可信的本地脚本。安装器会更新用户 PATH，并将初始化命令写入当前 PowerShell 的 `$PROFILE`。
- [Unix 脚本](install.sh)和 [PowerShell 脚本](install.ps1)先读取[最新校验清单](https://github.com/fidelee/language-sum-manager/releases/latest/download/SHA256SUMS)，再按清单中的版本号下载对应安装包。若不希望直接执行在线脚本，可选择[手动安装](#手动安装)。
- 在源码根目录也可运行 `sh install.sh` 或 `.\install.ps1`。自定义路径可用 `sh install.sh --setup bash --bin-dir "$HOME/bin"` 或 `.\install.ps1 -BinDir "$HOME\bin"`。

</details>

![lsm 两级菜单示意图。插件页按右方向键查看版本，版本页按 i 安装选中的 Node.js 22.14.0](docs/images/interactive.png)

## 交互选版

运行 `lsm`，两页都会先聚焦搜索框。**回车和 Tab 只切换焦点。** 以安装 Node.js 为例，图中省略了部分列表行。

1. 输入 `node`，按 `Enter` 切到表格，再按 `→` 或空格查看本机可用的版本。
2. 输入 `22.14.0`，按 `Enter` 切到版本表格。也可以留空查看全部结果，用 `↑`、`↓` 选中版本。
3. 确认紫色高亮行，按 `i` 下载并设为当前用户的默认版本。看到 `selected node@22.14.0` 后，运行 `lsm exec -- node -v` 查看结果。

| 在表格中按 | 作用 |
| --- | --- |
| `↑` / `↓`、`k` / `j` | 上下移动 |
| `g` / `G`、`PgUp` / `PgDn` | 跳到首末行、上下翻页 |
| `i`、`l`、`s` | 在版本表中分别设为用户默认、锁定到项目、在临时子终端中使用 |
| `r`、`b` 或 `←` | `r` 重新查询版本。`b` 或 `←` 返回插件表，保留原来的搜索和位置 |
| `Esc` 或 `Ctrl+C` | 退出菜单，回到原来的终端 |

绿色标记表示已安装或当前生效。搜索框中的字母只用于筛选。首次查版本需要联网，版本列表默认缓存 24 小时。菜单与 `lsm search` 使用相同来源，实际可见版本受上游发布、接口限流和系统架构影响。

## 手动安装

打开 [GitHub Releases](https://github.com/fidelee/language-sum-manager/releases/latest)，按系统和架构选择文件。Windows ARM 设备和 Apple Silicon 选 ARM64，64 位 Intel、AMD 设备选 x64。下表是 `v0.1.5` 的固定下载链接。

| 系统 | x64 | ARM64 | 解压后进入安装包目录运行 |
| --- | --- | --- | --- |
| macOS | [Intel · tar.gz](https://github.com/fidelee/language-sum-manager/releases/download/v0.1.5/lsm-0.1.5-x86_64-apple-darwin.tar.gz) | [Apple Silicon · tar.gz](https://github.com/fidelee/language-sum-manager/releases/download/v0.1.5/lsm-0.1.5-aarch64-apple-darwin.tar.gz) | `sh install.sh --setup zsh` |
| Linux | [x64 · tar.gz](https://github.com/fidelee/language-sum-manager/releases/download/v0.1.5/lsm-0.1.5-x86_64-unknown-linux-gnu.tar.gz) | [ARM64 · tar.gz](https://github.com/fidelee/language-sum-manager/releases/download/v0.1.5/lsm-0.1.5-aarch64-unknown-linux-gnu.tar.gz) | `sh install.sh --setup bash` |
| Windows | [x64 · ZIP](https://github.com/fidelee/language-sum-manager/releases/download/v0.1.5/lsm-0.1.5-x86_64-pc-windows-gnullvm.zip) | [ARM64 · ZIP](https://github.com/fidelee/language-sum-manager/releases/download/v0.1.5/lsm-0.1.5-aarch64-pc-windows-gnullvm.zip) | `.\install.ps1 -Setup` |

解压前比对[六份压缩包的 SHA-256](https://github.com/fidelee/language-sum-manager/releases/download/v0.1.5/SHA256SUMS)。macOS 用 `shasum -a 256 文件名`，Linux 用 `sha256sum 文件名`，PowerShell 用 `Get-FileHash 文件名 -Algorithm SHA256`。请通过可信渠道核对摘要。macOS 包未经 Apple 公证，Windows 包未做代码签名。

**从 v0.1.4 升级**　请使用[升级命令](#怎样从旧版升级)。重新打开终端后运行 `lsm --version`，本版应显示 `lsm 0.1.5`。各版本的实测环境、结果和限制见[安装验证记录](docs/verification.md#一键安装实测)。

**手动升级**　解压 `v0.1.5` 后，在表中对应的安装命令末尾添加 `--force`（macOS / Linux）或 `-Force`（Windows）。如果旧版装在自定义位置，请同时指定原安装目录。

### Wine 兼容安装

#### 使用 Windows ARM64 PowerShell

ARM64 版 PowerShell 在 Wine 中偶尔会在脚本开始执行前退出。下方命令在启动 PowerShell 时设置进程参数，并使用[在线安装脚本](install.ps1)分块下载最新的 Windows 安装包。

从 **Linux 终端**运行以下命令。示例使用 Wine 12.0-rc3，Windows ARM64 版 PowerShell 7 解压在 `C:\pwsh`。请按实际位置替换 `C:\pwsh\pwsh.exe`。使用自定义 `WINEPREFIX` 时，先导出该变量，安装、升级和验证都用同一个环境。

**首次安装或重装同一版本**

```sh
DOTNET_GCgen0size=0x8000000 wine 'C:\pwsh\pwsh.exe' -NoProfile -Command 'irm https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.ps1 | iex'
```

**从 v0.1.4 升级**　普通安装会保留已有的不同版本。确认要替换时，运行带 `-Force` 的命令。

```sh
DOTNET_GCgen0size=0x8000000 wine 'C:\pwsh\pwsh.exe' -NoProfile -Command '& ([scriptblock]::Create((irm https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.ps1))) -Force'
```

**验证**　看到 `Installed` 后，用新进程加载用户配置。升级到 `v0.1.5` 后应显示 `lsm 0.1.5`。

```sh
DOTNET_GCgen0size=0x8000000 wine 'C:\pwsh\pwsh.exe' -Command 'lsm --version'
```

`DOTNET_GCgen0size` 只对这次启动生效，用于减少 PowerShell 启动时的垃圾回收。它需要在启动前设置。`-NoProfile` 让安装过程跳过旧的启动配置，验证时再加载它。详见[安装与升级实测](docs/verification.md#一键安装实测)。

#### 不使用 PowerShell

若未安装 PowerShell，或 Wine 报证书链错误、以 `139` 退出，可使用下面的命令。它使用宿主系统的 HTTPS 和解压工具，在当前 Wine 环境中安装 Windows 版 `lsm.exe`。如果需要 Linux 版 lsm，请用[普通安装命令](#一键安装)。

```sh
curl -fsSL https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.sh | sh -s -- --wine
```

需要 `wine` 或 `wine64`、`unzip`、`awk` 和一个校验工具（`sha256sum` 或 `shasum`）。在线安装还需 `curl`。使用自定义 Wine 环境时，先导出对应的 `WINEPREFIX`。安装前会检查 ZIP 和可执行文件的 SHA-256，并通过 Wine 试运行新版本。

**运行**时用 `wine` 加 `Installed` 显示的完整路径，例如 `wine "/home/lsm/prefix/drive_c/users/lsm/.local/bin/lsm.exe" --version`。此模式安装到 Wine 用户的 `%USERPROFILE%\.local\bin\lsm.exe`，不会修改 PATH 或 PowerShell 配置。

**升级**时确认要替换原来的程序，再加 `--force`。

```sh
curl -fsSL https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.sh | sh -s -- --wine --force
```

**离线安装**时，提前将[仓库根目录的 install.sh](https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.sh)、[同一正式版](https://github.com/fidelee/language-sum-manager/releases/latest)的 `SHA256SUMS` 和对应的 Windows ZIP 原样放入同一目录。核对来源后进入该目录执行以下命令，无需解压。替换已有版本时在末尾加 `--force`。

```sh
sh install.sh --wine --offline .
```

## v0.1.5 更新

- Windows 在线安装改为分块下载，核对文件长度和 SHA-256 后再解压。下载中断或校验失败时，保留原有程序。
- 增加 [Wine ARM64 的 PowerShell 启动方式](#wine-兼容安装)，降低安装和升级时 PowerShell 异常退出的风险。
- 继续支持 83 个插件。已安装 `v0.1.4` 的用户可以[直接升级](#怎样从旧版升级)，无需重装已有工具。

**[发布后实测](docs/verification.md#一键安装实测)**　六个平台均通过公开命令的全新安装、同版重装、旧版保护和从 `v0.1.4` 升级。macOS ARM64 使用原生环境，x64 使用 Rosetta。Linux 使用 QEMU 中的 Debian 13.8。Windows 使用 Wine，未在原生 Windows 上验证。Windows ARM64 按 [Wine 专用命令](#wine-兼容安装)独立测试两轮，均未出现 PowerShell 异常退出。

### v0.1.4 更新

- 修复 Windows ARM64 在 Wine 下安装后清理临时目录时报错的问题。PowerShell 下载脚本只解压安装所需的四个文件，并检查文件是否缺失、重复或过大。
- 增加 [Wine 兼容安装](#wine-兼容安装)，支持从 Linux 终端在线安装、离线安装和升级 Windows 版 lsm。原有 macOS、Linux 和 Windows 一键命令保持不变。
- 本版沿用 83 个插件及其版本源。已安装 `v0.1.3` 的用户可直接升级，无需先卸载或重装已有工具。

### v0.1.3 更新

- Rustup、Cygwin、MSYS2 和 Android SDK 可选更多历史版本。kubectl 只列出已发布的补丁版本。
- 修复 Windows 下部分工具选错安装包、解压时误判文件名的问题，支持 DMD 的 7z 包。Linux 下修正了 `typst-preview` 误选调试文件的问题。
- .NET 优先从微软 Blob 存储下载，增加 SHA-512 校验。详见[插件实测与修复记录](docs/plugin-switch.md#本次修复)。

## 第一次使用

重新打开终端后，运行 `lsm` 进入[交互菜单](#交互选版)。如果需要强制校验发布者的摘要，可以在项目目录外直接使用命令。

```sh
lsm --version
lsm search node --range 0,4
lsm use node@22.14.0 --require-checksum
lsm exec -- node -v
```

首行显示实际安装的版本，例如 `lsm 0.1.5`。`search` 显示最多五个候选版本及其下载地址。最后一行应输出 `v22.14.0`。以后再次选择已安装的版本，可以直接切换。

### 给项目固定版本

![终端示例，在 shop 中执行 node -v 返回 v20.19.0，离开后恢复 v22.14.0](docs/images/terminal.png)

图中命令和输出来自 macOS 实测。`shop/.lsm.lock` 只锁定这个项目的 Node.js，其他目录继续使用用户默认版本。

假设 `shop` 是已有的项目目录，下面的命令会为它选择 Node.js 20，并把版本写入 `.lsm.lock`。如果父目录已有锁文件，先用 `lsm cdhook` 确认实际使用的锁。

```sh
cd shop
lsm use -l node@20.19.0
lsm exec -- node -v
cd ..
lsm exec -- node -v
```

预期先看到 `v20.19.0`，再看到 `v22.14.0`。把锁文件提交到团队仓库后，其他成员可先检查内容，再运行 `lsm cdhook --install` 补装缺少的工具。

### 常用命令

| 想做什么 | 命令 |
| --- | --- |
| 打开交互菜单 | `lsm` |
| 列出所有可用工具 | `lsm plugins` |
| 查看本机已安装的版本 | `lsm local` |
| 查看当前目录使用的版本 | `lsm local node -c` |
| 打开临时版本的子终端 | `lsm use -s node@20.19.0`，输入 `exit` 返回 |
| 导出本机版本，或在另一台机器恢复 | `lsm freeze tools.txt`、`lsm use -f tools.txt` |
| 删除一个不再使用的版本 | `lsm uninstall node@20.19.0` |
| 检查环境或查看帮助 | `lsm doctor`、`lsm help use` |

[阅读使用手册](docs/usage.md)了解 Shell 初始化、项目锁、迁移、清理、自定义插件和 MCP。[工具速查表](docs/tools.md)按七类列出 83 个工具的安装 ID、实际命令和依赖。

## 插件实测

2026-12-30 在两个 x64 环境中分别检查了全部 83 个插件。对有发行包的项目，实际下载 A、B 两版并依次执行 `lsm use` 切换 **A → B → A**。启动检查还会核对所选版本的路径，运行对应的版本或帮助命令。

| 测试环境 | 检查插件 | 两版下载并切回 A | 三次启动通过 | 无平台包 |
| --- | ---: | ---: | ---: | ---: |
| Debian 13.8 x64 · QEMU | 83 | 79 | 79 | 4 |
| Windows x64 · Wine 11 | 83 | 82 | 80 | 1 |

Linux 缺少 `cygwin`、`git-win`、`gsudo`、`msys2` 的平台包。Windows 未找到 `redka` 的对应发行包。表中的 Windows 插件逐项实测只覆盖 Wine x64。Windows ARM64 另做了 lsm 自身的[安装与升级测试](docs/verification.md#一键安装实测)。

**Linux 有包的 79 项均通过三次启动检查。** Wine 下的 Flutter 和 Git for Windows 已下载并能切回，但 Flutter 启动脚本与便携 Git 的初始化未通过。部分通过项依赖额外运行库、兼容参数或较早版本。Cygwin、MSYS2、Rustup 只验证了安装器。此表汇总 `v0.1.2` 基线和 `v0.1.3` 发布前针对受影响插件的复测。

[查看 83 项实测版本与环境要求](docs/plugin-switch.md) · [下载逐步检查结果 JSON](docs/switch-results.json)

## 常见问题

### 为什么输入 lsm 只看到一份清单？

先用 `lsm --version` 确认版本是 0.1.2 或更高。标准输入或输出被重定向，或者终端设置了 `TERM=dumb` 时，`lsm` 会像 `lsm plugins` 一样打印静态清单，便于脚本读取。请在支持交互的终端直接运行。

### 在 Wine 的 PowerShell 中，为什么把插件列表存入变量后中文乱码？

在 Wine 11 和 PowerShell 7.4.22 中，直接执行 `lsm plugins` 可正常显示中文。若控制台使用代码页 437，PowerShell 把输出读入变量时可能按错误的编码解码。在当前终端切换为 UTF-8 后，重新读取列表即可。

```powershell
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$plugins = lsm plugins
$plugins
```

### 怎样从旧版升级？

先用 `lsm --version` 检查当前版本。普通安装命令遇到不同版本时会停止并保留原文件。从 `v0.1.4` 升级到 `v0.1.5` 时，确认要替换默认安装目录中的 `lsm` 后，执行下方对应的命令。已安装的工具和项目锁会保留。

**macOS / Linux**

```sh
curl -fsSL https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.sh | sh -s -- --force
```

**Windows · PowerShell**　使用 Wine ARM64 时，请改用 [Wine 升级命令](#wine-兼容安装)。

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.ps1))) -Force
```

也可先下载并检查[安装脚本](install.sh)或 [PowerShell 脚本](install.ps1)，在脚本所在目录运行 `sh install.sh --force` 或 `.\install.ps1 -Force`。升级后重新打开终端，执行 `lsm --version` 和 `lsm plugins`。本版应显示 `lsm 0.1.5`，插件列表末行应显示 `83 plugins`。

### 安装后找不到 lsm，或者 node 还是旧版本？

先确认程序本身可以启动，再检查当前终端是否加载了初始化配置。

| 终端 | 直接检查默认安装位置 | 检查初始化 |
| --- | --- | --- |
| Linux Bash | `"$HOME/.local/bin/lsm" --version` | `type -t lsm` 应显示 `function`。若登录终端未加载 `~/.bashrc`，可在当前 Bash 中运行 `source ~/.bashrc` |
| Windows PowerShell | `& "$HOME\.local\bin\lsm.exe" --version` | `(Get-Command lsm).CommandType` 应为 `Function`。若只显示 `Application`，检查当前终端加载的 `$PROFILE` 是否与安装时写入的文件一致 |

如果 `lsm` 能运行但 `node` 版本不对，比较 `lsm local node -c` 和 `lsm exec -- node -v`。如果两者符合预期而 `node -v` 不同，按[终端初始化说明](docs/usage.md#让终端识别所选版本)检查 Shell 集成和 PATH 顺序。

### 无法下载或校验失败怎么办？

确认能访问 [GitHub Releases](https://github.com/fidelee/language-sum-manager/releases) 和脚本所在的 `raw.githubusercontent.com`。校验失败时请停止安装，重新下载相同版本的安装包与 `SHA256SUMS`。如果网络限制访问，可以在其他设备下载并核对后进行[离线安装](#手动安装)。

在 Bash 自动化脚本中，先执行 `set -o pipefail` 再运行一键安装命令，并检查管道退出状态。否则，首次下载脚本失败时，收到空输入的 `sh` 仍可能返回成功。

### 所有工具都支持六个平台吗？

每个插件依赖上游为相应系统和架构提供发行包。可用 `lsm search node --target linux-arm64` 先查目标平台。Cygwin 和 MSYS2 提供官方安装器。部分工具需要 Java、.NET 等额外运行时。见[实装范围](docs/verification.md)和[逐项查询记录](docs/plugin-checks.json)。

## 验证和打包

本项目用 Rust 实现。源码构建需要 Rust 1.95 以上、C/C++ 编译工具和 CMake。macOS 需要 Xcode Command Line Tools，Linux 需要常规编译工具和 liblzma 开发头文件，Windows 源码安装默认使用 MSVC。

```sh
cargo build --release --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

使用 `sh scripts/install.sh --setup zsh`、`sh scripts/install.sh --setup bash` 或 `.\scripts\install.ps1 -Setup` 从源码安装。在项目根目录运行 `python3 scripts/package.py` 生成源码包。生成二进制包时需要指定目标和已编译的文件，例如 `python3 scripts/package.py --target aarch64-apple-darwin --bin target/release/lsm`。

<details>
<summary><strong>运行回归和实装测试</strong></summary>

```sh
cargo build --locked
python3 -B tests/cli.py
python3 -B tests/tui.py
python3 -B tests/package_test.py
python3 -B tests/release_test.py
```

用 `LSM_BIN` 指定自定义构建路径。Windows x64 和 ARM64 可在 PowerShell 运行 `.\tests\install_release_windows.ps1` 验证下载逻辑，用 `.\tests\install_windows.ps1 -Bundle <已解压的安装包目录>` 验证本机架构的离线安装和文件完整性。`tests/install_matrix.py` 会联网下载并执行上游程序，建议在独立测试环境中运行。示例及参数见 `python3 tests/install_matrix.py --help`。

实测一对版本时，在 `--only` 后写 `插件ID@版本A,版本B`。下面的命令会在临时目录内依次选用 Node.js 22、20、22。每一步都检查当前选择、安装清单、可执行文件路径和实际运行结果。退出时移除临时目录，保留三条 JSONL 记录。

```sh
cargo build --locked
python3 tests/install_matrix.py small --bin target/debug/lsm --only node@22.14.0,20.19.0 --output node-cycle.jsonl
```

Windows 使用 `python` 或 `py -3`，将二进制路径改为 `target\debug\lsm.exe`。输出文件按次追加。

</details>

### 发布新版本

GitHub Release 使用 `vX.Y.Z` 标签。上传六个目标的安装包和名为 `SHA256SUMS` 的校验文件，每个平台只保留本次版本的记录。将该版本发布为最新正式版后，首页安装命令会自动选用它。跨平台构建流程可参考[工作流示例](docs/workflows/native.yml)。

## 致谢

命令行为参考 [VMR v0.8.7](https://github.com/gvcgo/version-manager/tree/v0.8.7)。本项目采用独立的 Rust 实现，内置[工具定义](src/tools.json)。预编译包的依赖说明见包内 `THIRD_PARTY.txt` 和 `notices/`。
